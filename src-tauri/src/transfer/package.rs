use super::{invalid, layout::Schema, Result, Summary, FORMAT, FORMAT_VERSION, PAGE_ROWS};
use diesel::SqliteConnection;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

const MAX_FILES: usize = 100_000;
const MAX_TOTAL: u64 = 128 << 30;
pub(super) const MAX_ARCHIVE: u64 = MAX_TOTAL + (64 << 20);
const MAX_BINARY: u64 = 64 << 20;
const MAX_JSON: u64 = 16 << 20;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    path: String,
    bytes: u64,
    sha256: String,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Table {
    name: String,
    columns: Vec<String>,
    rows: u64,
    pages: Vec<Entry>,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Manifest {
    format: String,
    format_version: u32,
    pub schema_version: String,
    pub exported_at: String,
    pub summary: Summary,
    attachments: usize,
    tables: Vec<Table>,
}

fn page_path(table: &str, page: usize) -> String {
    format!("data/{table}/{page}.json")
}
fn blob_path(table: &str, row: u64, column: &str) -> String {
    format!("files/{table}/{row}-{column}.bin")
}
fn write_entry(
    zip: &mut ZipWriter<&mut File>,
    name: String,
    data: &[u8],
    limit: u64,
) -> Result<Entry> {
    if data.len() as u64 > limit {
        return Err("Pozycja przekracza obsługiwany rozmiar pakietu.".into());
    }
    let method = if name.ends_with(".json") {
        CompressionMethod::Deflated
    } else {
        CompressionMethod::Stored
    };
    zip.start_file(
        &name,
        SimpleFileOptions::default()
            .compression_method(method)
            .unix_permissions(0o600),
    )
    .map_err(|_| "Nie można zapisać pozycji w pakiecie.")?;
    zip.write_all(data)
        .map_err(|_| "Nie udało się zapisać pakietu. Sprawdź wolne miejsce na dysku.")?;
    Ok(Entry {
        path: name,
        bytes: data.len() as u64,
        sha256: hex::encode(Sha256::digest(data)),
    })
}
fn finish_page(
    zip: &mut ZipWriter<&mut File>,
    table: &mut Table,
    page: &mut Vec<u8>,
) -> Result<()> {
    page.push(b']');
    table.pages.push(write_entry(
        zip,
        page_path(&table.name, table.pages.len()),
        page,
        MAX_JSON,
    )?);
    page.clear();
    Ok(())
}

pub(super) fn write(
    file: &mut File,
    c: &mut SqliteConnection,
    schema: &Schema,
    version: &str,
    summary: Summary,
) -> Result<()> {
    let mut zip = ZipWriter::new(file);
    let mut manifest = Manifest {
        format: FORMAT.into(),
        format_version: FORMAT_VERSION,
        schema_version: version.into(),
        exported_at: chrono::Utc::now().to_rfc3339(),
        summary,
        attachments: 0,
        tables: Vec::new(),
    };
    for table in &schema.tables {
        let names = table.names();
        let mut info = Table {
            name: table.name.clone(),
            columns: names.iter().map(|n| n.to_string()).collect(),
            rows: 0,
            pages: Vec::new(),
        };
        let mut page = Vec::new();
        let mut page_rows = 0;
        table.pages(c, |src, mut rows| {
            for row in &mut rows {
                for &column in &table.blobs {
                    let bytes = table.blob(src, row, column)?;
                    let reference = write_entry(
                        &mut zip,
                        blob_path(&table.name, info.rows, names[column]),
                        &bytes,
                        MAX_BINARY,
                    )?;
                    row[column] = serde_json::to_value(reference).map_err(|_| invalid())?;
                    manifest.attachments += 1;
                }
                let encoded = serde_json::to_vec(&row).map_err(|_| invalid())?;
                if encoded.len() + 2 > MAX_JSON as usize {
                    return Err("Pojedynczy rekord przekracza rozmiar strony JSON pakietu.".into());
                }
                if page_rows == PAGE_ROWS
                    || (page_rows > 0 && page.len() + encoded.len() + 2 > MAX_JSON as usize)
                {
                    finish_page(&mut zip, &mut info, &mut page)?;
                    page_rows = 0;
                }
                page.push(if page_rows == 0 { b'[' } else { b',' });
                page.extend_from_slice(&encoded);
                page_rows += 1;
                info.rows += 1;
            }
            Ok(())
        })?;
        if page_rows > 0 {
            finish_page(&mut zip, &mut info, &mut page)?;
        }
        manifest.tables.push(info);
    }
    let data = serde_json::to_vec_pretty(&manifest).map_err(|_| invalid())?;
    write_entry(&mut zip, "manifest.json".into(), &data, MAX_JSON)?;
    zip.finish()
        .map_err(|_| "Nie udało się zamknąć pakietu eksportu.")?;
    Ok(())
}

// The format has one disk and no archive comment. Bound the central-directory
// allocation before the ZIP reader parses it, including ZIP64 large archives.
fn directory_size(file: &mut File) -> Result<usize> {
    let read = |f: &mut File, buf: &mut [u8]| f.read_exact(buf).map_err(|_| invalid());
    let mut end = [0; 22];
    let offset = file.seek(SeekFrom::End(-22)).map_err(|_| invalid())?;
    read(file, &mut end)?;
    if &end[..4] != b"PK\x05\x06"
        || end[4..8] != [0; 4]
        || end[20..] != [0; 2]
        || offset > MAX_ARCHIVE
    {
        return Err(invalid());
    }
    let mut count = u16::from_le_bytes(end[10..12].try_into().unwrap()) as u64;
    let mut size = u32::from_le_bytes(end[12..16].try_into().unwrap()) as u64;
    if offset >= 20 {
        file.seek(SeekFrom::Start(offset - 20))
            .map_err(|_| invalid())?;
        let mut locator = [0; 20];
        read(file, &mut locator)?;
        if &locator[..4] == b"PK\x06\x07" {
            let at = u64::from_le_bytes(locator[8..16].try_into().unwrap());
            file.seek(SeekFrom::Start(at)).map_err(|_| invalid())?;
            let mut large = [0; 56];
            read(file, &mut large)?;
            if &large[..4] != b"PK\x06\x06"
                || large[16..24] != [0; 8]
                || large[24..32] != large[32..40]
                || u64::from_le_bytes(large[4..12].try_into().unwrap()) != 44
                || at.checked_add(76) != Some(offset)
            {
                return Err(invalid());
            }
            count = u64::from_le_bytes(large[32..40].try_into().unwrap());
            size = u64::from_le_bytes(large[40..48].try_into().unwrap());
        } else if end[8..10] != end[10..12] {
            return Err(invalid());
        }
    }
    if count == 0 || count > MAX_FILES as u64 || size > 32 << 20 {
        return Err(invalid());
    }
    Ok(count as usize)
}

pub(super) struct Archive {
    zip: ZipArchive<File>,
    seen: HashSet<String>,
}
impl Archive {
    pub fn open(mut file: File) -> Result<Self> {
        let entries = directory_size(&mut file)?;
        let zip = ZipArchive::new(file).map_err(|_| invalid())?;
        if entries != zip.len()
            || zip
                .decompressed_size()
                .is_none_or(|s| s > u128::from(MAX_TOTAL))
            || zip.offset() != 0
        {
            return Err(invalid());
        }
        Ok(Self {
            zip,
            seen: HashSet::new(),
        })
    }
    fn read(&mut self, path: &str, cap: u64) -> Result<Vec<u8>> {
        if !self.seen.insert(path.to_owned()) {
            return Err(invalid());
        }
        let mut member = self.zip.by_name(path).map_err(|_| invalid())?;
        let declared = member.size();
        if declared > cap
            || !member.is_file()
            || member.encrypted()
            || !matches!(
                member.compression(),
                CompressionMethod::Stored | CompressionMethod::Deflated
            )
        {
            return Err(invalid());
        }
        let mut data = Vec::new();
        (&mut member)
            .take(declared + 1)
            .read_to_end(&mut data)
            .map_err(|_| invalid())?;
        if data.len() as u64 != declared {
            return Err(invalid());
        }
        Ok(data)
    }
    fn verified(&mut self, path: String, meta: &Entry, cap: u64) -> Result<Vec<u8>> {
        if meta.path != path || meta.bytes > cap {
            return Err(invalid());
        }
        let data = self.read(&path, meta.bytes)?;
        if data.len() as u64 != meta.bytes || hex::encode(Sha256::digest(&data)) != meta.sha256 {
            return Err(invalid());
        }
        Ok(data)
    }
    pub fn manifest(&mut self) -> Result<Manifest> {
        let bytes = self.read("manifest.json", MAX_JSON)?;
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Version {
            format: String,
            format_version: u32,
        }
        let header: Version = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        if header.format != FORMAT {
            return Err("Plik nie jest pakietem ewidencji schroniska.".into());
        }
        if header.format_version != FORMAT_VERSION {
            return Err(
                "Nieobsługiwana wersja formatu eksportu. Użyj zgodnej wersji aplikacji.".into(),
            );
        }
        let manifest: Manifest = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        chrono::DateTime::parse_from_rfc3339(&manifest.exported_at).map_err(|_| invalid())?;
        Ok(manifest)
    }
    pub fn load(
        &mut self,
        c: &mut SqliteConnection,
        schema: &Schema,
        manifest: &Manifest,
    ) -> Result<()> {
        if schema.tables.len() != manifest.tables.len() {
            return Err(invalid());
        }
        let mut attachments = 0;
        for (table, meta) in schema.tables.iter().zip(&manifest.tables) {
            let names = table.names();
            if table.name != meta.name
                || names != meta.columns
                || meta.rows.div_ceil(PAGE_ROWS as u64) > meta.pages.len() as u64
                || meta.pages.len() as u64 > meta.rows
            {
                return Err(invalid());
            }
            let mut n = 0;
            for (p, page) in meta.pages.iter().enumerate() {
                let data = self.verified(page_path(&table.name, p), page, MAX_JSON)?;
                let rows: Vec<Vec<Value>> = serde_json::from_slice(&data).map_err(|_| invalid())?;
                if rows.is_empty() || rows.len() > PAGE_ROWS || rows.len() as u64 > meta.rows - n {
                    return Err(invalid());
                }
                for row in rows {
                    if row.len() != names.len() {
                        return Err(invalid());
                    }
                    let mut files = Vec::new();
                    for &column in &table.blobs {
                        let entry: Entry =
                            serde_json::from_value(row[column].clone()).map_err(|_| invalid())?;
                        files.push(self.verified(
                            blob_path(&table.name, n, names[column]),
                            &entry,
                            MAX_BINARY,
                        )?);
                        attachments += 1;
                    }
                    table.insert(c, &row, files)?;
                    n += 1;
                }
            }
            if n != meta.rows {
                return Err(invalid());
            }
        }
        if attachments != manifest.attachments || self.seen.len() != self.zip.len() {
            return Err(invalid());
        }
        Ok(())
    }
}
