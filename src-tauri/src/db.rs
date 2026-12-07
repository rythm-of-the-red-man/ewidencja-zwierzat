use diesel::{
    connection::SimpleConnection,
    prelude::*,
    sql_types::{Integer, Text},
};
use diesel_migrations::{embed_migrations, EmbeddedMigrations, MigrationHarness};
use std::{fs, path::Path};

pub const FILENAME: &str = "ewidencja.sqlite3";
const FORMAT_ID: i32 = 1396918348;
const VERSIONS: &[&str] = &[
    "0001", "0002", "0003", "0004", "0005", "0006", "0007", "0008", "0009", "0010", "0011", "0012",
    "0013", "0014", "0015", "0016", "0017", "0018", "0019", "0020", "0021", "0022", "0023", "0024",
    "0025", "0026",
];
const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");
pub type Result<T> = std::result::Result<T, String>;

#[derive(QueryableByName)]
struct Version {
    #[diesel(sql_type = Text)]
    version: String,
}
#[derive(QueryableByName)]
struct Number {
    #[diesel(sql_type = Integer)]
    value: i32,
}
#[derive(QueryableByName)]
struct Check {
    #[diesel(sql_type = Text)]
    integrity_check: String,
}

fn connect(path: &Path, mode: &str) -> Result<SqliteConnection> {
    let mut url = tauri::Url::from_file_path(path).map_err(|_| "Niepoprawna ścieżka bazy.")?;
    url.query_pairs_mut().append_pair("mode", mode);
    let mut c = SqliteConnection::establish(url.as_str())
        .map_err(|_| "Nie udało się otworzyć bazy danych.")?;
    c.batch_execute("PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000; PRAGMA secure_delete=ON;")
        .map_err(|_| "Nie udało się skonfigurować bazy.")?;
    Ok(c)
}

pub(crate) fn history(c: &mut SqliteConnection) -> Result<Vec<String>> {
    let id: Number = diesel::sql_query("SELECT application_id AS value FROM pragma_application_id")
        .get_result(c)
        .map_err(|_| "Nie można odczytać formatu bazy.")?;
    if id.value != FORMAT_ID {
        return Err("Nierozpoznany format bazy danych.".into());
    }
    let versions =
        diesel::sql_query("SELECT version FROM __diesel_schema_migrations ORDER BY version")
            .load::<Version>(c)
            .map_err(|_| "Brak historii migracji.")?;
    let versions: Vec<_> = versions.into_iter().map(|v| v.version).collect();
    if versions.is_empty()
        || !VERSIONS.starts_with(&versions.iter().map(String::as_str).collect::<Vec<_>>())
    {
        return Err(
            "Historia bazy jest nowsza lub nierozpoznana. Użyj zgodnej wersji aplikacji.".into(),
        );
    }
    Ok(versions)
}

#[derive(QueryableByName, PartialEq)]
struct Definition {
    #[diesel(sql_type = Text)]
    sql: String,
}
fn definitions(c: &mut SqliteConnection) -> Result<Vec<Definition>> {
    diesel::sql_query("SELECT sql FROM sqlite_schema WHERE tbl_name IN ('animals','stays','photos','registry_counter','stay_sender_history','stay_care','quarantine_observations','care_history','stay_detail_history','stay_exits','health_entries','current_health_entries','animal_descriptions','vaccination_entries','current_vaccinations','clinical_records','clinical_revisions','current_clinical_entries','discharge_versions','discharge_stays','paper_discharges','paper_discharge_scans','discharge_issuer','outing_records','outing_revisions','current_outings','outing_exceptions','current_outing_exceptions','housing_entries','current_housing_entries','housing_legacy_stays','chip_submissions','reproduction_assessments','retention_decisions','retention_document_metadata','local_retention_history','foster_placements','current_foster_placements') AND type IN ('table','index','trigger','view') AND sql IS NOT NULL ORDER BY name")
        .load(c).map_err(|_| "Nie można odczytać struktury bazy.".into())
}

// A pre-release build recorded 0025 before withdrawals were added. Only rebuild
// this exact layout, on migration.work, before 0026 installs retention triggers.
fn upgrade_legacy_foster(c: &mut SqliteConnection) -> Result<()> {
    let mut legacy =
        SqliteConnection::establish(":memory:").map_err(|_| "Błąd przygotowania schematu.")?;
    create_import_schema(&mut legacy, "0024")?;
    legacy
        .batch_execute(include_str!("../compat/0025_foster_without_voided.sql"))
        .map_err(|_| "Błąd przygotowania schematu.")?;
    if definitions(c)? != definitions(&mut legacy)? {
        // The released 0025 already has voided. Unknown layouts still have to
        // pass the normal post-migration schema check before replacing the file.
        return Ok(());
    }
    c.transaction::<_, diesel::result::Error, _>(|c| {
        c.batch_execute("CREATE TEMP TABLE saved_foster AS
            SELECT rowid AS old_rowid, * FROM foster_placements;")?;
        c.batch_execute(include_str!("../migrations/0025_foster_placements/down.sql"))?;
        c.batch_execute(include_str!("../migrations/0025_foster_placements/up.sql"))?;
        c.batch_execute(
            "INSERT INTO foster_placements(rowid,id,revision,stay_id,started_on,returned_on,
                caregiver_name,caregiver_surname,caregiver_address,voided,recorded_at)
             SELECT old_rowid,id,revision,stay_id,started_on,returned_on,
                caregiver_name,caregiver_surname,caregiver_address,0,recorded_at
             FROM temp.saved_foster;
             DROP TABLE temp.saved_foster;",
        )
    })
    .map_err(|_| "Nie udało się zaktualizować rejestru domów tymczasowych. Dotychczasowa baza jest zachowana.".into())
}

