use crate::{
    db::Result,
    desktop::Database,
    discharge_files::{save_as, FileFormat, PdfCache},
    paper_discharge::{self, Paper, ScanFile},
};
use image::{ImageFormat, ImageReader, Limits};
use std::{
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
};
use tauri::{Manager, State};

const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;
const MAX_BATCH_BYTES: u64 = 64 * 1024 * 1024;
const MAX_BATCH_FILES: usize = 32;

#[tauri::command]
pub(crate) fn list_paper_discharges(
    database: State<Database>,
    stay_id: String,
) -> Result<Vec<Paper>> {
    database.with(|c| paper_discharge::list(c, &stay_id))
}

#[tauri::command]
pub(crate) async fn record_paper_discharge(
    app: tauri::AppHandle,
    stay_id: String,
    id: String,
    handed_on: Option<String>,
    note: Option<String>,
    choose_scans: bool,
) -> Result<bool> {
    let paths = if choose_scans {
        let Some(paths) = choose_files().await else {
            return Ok(false);
        };
        paths
    } else {
        Vec::new()
    };
    tauri::async_runtime::spawn_blocking(move || {
        let scans = read_scans(&paths)?;
        app.state::<Database>().with(|c| {
            paper_discharge::record(
                c,
                &stay_id,
                &id,
                handed_on.as_deref(),
                note.as_deref(),
                &scans,
            )
        })?;
        Ok(true)
    })
    .await
    .map_err(|_| "Nie udało się odnotować papierowego wypisu.")?
}

#[tauri::command]
pub(crate) async fn attach_paper_scans(
    app: tauri::AppHandle,
    stay_id: String,
    id: String,
) -> Result<bool> {
    let Some(paths) = choose_files().await else {
        return Ok(false);
    };
    tauri::async_runtime::spawn_blocking(move || {
        let scans = read_scans(&paths)?;
        app.state::<Database>()
            .with(|c| paper_discharge::attach(c, &stay_id, &id, &scans))?;
        Ok(true)
    })
    .await
    .map_err(|_| "Nie udało się dołączyć skanów.")?
}

async fn choose_files() -> Option<Vec<PathBuf>> {
    let files = rfd::AsyncFileDialog::new()
        .set_title("Wybierz skany papierowego wypisu")
        .add_filter("Skany PDF, JPEG i PNG", &["pdf", "jpg", "jpeg", "png"])
        .pick_files()
        .await?;
    if files.is_empty() {
        return None;
    }
    Some(
        files
            .into_iter()
            .map(|file| file.path().to_owned())
            .collect(),
    )
}

#[tauri::command]
pub(crate) fn set_paper_discharge_date(
    database: State<Database>,
    stay_id: String,
    id: String,
    handed_on: String,
) -> Result<()> {
    database.with(|c| paper_discharge::date(c, &stay_id, &id, &handed_on))
}

#[tauri::command]
pub(crate) async fn open_paper_scan(
    app: tauri::AppHandle,
    stay_id: String,
    id: String,
    scan_id: String,
) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let scan = app
            .state::<Database>()
            .with(|c| paper_discharge::file(c, &stay_id, &id, &scan_id))?;
        let format = stored_format(&scan)?;
        app.state::<PdfCache>().open_as(&scan.bytes, format)
    })
    .await
    .map_err(|_| "Nie udało się otworzyć skanu.")?
}

#[tauri::command]
pub(crate) async fn save_paper_scan(
    app: tauri::AppHandle,
    stay_id: String,
    id: String,
    scan_id: String,
) -> Result<bool> {
    let (scan, format) = tauri::async_runtime::spawn_blocking(move || -> Result<_> {
        let scan = app
            .state::<Database>()
            .with(|c| paper_discharge::file(c, &stay_id, &id, &scan_id))?;
        let format = stored_format(&scan)?;
        Ok((scan, format))
    })
    .await
    .map_err(|_| "Nie udało się odczytać skanu.")??;
    save_as(export_name(&scan.name, format), scan.bytes, format).await
}

fn stored_format(scan: &ScanFile) -> Result<FileFormat> {
    let format = scan_format(&scan.bytes)?;
    if format.key() != scan.format {
        return Err("Format zachowanego skanu jest niezgodny z plikiem.".into());
    }
    Ok(format)
}

