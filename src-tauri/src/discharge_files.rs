use crate::{db::Result, desktop::Database, discharge};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use tauri::{Manager, State};
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum FileFormat {
    Pdf,
    Jpeg,
    Png,
}

impl FileFormat {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Jpeg => "jpeg",
            Self::Png => "png",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Pdf => "Dokument PDF",
            Self::Jpeg => "Obraz JPEG",
            Self::Png => "Obraz PNG",
        }
    }

    fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Pdf => &["pdf"],
            Self::Jpeg => &["jpg", "jpeg"],
            Self::Png => &["png"],
        }
    }

    pub(crate) fn extension(self) -> &'static str {
        self.extensions()[0]
    }
}

pub(crate) struct PdfCache(Option<PathBuf>);

fn is_cached_preview(path: &Path) -> bool {
    let Some(stem) = path.file_stem().and_then(|v| v.to_str()) else {
        return false;
    };
    let extension = path.extension().and_then(|v| v.to_str());
    let id = match extension {
        Some("pdf") => stem
            .strip_prefix("wypis-")
            .or_else(|| stem.strip_prefix("rejestr-wyjsc-"))
            .or_else(|| stem.strip_prefix("dokumentacja-")),
        Some("jpg" | "png") => stem.strip_prefix("wypis-"),
        _ => None,
    };
    id.is_some_and(|id| Uuid::parse_str(id).is_ok())
}

impl PdfCache {
    pub(crate) fn new(app_cache: Option<PathBuf>) -> Self {
        let directory = app_cache.map(|root| root.join("wypisy"));
        // A system reader may keep a file open after the shelter app exits.
        if let Some(entries) = directory
            .as_ref()
            .filter(|path| !path.is_symlink())
            .and_then(|path| fs::read_dir(path).ok())
        {
            for entry in entries.flatten() {
                let path = entry.path();
                if is_cached_preview(&path) {
                    let _ = fs::remove_file(path);
                }
            }
        }
        Self(directory)
    }

    fn write_for_reader(&self, bytes: &[u8]) -> Result<PathBuf> {
        self.write_copy(bytes, FileFormat::Pdf, "wypis")
    }

    fn write_outings_pdf(&self, bytes: &[u8]) -> Result<PathBuf> {
        self.write_copy(bytes, FileFormat::Pdf, "rejestr-wyjsc")
    }

    fn write_copy(&self, bytes: &[u8], format: FileFormat, prefix: &str) -> Result<PathBuf> {
        let dir = self
            .0
            .as_ref()
            .ok_or("Nie udało się ustalić katalogu na podgląd pliku.")?;
        if dir.is_symlink() {
            return Err("Nie udało się przygotować prywatnego katalogu na podgląd pliku.".into());
        }
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder
            .create(dir)
            .map_err(|_| "Nie udało się przygotować katalogu na podgląd pliku.")?;
        let path = dir.join(format!(
            "{prefix}-{}.{}",
            Uuid::new_v4(),
            format.extension()
        ));
        write_file(&path, bytes)?;
        Ok(path)
    }

    fn open(&self, bytes: &[u8]) -> Result<()> {
        open_reader(self.write_for_reader(bytes)?)
    }

    pub(crate) fn open_as(&self, bytes: &[u8], format: FileFormat) -> Result<()> {
        open_reader(self.write_copy(bytes, format, "wypis")?)
    }
}

fn open_reader(file: PathBuf) -> Result<()> {
    open::that(&file).map_err(|_| {
        let _ = fs::remove_file(file);
        "Nie udało się otworzyć pliku. Sprawdź w systemie domyślną aplikację dla tego formatu."
            .into()
    })
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path
        .parent()
        .ok_or("Nie udało się ustalić katalogu docelowego.")?;
    let mut temporary = tempfile::NamedTempFile::new_in(dir)
        .map_err(|_| "Nie udało się utworzyć pliku w wybranym katalogu.")?;
    temporary
        .write_all(bytes)
        .and_then(|_| temporary.as_file().sync_all())
        .map_err(|_| "Nie udało się zapisać całego pliku.")?;
    temporary
        .persist(path)
        .map_err(|_| "Nie udało się zachować pliku w wybranym miejscu.")?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn preview_discharge_pdf(app: tauri::AppHandle, pdf_base64: String) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = discharge::decode_pdf(&pdf_base64)?;
        app.state::<PdfCache>().open(&bytes)
    })
    .await
    .map_err(|_| "Nie udało się otworzyć podglądu wypisu.")?
}

#[tauri::command]
pub(crate) async fn open_discharge_pdf(
    app: tauri::AppHandle,
    stay_id: String,
    version: i32,
) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = app
            .state::<Database>()
            .with(|c| discharge::pdf(c, &stay_id, version))?;
        app.state::<PdfCache>().open(&bytes)
    })
    .await
    .map_err(|_| "Nie udało się otworzyć zachowanej kopii.")?
}

