use crate::{
    admission::{self, Admission, AnimalCard, AnimalRow, Receipt},
    db, photo,
};
use diesel::SqliteConnection;
use std::{path::PathBuf, sync::Mutex};
use tauri::{Manager, State};

pub(crate) struct Database {
    directory: db::Result<PathBuf>,
    connection: Mutex<Option<SqliteConnection>>,
}
impl Database {
    pub(crate) fn with<T>(
        &self,
        action: impl FnOnce(&mut SqliteConnection) -> db::Result<T>,
    ) -> db::Result<T> {
        let dir = self.directory.as_ref().map_err(Clone::clone)?;
        let mut state = self
            .connection
            .lock()
            .map_err(|_| "Nie udało się otworzyć ewidencji.")?;
        let connection = match state.as_mut() {
            Some(existing) => existing,
            None => state.insert(db::open(dir)?),
        };
        action(connection)
    }
}
#[tauri::command]
fn admit_animal(database: State<Database>, input: Admission) -> db::Result<Receipt> {
    database.with(|c| admission::admit(c, input))
}
#[tauri::command]
fn fill_identity(
    database: State<Database>,
    animal_id: String,
    name: Option<String>,
    number: Option<String>,
    generate_number: bool,
) -> db::Result<()> {
    database.with(|c| {
        admission::fill_identity(
            c,
            &animal_id,
            name.as_deref(),
            number.as_deref(),
            generate_number,
        )
    })
}
#[tauri::command]
fn suggest_registry_number(database: State<Database>) -> db::Result<String> {
    database.with(admission::suggest_number)
}
#[tauri::command]
fn save_handover(
    database: State<Database>,
    stay_id: String,
    input: crate::handover::Handover,
) -> db::Result<()> {
    database.with(|c| crate::handover::save_handover(c, &stay_id, input))
}
#[tauri::command]
fn preview_retention(
    database: State<Database>,
    stay_id: String,
    category: crate::retention::Category,
) -> db::Result<crate::retention::Preview> {
    database.with(|c| crate::retention::preview(c, &stay_id, category))
}
#[tauri::command]
fn apply_retention(
    database: State<Database>,
    stay_id: String,
    category: crate::retention::Category,
    token: String,
    confirmed: bool,
) -> db::Result<()> {
    database.with(|c| crate::retention::apply(c, &stay_id, category, &token, confirmed))
}
#[tauri::command]
fn save_foster_placement(
    database: State<Database>,
    stay_id: String,
    input: crate::foster::Input,
) -> db::Result<i32> {
    database.with(|c| crate::foster::save(c, &stay_id, input))
}
#[tauri::command]
fn save_stay_exit(
    database: State<Database>,
    stay_id: String,
    input: crate::stay_exit::ExitInput,
    expected_revision: i32,
) -> db::Result<()> {
    database.with(|c| crate::stay_exit::save(c, &stay_id, input, expected_revision))
}
#[tauri::command]
fn preview_discharge(
    database: State<Database>,
    stay_id: String,
) -> db::Result<crate::discharge::Document> {
    database.with(|c| crate::discharge::preview(c, &stay_id))
}

#[tauri::command]
fn list_discharge_versions(
    database: State<Database>,
    stay_id: String,
) -> db::Result<Vec<crate::discharge::Version>> {
    database.with(|c| crate::discharge::list(c, &stay_id))
}

#[tauri::command]
fn issue_discharge(
    database: State<Database>,
    stay_id: String,
    expected_version: i32,
    expected_document: crate::discharge::Document,
    pdf_base64: String,
) -> db::Result<crate::discharge::Version> {
    database.with(|c| {
        crate::discharge::issue(
            c,
            &stay_id,
            expected_version,
            &expected_document,
            &pdf_base64,
        )
    })
}

#[tauri::command]
fn confirm_discharge(
    database: State<Database>,
    stay_id: String,
    version: i32,
    handed_on: String,
) -> db::Result<()> {
    database.with(|c| crate::discharge::confirm(c, &stay_id, version, &handed_on))
}