fn read_scans(paths: &[PathBuf]) -> Result<Vec<ScanFile>> {
    if paths.len() > MAX_BATCH_FILES {
        return Err("W jednym wyborze można dołączyć najwyżej 32 skany.".into());
    }
    let mut scans = Vec::with_capacity(paths.len());
    let mut remaining = MAX_BATCH_BYTES;
    for path in paths {
        let meta = fs::metadata(path).map_err(|_| "Nie udało się odczytać wybranego skanu.")?;
        if !meta.is_file() {
            return Err("Wybierz zwykły plik ze skanem.".into());
        }
        let limit = MAX_FILE_BYTES.min(remaining);
        let limit_error = "Każdy skan może mieć najwyżej 32 MiB, a wszystkie wybrane razem 64 MiB.";
        if meta.len() > limit {
            return Err(limit_error.into());
        }
        let mut bytes = Vec::with_capacity(meta.len() as usize);
        fs::File::open(path)
            .and_then(|f| f.take(limit + 1).read_to_end(&mut bytes))
            .map_err(|_| "Nie udało się odczytać całego skanu.")?;
        if bytes.len() as u64 > limit {
            return Err(limit_error.into());
        }
        let name = path
            .file_name()
            .ok_or("Nie można odczytać nazwy skanu.")?
            .to_string_lossy()
            .into_owned();
        let format = scan_format(&bytes).map_err(|err| format!("{name} — {err}"))?;
        remaining -= bytes.len() as u64;
        scans.push(ScanFile {
            name,
            format: format.key().into(),
            bytes,
        });
    }
    Ok(scans)
}