fn verify_schema(c: &mut SqliteConnection) -> Result<()> {
    let mut reference =
        SqliteConnection::establish(":memory:").map_err(|_| "Błąd przygotowania schematu.")?;
    reference
        .run_pending_migrations(MIGRATIONS)
        .map_err(|_| "Błąd przygotowania schematu.")?;
    if definitions(c)? != definitions(&mut reference)? {
        return Err("Struktura bazy jest niezgodna z tą wersją aplikacji.".into());
    }
    Ok(())
}

pub(crate) fn check(c: &mut SqliteConnection) -> Result<()> {
    let result: Vec<Check> = diesel::sql_query("PRAGMA integrity_check")
        .load(c)
        .map_err(|_| "Błąd kontroli spójności.")?;
    let fk: Number = diesel::sql_query("SELECT COUNT(*) AS value FROM pragma_foreign_key_check")
        .get_result(c)
        .map_err(|_| "Błąd kontroli powiązań.")?;
    if result.len() != 1
        || result[0].integrity_check != "ok"
        || fk.value != 0
        || history(c)?.len() != VERSIONS.len()
    {
        return Err("Baza po aktualizacji nie przeszła kontroli spójności.".into());
    }
    verify_schema(c)
}

/// Rebuild the package's original schema using only migrations shipped with this app.
pub(crate) fn create_import_schema(c: &mut SqliteConnection, version: &str) -> Result<()> {
    let count = VERSIONS
        .iter()
        .position(|v| *v == version)
        .ok_or("Nieobsługiwana wersja schematu pakietu. Użyj zgodnej wersji aplikacji.")?
        + 1;
    let pending = c
        .pending_migrations(MIGRATIONS)
        .map_err(|_| "Nie można odczytać migracji programu.")?;
    for migration in pending.iter().take(count) {
        c.run_migration(migration.as_ref())
            .map_err(|_| "Nie można przygotować schematu pakietu.")?;
    }
    if history(c)?.last().map(String::as_str) != Some(version) {
        return Err("Nie można przygotować wersji schematu pakietu.".into());
    }
    Ok(())
}

pub(crate) fn upgrade_import(c: &mut SqliteConnection) -> Result<()> {
    c.run_pending_migrations(MIGRATIONS)
        .map_err(|_| "Nie udało się zaktualizować wczytanej ewidencji.")?;
    check(c)
}

fn clear_work(dir: &Path) -> Result<()> {
    // One running app owns this directory. Only the active filename is authoritative.
    for suffix in ["", "-journal", "-wal", "-shm"] {
        match fs::remove_file(dir.join(format!("migration.work{suffix}"))) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err("Nie można przygotować pliku roboczego.".into())
            }
            _ => (),
        }
    }
    Ok(())
}

fn inspect_source(dir: &Path, path: &Path, work: &Path) -> Result<(SqliteConnection, Vec<String>)> {
    let mut source = connect(path, "ro")?;
    let journal = dir.join(format!("{FILENAME}-journal"));
    match history(&mut source) {
        Ok(versions) => return Ok((source, versions)),
        Err(error) if !journal.is_file() => return Err(error),
        Err(_) => (),
    }
    drop(source);
    // SQLite must write to roll back a hot journal. Verify its recovered format
    // on a copy before giving SQLite write access to the user's original.
    fs::copy(path, work)
        .and_then(|_| fs::copy(&journal, dir.join("migration.work-journal")))
        .map_err(|_| "Nie można przygotować plików odzyskiwania bazy.")?;
    let mut probe = connect(work, "rw")?;
    history(&mut probe)?;
    drop(probe);
    clear_work(dir)?;
    let mut recovered = connect(path, "rw")?;
    let versions = history(&mut recovered)?;
    Ok((recovered, versions))
}

pub fn open(dir: &Path) -> Result<SqliteConnection> {
    fs::create_dir_all(dir).map_err(|_| "Nie udało się utworzyć katalogu danych.")?;
    let path = dir.join(FILENAME);
    let work = dir.join("migration.work");
    let mut from_v25 = false;
    clear_work(dir)?;
    if path
        .try_exists()
        .map_err(|_| "Nie można odczytać katalogu danych.")?
    {
        let (mut source, versions) = inspect_source(dir, &path, &work)?;
        if versions.len() == VERSIONS.len() {
            verify_schema(&mut source)?;
            drop(source);
            return connect(&path, "rw");
        }
        from_v25 = versions.last().is_some_and(|v| v == "0025");
        diesel::sql_query("VACUUM INTO ?")
            .bind::<Text, _>(work.to_str().ok_or("Niepoprawna ścieżka.")?)
            .execute(&mut source)
            .map_err(|_| "Nie udało się przygotować kopii roboczej bazy.")?;
    }
    let mut c = connect(&work, "rwc")?;
    if from_v25 {
        upgrade_legacy_foster(&mut c)?;
    }
    c.run_pending_migrations(MIGRATIONS)
        .map_err(|_| "Migracja nie powiodła się. Dotychczasowa baza jest zachowana.")?;
    check(&mut c)?;
    drop(c);
    fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&work)
        .and_then(|f| f.sync_all())
        .map_err(|_| "Nie udało się utrwalić bazy.")?;
    fs::rename(&work, &path).map_err(|_| "Nie udało się przełączyć bazy.")?;
    #[cfg(unix)]
    fs::File::open(dir)
        .and_then(|f| f.sync_all())
        .map_err(|_| "Nie udało się utrwalić zmiany katalogu.")?;
    connect(&path, "rw")
}