#[tauri::command]
fn save_health_entry(
    database: State<Database>,
    stay_id: String,
    input: crate::health::HealthInput,
) -> db::Result<()> {
    database.with(|c| crate::health::save(c, &stay_id, input))
}
#[tauri::command]
fn save_clinical_entry(
    database: State<Database>,
    stay_id: String,
    input: crate::clinical::Input,
) -> db::Result<()> {
    database.with(|c| crate::clinical::save(c, &stay_id, input))
}
#[tauri::command]
fn void_clinical_followup(
    database: State<Database>,
    stay_id: String,
    id: String,
    expected_revision: i32,
) -> db::Result<()> {
    database.with(|c| crate::clinical::void_followup(c, &stay_id, &id, expected_revision))
}
#[tauri::command]
fn save_vaccination(
    database: State<Database>,
    animal_id: String,
    input: crate::vaccination::Input,
) -> db::Result<()> {
    database.with(|c| crate::vaccination::save(c, &animal_id, input))
}
#[tauri::command]
fn save_description(
    database: State<Database>,
    animal_id: String,
    input: crate::description::Description,
    expected_revision: i32,
) -> db::Result<()> {
    database.with(|c| crate::description::save(c, &animal_id, input, expected_revision))
}
#[tauri::command]
fn get_worklist(database: State<Database>) -> db::Result<Vec<crate::worklist::Item>> {
    database.with(|c| crate::worklist::list(c, chrono::Local::now().date_naive()))
}
#[tauri::command]
fn save_stay_detail(
    database: State<Database>,
    stay_id: String,
    field: String,
    value: String,
) -> db::Result<()> {
    database.with(|c| crate::gaps::save_detail(c, &stay_id, &field, &value))
}
#[tauri::command]
fn get_care(database: State<Database>, stay_id: String) -> db::Result<crate::care::Care> {
    database.with(|c| crate::care::read(c, &stay_id))
}
#[tauri::command]
fn save_care(
    database: State<Database>,
    stay_id: String,
    input: crate::care::CareInput,
    expected_admitted_on: Option<String>,
) -> db::Result<()> {
    database.with(|c| {
        crate::care::save_for_admission(c, &stay_id, input, expected_admitted_on.as_deref())
    })
}
#[tauri::command]
fn list_animals(database: State<Database>, query: String) -> db::Result<Vec<AnimalRow>> {
    database.with(|c| admission::list(c, &query))
}
#[tauri::command]
fn get_card(database: State<Database>, animal_id: String) -> db::Result<AnimalCard> {
    database.with(|c| admission::card(c, &animal_id))
}
#[tauri::command]
async fn choose_and_attach_photo(
    app: tauri::AppHandle,
    animal_id: String,
) -> db::Result<&'static str> {
    let picked = rfd::AsyncFileDialog::new()
        .set_title("Wybierz zdjęcie zwierzęcia")
        .add_filter("Zdjęcia JPEG i PNG", &["jpg", "jpeg", "png"])
        .pick_file()
        .await;
    let Some(file) = picked else {
        return Ok("cancelled");
    };
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = photo::read_file(file.path())?;
        let db = app.state::<Database>();
        db.with(|c| photo::attach(c, &animal_id, &bytes))?;
        Ok("saved")
    })
    .await
    .map_err(|_| "Nie udało się załączyć zdjęcia.")?
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum RecoveryResource {
    Releases,
    Issues,
    Folder,
}

// These actions must work even when Database::with cannot open the registry.
#[tauri::command]
async fn open_recovery_resource(
    database: State<'_, Database>,
    target: RecoveryResource,
) -> db::Result<()> {
    let (resource, message) = match target {
        RecoveryResource::Releases => (
            std::ffi::OsString::from(
                "https://github.com/rythm-of-the-red-man/ewidencja-zwierzat/releases",
            ),
            "Nie udało się otworzyć strony wydań. Sprawdź domyślną przeglądarkę.",
        ),
        RecoveryResource::Issues => (
            std::ffi::OsString::from(
                "https://github.com/rythm-of-the-red-man/ewidencja-zwierzat/issues",
            ),
            "Nie udało się otworzyć strony zgłoszeń. Sprawdź domyślną przeglądarkę.",
        ),
        RecoveryResource::Folder => (
            database.directory.clone()?.into_os_string(),
            "Nie udało się otworzyć folderu danych. Sprawdź uprawnienia do folderu.",
        ),
    };
    tauri::async_runtime::spawn_blocking(move || open::that(resource))
        .await
        .map_err(|_| message)?
        .map_err(|_| message.into())
}

#[tauri::command]
async fn open_shelter_regulation(regulation: Option<String>) -> db::Result<()> {
    let source = match regulation.as_deref() {
        None => "https://eli.gov.pl/api/acts/DU/2026/154/text.pdf#page=5",
        Some("2016/429") => "https://eur-lex.europa.eu/legal-content/PL/TXT/?uri=CELEX:32016R0429",
        Some("2019/2035") => {
            "https://eur-lex.europa.eu/legal-content/PL/TXT/?uri=CELEX:02019R2035-20260422"
        }
        _ => return Err("Nieznany akt prawny.".into()),
    };
    tauri::async_runtime::spawn_blocking(move || open::that(source))
        .await
        .map_err(|_| "Nie udało się otworzyć przeglądarki.")?
        .map_err(|_| "Nie udało się otworzyć tekstu rozporządzenia w przeglądarce.".into())
}