#[tauri::command]
pub(crate) async fn save_discharge_pdf(
    database: State<'_, Database>,
    stay_id: String,
    version: i32,
) -> Result<bool> {
    let bytes = database.with(|c| discharge::pdf(c, &stay_id, version))?;
    save_as(
        format!("Wypis - wersja {version}.pdf"),
        bytes,
        FileFormat::Pdf,
    )
    .await
}

#[tauri::command]
pub(crate) async fn save_discharge_preview_pdf(pdf_base64: String) -> Result<bool> {
    let bytes = discharge::decode_pdf(&pdf_base64)?;
    save_as("Podgląd wypisu.pdf".into(), bytes, FileFormat::Pdf).await
}

#[tauri::command]
pub(crate) async fn preview_outings_pdf(app: tauri::AppHandle, pdf_base64: String) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = discharge::decode_pdf(&pdf_base64)?;
        open_reader(app.state::<PdfCache>().write_outings_pdf(&bytes)?)
    })
    .await
    .map_err(|_| "Nie udało się otworzyć podglądu rejestru wyjść.")?
}

fn outings_filename(from: &str, to: &str) -> Result<String> {
    let parse = |value: &str| {
        value
            .parse::<chrono::NaiveDate>()
            .map_err(|_| "Wpisz poprawne daty początku i końca okresu.")
    };
    let (from, to) = (parse(from)?, parse(to)?);
    if to < from {
        return Err("Koniec okresu nie może poprzedzać jego początku.".into());
    }
    Ok(format!("Rejestr wyjść psów {from} - {to}.pdf"))
}

#[tauri::command]
pub(crate) async fn save_outings_pdf(pdf_base64: String, from: String, to: String) -> Result<bool> {
    let name = outings_filename(&from, &to)?;
    let bytes = discharge::decode_pdf(&pdf_base64)?;
    save_as(name, bytes, FileFormat::Pdf).await
}

pub(crate) async fn save_as(name: String, bytes: Vec<u8>, format: FileFormat) -> Result<bool> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Zapisz kopię pliku")
        .set_file_name(name)
        .add_filter(format.label(), format.extensions())
        .save_file()
        .await
    else {
        return Ok(false);
    };
    let path = file.path().to_owned();
    if !path.extension().and_then(|v| v.to_str()).is_some_and(|v| {
        format
            .extensions()
            .iter()
            .any(|extension| v.eq_ignore_ascii_case(extension))
    }) {
        return Err(format!(
            "Wybierz nazwę pliku z rozszerzeniem .{}.",
            format.extension()
        ));
    }
    tauri::async_runtime::spawn_blocking(move || write_file(&path, &bytes))
        .await
        .map_err(|_| "Nie udało się zapisać kopii.")??;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animal_pdf_names_identify_snapshot_and_handle_legacy_missing_values() {
        let mut doc = AnimalDocumentIdentity {
            printed_on: "2026-12-02".into(),
            animal_id: "a1b2c3d4-1111".into(),
            name: Some("Figa".into()),
            registry_number: Some("EW-000108".into()),
        };
        assert_eq!(
            doc.filename(AnimalDocumentKind::Full).unwrap(),
            "2026-12-02_Figa_EW-000108_karta.pdf"
        );
        doc.name = Some("  Łatka   Mała  ".into());
        doc.registry_number = Some(" EW/8\\2:*?  ".into());
        assert_eq!(
            doc.filename(AnimalDocumentKind::Vet).unwrap(),
            "2026-12-02_Łatka-Mała_EW-8-2_opieka-weterynaryjna.pdf"
        );
        doc.name = None;
        doc.registry_number = Some(" ... ".into());
        assert_eq!(
            doc.filename(AnimalDocumentKind::Vet).unwrap(),
            "2026-12-02_bez-imienia_karta-a1b2c3d4_opieka-weterynaryjna.pdf"
        );
        doc.name = Some("ż".repeat(200));
        doc.registry_number = Some("漢".repeat(200));
        let name = doc.filename(AnimalDocumentKind::Full).unwrap();
        assert!(name.len() < 200 && name.ends_with("_karta.pdf"));
        doc.printed_on = "../2026-02-31".into();
        assert!(doc.filename(AnimalDocumentKind::Full).is_err());
    }

    #[test]
    fn outings_previews_use_their_own_names_and_only_remove_owned_pdfs() {
        let temp = tempfile::tempdir().unwrap();
        let cache = PdfCache::new(Some(temp.path().into()));
        let preview = cache.write_outings_pdf(b"printout").unwrap();
        assert!(preview
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("rejestr-wyjsc-"));
        assert_eq!(fs::read(&preview).unwrap(), b"printout");
        let unrelated = preview.with_extension("jpg");
        fs::write(&unrelated, b"user image").unwrap();
        PdfCache::new(Some(temp.path().into()));
        assert!(!preview.exists());
        assert!(unrelated.exists());
    }

    #[test]
    fn export_name_uses_only_valid_ordered_dates() {
        assert_eq!(
            outings_filename("2026-03-01", "2026-03-01").unwrap(),
            "Rejestr wyjść psów 2026-03-01 - 2026-03-01.pdf"
        );
        for (from, to) in [
            ("../plik", "2026-04-02"),
            ("2026-02-29", "2026-03-02"),
            ("2026-04-03", "2026-04-02"),
        ] {
            assert!(outings_filename(from, to).is_err());
        }
    }

    #[test]
    fn truncated_pdf_error_applies_to_both_documents() {
        let message = discharge::decode_pdf("JVBERi0xLjU=").unwrap_err();
        assert!(message.contains("PDF"));
        assert!(!message.contains("wypisu"));
    }
    #[test]
    fn reader_cache_removes_owned_scan_copies_only() {
        let temp = tempfile::tempdir().unwrap();
        let cache = PdfCache::new(Some(temp.path().into()));
        let owned =
            [(FileFormat::Jpeg, "jpg"), (FileFormat::Png, "png")].map(|(format, extension)| {
                let path = cache.write_copy(b"original scan", format, "wypis").unwrap();
                assert_eq!(path.parent(), Some(temp.path().join("wypisy").as_path()));
                assert_eq!(path.extension().unwrap(), extension);
                assert_eq!(fs::read(&path).unwrap(), b"original scan");
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);
                }
                path
            });
        let unrelated = owned[0].with_file_name("zdjecie.png");
        fs::write(&unrelated, b"user document").unwrap();
        PdfCache::new(Some(temp.path().into()));
        assert!(owned.iter().all(|path| !path.exists()));
        assert!(unrelated.exists());
    }

    #[test]
    fn reader_files_are_distinct_exact_copies_and_cleanup_only_removes_owned_pdfs() {
        let temp = tempfile::tempdir().unwrap();
        let cache = PdfCache::new(Some(temp.path().into()));
        let first = cache.write_for_reader(b"first").unwrap();
        let other = cache.write_for_reader(b"second").unwrap();
        assert_ne!(other, first);
        assert_eq!(fs::read(&first).unwrap(), b"first");
        assert_eq!(fs::read(&other).unwrap(), b"second");
        let external = first.with_file_name("czyjs-wypis.pdf");
        fs::write(&external, b"user document").unwrap();
        PdfCache::new(Some(temp.path().into()));
        assert!(!first.exists() && !other.exists());
        assert_eq!(fs::read(external).unwrap(), b"user document");
    }
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AnimalDocumentKind {
    Full,
    Vet,
}
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AnimalDocumentIdentity {
    printed_on: String,
    animal_id: String,
    name: Option<String>,
    registry_number: Option<String>,
}

