use crate::{
    db::Result,
    desktop::Database,
    transfer::{self, Candidate, Summary},
};
use serde::Serialize;
use std::sync::Mutex;
use tauri::{Manager, State};

#[derive(Default)]
pub(crate) struct PendingImport(Mutex<Option<(String, Candidate)>>);
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Preview {
    token: String,
    exported_at: String,
    package: Summary,
    current: Summary,
}

#[tauri::command]
pub(crate) async fn export_registry(app: tauri::AppHandle) -> Result<bool> {
    let name = format!("ewidencja-{}.zip", chrono::Local::now().format("%Y-%m-%d"));
    let file = rfd::AsyncFileDialog::new()
        .set_title("Eksportuj dane schroniska")
        .add_filter("Pakiet ewidencji ZIP", &["zip"])
        .set_file_name(name)
        .save_file()
        .await;
    let Some(file) = file else {
        return Ok(false);
    };
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Database>().with(|c| {
            let state = app.state::<PendingImport>();
            let pending = state
                .0
                .lock()
                .map_err(|_| "Nie można sprawdzić podglądu importu.")?;
            transfer::export(
                c,
                file.path(),
                pending.as_ref().map(|(_, candidate)| candidate),
            )
        })?;
        Ok(true)
    })
    .await
    .map_err(|_| "Nie udało się wykonać eksportu.")?
}

#[tauri::command]
pub(crate) async fn preview_registry_import(app: tauri::AppHandle) -> Result<Option<Preview>> {
    let file = rfd::AsyncFileDialog::new()
        .set_title("Wybierz pakiet ewidencji")
        .add_filter("Pakiet ewidencji ZIP", &["zip"])
        .pick_file()
        .await;
    let Some(file) = file else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Database>().with(|c| {
            let (candidate, current) = Candidate::preview(c, file.path().to_owned())?;
            let token = uuid::Uuid::new_v4().to_string();
            let preview = Preview {
                token: token.clone(),
                exported_at: candidate.stage.exported_at.clone(),
                package: candidate.stage.package.clone(),
                current,
            };
            *app.state::<PendingImport>()
                .0
                .lock()
                .map_err(|_| "Nie można udostępnić podglądu.")? = Some((token, candidate));
            Ok(Some(preview))
        })
    })
    .await
    .map_err(|_| "Nie udało się sprawdzić importu.")?
}

impl PendingImport {
    fn take(&self, token: &str) -> Result<Candidate> {
        let mut pending = self.0.lock().map_err(|_| "Nie można odczytać podglądu.")?;
        if !pending.as_ref().is_some_and(|(key, _)| key == token) {
            return Err("Podgląd wygasł. Wybierz plik ponownie.".into());
        }
        Ok(pending.take().unwrap().1)
    }
}
#[tauri::command]
pub(crate) async fn confirm_registry_import(app: tauri::AppHandle, token: String) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Database>()
            .with(|c| app.state::<PendingImport>().take(&token)?.confirm(c))
    })
    .await
    .map_err(|_| "Nie udało się wczytać ewidencji.")?
}
#[tauri::command]
pub(crate) fn cancel_registry_import(pending: State<PendingImport>, token: String) -> Result<()> {
    pending.take(&token).map(drop)
}