#[tauri::command]
fn list_outing_dogs(
    database: State<Database>,
    day: String,
) -> db::Result<Vec<crate::outings::Dog>> {
    database.with(|c| crate::outings::candidates(c, &day))
}
#[tauri::command]
fn save_outing_group(
    database: State<Database>,
    request_id: String,
    day: String,
    kind: String,
    stay_ids: Vec<String>,
) -> db::Result<()> {
    database.with(|c| crate::outings::save(c, &request_id, &day, &kind, &stay_ids))
}
#[tauri::command]
fn list_outings(
    database: State<Database>,
    from: String,
    to: String,
) -> db::Result<Vec<crate::outings::Entry>> {
    database.with(|c| crate::outings::list(c, &from, &to))
}
#[tauri::command]
fn list_stay_outings(
    database: State<Database>,
    stay_id: String,
) -> db::Result<Vec<crate::outings::Entry>> {
    database.with(|c| crate::outings::for_stay(c, &stay_id))
}
#[tauri::command]
fn correct_outing(
    database: State<Database>,
    id: String,
    expected_revision: i32,
    day: String,
    kind: String,
    voided: bool,
) -> db::Result<()> {
    database.with(|c| crate::outings::correct(c, &id, expected_revision, &day, &kind, voided))
}
#[tauri::command]
fn list_outing_exceptions(
    database: State<Database>,
    stay_id: String,
) -> db::Result<Vec<crate::outing_exceptions::Input>> {
    database.with(|c| crate::outing_exceptions::list(c, &stay_id))
}
#[tauri::command]
fn save_outing_exception(
    database: State<Database>,
    stay_id: String,
    input: crate::outing_exceptions::Input,
) -> db::Result<()> {
    database.with(|c| crate::outing_exceptions::save(c, &stay_id, &input))
}
pub fn run() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .setup(|app| {
            app.manage(crate::transfer_files::PendingImport::default());
            app.manage(crate::discharge_files::PdfCache::new(
                app.path().app_cache_dir().ok(),
            ));
            app.manage(Database {
                directory: app
                    .path()
                    .app_local_data_dir()
                    .map_err(|_| "Nie udało się ustalić katalogu danych.".to_owned()),
                connection: Mutex::new(None),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            open_recovery_resource,
            list_outing_dogs,
            save_outing_group,
            list_outings,
            list_stay_outings,
            correct_outing,
            list_outing_exceptions,
            save_outing_exception,
            crate::discharge_files::preview_outings_pdf,
            crate::discharge_files::save_outings_pdf,
            crate::animal_print::get_animal_print_data,
            crate::discharge_files::open_animal_document_pdf,
            crate::discharge_files::save_animal_document_pdf,
            crate::housing::get_stay_housing,
            crate::housing::save_housing_entry,
            crate::care_duties::get_stay_duties,
            crate::care_duties::save_chip_submission,
            crate::care_duties::withdraw_chip_submission,
            crate::care_duties::save_reproduction_assessment,
            crate::transfer_files::export_registry,
            crate::transfer_files::preview_registry_import,
            crate::transfer_files::confirm_registry_import,
            crate::transfer_files::cancel_registry_import,
            admit_animal,
            suggest_registry_number,
            fill_identity,
            save_handover,
            preview_retention,
            apply_retention,
            save_foster_placement,
            save_stay_exit,
            preview_discharge,
            list_discharge_versions,
            issue_discharge,
            confirm_discharge,
            crate::discharge_files::open_discharge_pdf,
            crate::discharge_files::save_discharge_pdf,
            crate::discharge_files::save_discharge_preview_pdf,
            crate::discharge_files::preview_discharge_pdf,
            crate::paper_files::list_paper_discharges,
            crate::paper_files::record_paper_discharge,
            crate::paper_files::attach_paper_scans,
            crate::paper_files::set_paper_discharge_date,
            crate::paper_files::open_paper_scan,
            crate::paper_files::save_paper_scan,
            crate::issuer::get_discharge_issuer,
            crate::issuer::save_discharge_issuer,
            list_animals,
            get_worklist,
            save_description,
            save_vaccination,
            save_health_entry,
            save_clinical_entry,
            void_clinical_followup,
            save_stay_detail,
            get_care,
            save_care,
            get_card,
            choose_and_attach_photo,
            open_shelter_regulation
        ])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        rfd::MessageDialog::new()
            .set_title("Ewidencja schroniska")
            .set_description(format!("Nie udało się uruchomić aplikacji. {error}"))
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opening_failure_is_reported_and_can_be_retried() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(db::FILENAME);
        std::fs::write(&path, b"unsupported contents").unwrap();
        let db = Database {
            directory: Ok(temp.path().into()),
            connection: Mutex::default(),
        };
        assert!(db.with(|c| admission::list(c, "")).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"unsupported contents");
        std::fs::rename(path, temp.path().join("foreign-file")).unwrap();
        assert!(db.with(|c| admission::list(c, "")).unwrap().is_empty());
    }
}