fn filename_part(raw: &str) -> String {
    let mut result = String::new();
    for ch in raw.trim().chars() {
        let invalid = ch.is_control() || r#"<>:"/\|?*"#.contains(ch);
        let ch = if invalid || ch.is_whitespace() {
            '-'
        } else {
            ch
        };
        if ch == '-' && (result.is_empty() || result.ends_with('-')) {
            continue;
        }
        if result.len() + ch.len_utf8() > 64 {
            break;
        }
        result.push(ch);
    }
    result.trim_matches(['.', '-', ' ']).to_owned()
}

impl AnimalDocumentIdentity {
    fn filename(&self, kind: AnimalDocumentKind) -> Result<String> {
        let day = self
            .printed_on
            .parse::<chrono::NaiveDate>()
            .ok()
            .filter(|d| self.printed_on.len() == 10 && d.to_string() == self.printed_on)
            .ok_or("Brak poprawnej daty przygotowania dokumentu.")?;
        let name = filename_part(self.name.as_deref().unwrap_or_default());
        let name = if name.is_empty() {
            "bez-imienia"
        } else {
            &name
        };
        let mut reference = filename_part(self.registry_number.as_deref().unwrap_or_default());
        if reference.is_empty() {
            let id: String = self.animal_id.chars().take(8).collect();
            let id = filename_part(&id);
            if id.is_empty() {
                return Err("Brak identyfikatora karty zwierzęcia.".into());
            }
            reference = format!("karta-{id}");
        }
        let suffix = match kind {
            AnimalDocumentKind::Full => "karta",
            AnimalDocumentKind::Vet => "opieka-weterynaryjna",
        };
        Ok(format!("{day}_{name}_{reference}_{suffix}.pdf"))
    }
}

#[tauri::command]
pub(crate) async fn open_animal_document_pdf(
    app: tauri::AppHandle,
    pdf_base64: String,
) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = discharge::decode_pdf(&pdf_base64)?;
        open_reader(
            app.state::<PdfCache>()
                .write_copy(&bytes, FileFormat::Pdf, "dokumentacja")?,
        )
    })
    .await
    .map_err(|_| "Nie udało się otworzyć dokumentacji w czytniku PDF.")?
}

#[tauri::command]
pub(crate) async fn save_animal_document_pdf(
    pdf_base64: String,
    kind: AnimalDocumentKind,
    document: AnimalDocumentIdentity,
) -> Result<bool> {
    let bytes = discharge::decode_pdf(&pdf_base64)?;
    save_as(document.filename(kind)?, bytes, FileFormat::Pdf).await
}