fn scan_format(bytes: &[u8]) -> Result<FileFormat> {
    if bytes.starts_with(b"%PDF-") {
        validate_pdf(bytes)?;
        return Ok(FileFormat::Pdf);
    }
    let (image_format, file_format) = match image::guess_format(bytes) {
        Ok(ImageFormat::Png) if bytes.ends_with(b"\0\0\0\0IEND\xaeB`\x82") => {
            (ImageFormat::Png, FileFormat::Png)
        }
        Ok(ImageFormat::Jpeg) if bytes.ends_with(&[0xff, 0xd9]) => {
            (ImageFormat::Jpeg, FileFormat::Jpeg)
        }
        _ => return Err("Wybierz kompletny plik PDF, JPEG lub PNG.".into()),
    };
    let mut reader = ImageReader::with_format(Cursor::new(bytes), image_format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(12000);
    limits.max_image_height = Some(12000);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    reader
        .decode()
        .map_err(|_| "Nie można odczytać obrazu. Sprawdź plik lub wybierz mniejszy skan.")?;
    Ok(file_format)
}

fn validate_pdf(bytes: &[u8]) -> Result<()> {
    if !bytes.trim_ascii_end().ends_with(b"%%EOF") {
        return Err("Plik PDF jest niekompletny.".into());
    }
    let options = lopdf::LoadOptions {
        strict: true,
        max_decompressed_size: Some(64 * 1024 * 1024),
        ..Default::default()
    };
    let document = lopdf::Document::load_mem_with_options(bytes, options)
        .map_err(|_| "Nie można odczytać struktury dokumentu PDF.")?;
    if document.trailer.has(b"Encrypt") {
        return Err("Wybierz kopię PDF, którą można otworzyć bez podawania hasła.".into());
    }
    let mut pages = document.page_iter().peekable();
    if pages.peek().is_none()
        || pages.any(|id| {
            document
                .get_dictionary(id)
                .and_then(lopdf::Dictionary::get_type)
                .ok()
                != Some(b"Page")
        })
    {
        return Err("Nie można odczytać stron z tego dokumentu PDF.".into());
    }
    Ok(())
}

fn export_name(name: &str, format: FileFormat) -> String {
    let basename = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let stem = Path::new(basename)
        .file_stem()
        .and_then(|v| v.to_str())
        .unwrap_or_default();
    let mut clean = String::new();
    for ch in stem.chars() {
        if clean.len() + ch.len_utf8() > 180 {
            break;
        }
        clean.push(
            if ch.is_alphanumeric() || matches!(ch, ' ' | '-' | '_' | '(' | ')' | '.') {
                ch
            } else {
                '_'
            },
        );
    }
    let clean = clean.trim_matches([' ', '.']);
    if clean.is_empty() {
        return format!("Skan.{}", format.extension());
    }
    // The prefix also prevents Windows device names (CON, LPT1, etc.).
    format!("Skan - {clean}.{}", format.extension())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encoded_image(format: ImageFormat) -> Vec<u8> {
        let mut output = Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(2, 3)
            .write_to(&mut output, format)
            .unwrap();
        output.into_inner()
    }

    #[test]
    fn all_original_pages_survive_import_with_format_from_content() {
        let dir = tempfile::tempdir().unwrap();
        let pdf = include_bytes!("../tests/fixtures/wypis-0015.pdf");
        let jpeg = encoded_image(ImageFormat::Jpeg);
        let png = encoded_image(ImageFormat::Png);
        let mut paths = vec![
            dir.path().join("wypis.pdf"),
            dir.path().join("strona 1.pdf"),
            dir.path().join("strona 2.png"),
        ];
        fs::write(&paths[0], pdf).unwrap();
        fs::write(&paths[1], &jpeg).unwrap();
        fs::write(&paths[2], &png).unwrap();
        let scans = read_scans(&paths).unwrap();
        assert_eq!(scans.len(), 3);
        assert_eq!(
            (scans[0].format.as_str(), scans[0].bytes.as_slice()),
            ("pdf", pdf.as_slice())
        );
        assert_eq!(
            (
                scans[1].name.as_str(),
                scans[1].format.as_str(),
                &scans[1].bytes
            ),
            ("strona 1.pdf", "jpeg", &jpeg)
        );
        assert_eq!((scans[2].format.as_str(), &scans[2].bytes), ("png", &png));
        let invalid = dir.path().join("uszkodzony.pdf");
        fs::write(&invalid, b"niepoprawny plik").unwrap();
        paths.push(invalid);
        assert!(read_scans(&paths).is_err());
    }

    #[test]
    fn invalid_or_oversize_member_rejects_the_whole_selection() {
        let dir = tempfile::tempdir().unwrap();
        let paths = [
            dir.path().join("strona 1.png"),
            dir.path().join("strona 2.jpg"),
        ];
        fs::write(&paths[0], encoded_image(ImageFormat::Png)).unwrap();
        fs::write(&paths[1], b"to nie jest skan").unwrap();
        assert!(read_scans(&paths).is_err());
        fs::File::create(&paths[1])
            .unwrap()
            .set_len(MAX_FILE_BYTES + 1)
            .unwrap();
        assert!(read_scans(&paths).is_err());
        assert!(read_scans(&vec![paths[0].clone(); MAX_BATCH_FILES + 1]).is_err());
    }

    #[test]
    fn import_rejects_truncated_images_and_disguised_files() {
        for format in [ImageFormat::Png, ImageFormat::Jpeg] {
            let image = encoded_image(format);
            assert!(scan_format(&image[..image.len() - 3]).is_err());
        }
        assert!(scan_format(b"%PDF-1.7\nFake\n%%EOF").is_err());
        assert!(scan_format(b"%PDF-1.7\nFake\nstartxref\n9\n%%EOF").is_err());
        assert!(scan_format(b"GIF89a").is_err());
    }

    #[test]
    fn rejects_a_document_with_no_pages() {
        let pdf = b"%PDF-1.4\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Count 0 /Kids [] >>\nendobj\nxref\n0 3\n0000000000 65535 f \n0000000009 00000 n \n0000000058 00000 n \ntrailer\n<< /Size 3 /Root 1 0 R >>\nstartxref\n110\n%%EOF\n";
        assert!(scan_format(pdf).is_err());
    }

    #[test]
    fn accepts_cross_reference_streams_and_rejects_truncated_pdfs() {
        let source = include_bytes!("../tests/fixtures/wypis-0015.pdf");
        let mut document = lopdf::Document::load_mem(source).unwrap();
        let mut modern = Vec::new();
        document.save_modern(&mut modern).unwrap();
        assert_eq!(scan_format(&modern).unwrap(), FileFormat::Pdf);
        assert!(scan_format(&source[..source.len() - 8]).is_err());
    }

    #[test]
    fn pdf_requires_a_page_dictionary_and_must_open_without_a_password() {
        let source = include_bytes!("../tests/fixtures/wypis-0015.pdf");
        let mut document = lopdf::Document::load_mem(source).unwrap();
        let first = document.page_iter().next().unwrap();
        document.objects.remove(&first);
        let mut broken = Vec::new();
        document.save_to(&mut broken).unwrap();
        assert!(scan_format(&broken).is_err());

        for user_password in ["tylko-do-testu", ""] {
            let mut document = lopdf::Document::load_mem(source).unwrap();
            let encryption = lopdf::EncryptionVersion::V1 {
                document: &document,
                owner_password: "właściciel",
                user_password,
                permissions: lopdf::Permissions::PRINTABLE,
            };
            let state = lopdf::EncryptionState::try_from(encryption).unwrap();
            document.encrypt(&state).unwrap();
            let mut encrypted = Vec::new();
            document.save_to(&mut encrypted).unwrap();
            assert_eq!(scan_format(&encrypted).is_ok(), user_password.is_empty());
        }
    }

    #[test]
    fn exported_names_are_single_components_with_detected_extensions() {
        let name = export_name("../../CON\\inny\u{202e}plik.exe", FileFormat::Png);
        assert_eq!(
            Path::new(&name).file_name().unwrap().to_str(),
            Some(name.as_str())
        );
        assert!(!name.contains(['\\', '\u{202e}']));
        assert!(name.ends_with(".png"));
        assert_ne!(
            export_name("CON.jpg", FileFormat::Jpeg).to_uppercase(),
            "CON.JPG"
        );
        assert!(export_name(&"ą".repeat(400), FileFormat::Pdf).len() < 255);
    }
}
