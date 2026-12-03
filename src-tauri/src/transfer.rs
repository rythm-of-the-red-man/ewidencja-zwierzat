mod layout;
mod package;
#[cfg(test)]
mod tests;
mod validation;

use crate::db::{self, Result};
use diesel::{
    connection::SimpleConnection,
    prelude::*,
    sql_types::{BigInt, Text},
};
use layout::{Count, Json, Schema};
use same_file::Handle;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Seek, Write},
    path::{Path, PathBuf},
};

const FORMAT: &str = "ewidencja-schroniska";
const FORMAT_VERSION: u32 = 1;
const PAGE_ROWS: usize = 128;

fn invalid() -> String {
    "Pakiet jest niekompletny, uszkodzony lub zawiera niespójne dane.".into()
}
fn database_error(_: diesel::result::Error) -> String {
    "Nie udało się odczytać lub zapisać danych ewidencji.".into()
}
struct TransactionError(String);
impl From<diesel::result::Error> for TransactionError {
    fn from(e: diesel::result::Error) -> Self {
        Self(database_error(e))
    }
}
impl From<String> for TransactionError {
    fn from(e: String) -> Self {
        Self(e)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Summary {
    shelter: String,
    animals: u64,
    stays: u64,
}
fn summary(c: &mut SqliteConnection, schema: &Schema) -> Result<Summary> {
    let count = |c: &mut SqliteConnection, sql| {
        diesel::sql_query(sql)
            .get_result::<Count>(c)
            .map(|r| r.value as u64)
            .map_err(database_error)
    };
    let shelter = if schema.tables.iter().any(|t| t.name == "discharge_issuer") {
        diesel::sql_query("SELECT name AS value FROM discharge_issuer WHERE id=1")
            .get_result::<Json>(c)
            .map_err(|_| invalid())?
            .value
    } else {
        String::new()
    };
    Ok(Summary {
        shelter,
        animals: count(c, "SELECT count(*) AS value FROM animals")?,
        stays: count(c, "SELECT count(*) AS value FROM stays")?,
    })
}

#[derive(QueryableByName, PartialEq, Debug)]
pub(crate) struct Stamp {
    #[diesel(sql_type = BigInt)]
    local: i64,
    #[diesel(sql_type = BigInt)]
    other: i64,
    #[diesel(sql_type = BigInt)]
    schema_version: i64,
}
fn stamp(c: &mut SqliteConnection) -> Result<Stamp> {
    diesel::sql_query("SELECT total_changes() AS local, data_version AS other, schema_version FROM pragma_data_version, pragma_schema_version")
        .get_result(c).map_err(database_error)
}

pub(crate) struct Stage {
    // SQLite owns the private temporary database and removes it when closed.
    connection: SqliteConnection,
    schema: Schema,
    pub package: Summary,
    pub exported_at: String,
}
fn temporary_db() -> Result<SqliteConnection> {
    let mut c = SqliteConnection::establish("")
        .map_err(|_| "Nie można utworzyć tymczasowej bazy pakietu.")?;
    c.batch_execute("PRAGMA foreign_keys=ON")
        .map_err(database_error)?;
    Ok(c)
}
pub(crate) fn stage(file: File) -> Result<Stage> {
    let mut archive = package::Archive::open(file)?;
    let manifest = archive.manifest()?;
    let mut c = temporary_db()?;
    db::create_import_schema(&mut c, &manifest.schema_version)?;
    let original = Schema::trusted(&mut c)?;
    c.immediate_transaction::<_, TransactionError, _>(|c| {
        original.clear(c)?;
        archive.load(c, &original, &manifest)?;
        original.restore_triggers(c)?;
        if summary(c, &original)? != manifest.summary {
            return Err(invalid().into());
        }
        Ok(())
    })
    .map_err(|e| e.0)?;
    db::upgrade_import(&mut c)?;
    let current = Schema::trusted(&mut c)?;
    validation::registry(&mut c, &current)?;
    Ok(Stage {
        connection: c,
        schema: current,
        package: manifest.summary,
        exported_at: manifest.exported_at,
    })
}
struct ExportDestination {
    path: PathBuf,
    original: Option<Handle>,
}

impl ExportDestination {
    fn open(path: &Path, protected: Option<&Candidate>) -> Result<Self> {
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("zip"))
        {
            return Err("Wybierz nazwę pliku z rozszerzeniem .zip.".into());
        }
        let name = path.file_name().ok_or("Niepoprawna nazwa eksportu.")?;
        let directory = path
            .parent()
            .ok_or("Niepoprawna ścieżka eksportu.")?
            .canonicalize()
            .map_err(|_| "Nie można otworzyć wybranego katalogu.")?;
        let path = directory.join(name);
        let original = Self::handle(&path)?;
        let destination = Self { path, original };
        destination.check(protected)?;
        Ok(destination)
    }

    fn handle(path: &Path) -> Result<Option<Handle>> {
        match Handle::from_path(path) {
            Ok(handle) => Ok(Some(handle)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err("Nie można sprawdzić pliku docelowego eksportu.".into()),
        }
    }

    fn check(&self, protected: Option<&Candidate>) -> Result<()> {
        let current = Self::handle(&self.path)?;
        if let Some(source) = protected {
            if self.path == source.canonical_path
                || self.path == source.path
                || current.as_ref() == Some(&source.identity)
            {
                return Err("To plik wybrany do importu. Zapisz obecną ewidencję pod inną nazwą lub w innym katalogu.".into());
            }
        }
        if self.original != current {
            return Err(
                "Plik docelowy zmienił się podczas eksportu. Wybierz miejsce ponownie.".into(),
            );
        }
        Ok(())
    }

    fn publish(self, tmp: tempfile::NamedTempFile, protected: Option<&Candidate>) -> Result<()> {
        self.check(protected)?;
        if self.original.is_some() {
            tmp.persist(&self.path)
        } else {
            // A file appearing between the final check and rename is never overwritten.
            tmp.persist_noclobber(&self.path)
        }
        .map_err(|_| "Nie udało się zapisać eksportu w wybranym miejscu.")?;
        Ok(())
    }
}

pub(crate) fn export(
    c: &mut SqliteConnection,
    path: &Path,
    protected: Option<&Candidate>,
) -> Result<()> {
    let destination = ExportDestination::open(path, protected)?;
    let dir = destination
        .path
        .parent()
        .ok_or("Niepoprawna ścieżka eksportu.")?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)
        .map_err(|_| "Nie można utworzyć pliku w wybranym katalogu.")?;
    c.transaction::<_, TransactionError, _>(|c| {
        let version = db::history(c)?.pop().ok_or_else(invalid)?;
        let mut reference = temporary_db()?;
        db::create_import_schema(&mut reference, &version)?;
        let schema = Schema::trusted(&mut reference)?;
        let totals = summary(c, &schema)?;
        package::write(tmp.as_file_mut(), c, &schema, &version, totals)?;
        Ok(())
    })
    .map_err(|e| e.0)?;
    tmp.as_file()
        .sync_all()
        .map_err(|_| "Nie udało się utrwalić pliku eksportu.")?;
    // Verify the exact bytes that will be published, including the original files.
    stage(
        tmp.reopen()
            .map_err(|_| "Nie można sprawdzić zapisanego pakietu.")?,
    )?;
    destination.publish(tmp, protected)
}

pub(crate) struct Candidate {
    pub stage: Stage,
    path: PathBuf,
    canonical_path: PathBuf,
    identity: Handle,
    hash: [u8; 32],
    expected: Stamp,
}
fn hash_and_copy(file: &mut File, copy: &mut impl Write) -> Result<[u8; 32]> {
    let metadata = file.metadata().map_err(|_| "Nie można sprawdzić pliku.")?;
    if !metadata.is_file() || metadata.len() > package::MAX_ARCHIVE {
        return Err("Wskaż zwykły plik ZIP w obsługiwanym rozmiarze.".into());
    }
    let mut total = 0u64;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 128 * 1024];
    loop {
        let bytes = file
            .read(&mut buffer)
            .map_err(|_| "Nie udało się odczytać całego pliku.")?;
        if bytes == 0 {
            break;
        }
        total += bytes as u64;
        if total > package::MAX_ARCHIVE {
            return Err(invalid());
        }
        hash.update(&buffer[..bytes]);
        copy.write_all(&buffer[..bytes])
            .map_err(|_| "Nie można przygotować prywatnej kopii pakietu. Sprawdź wolne miejsce.")?;
    }
    Ok(hash.finalize().into())
}

fn snapshot(file: &mut File) -> Result<(File, [u8; 32])> {
    let mut copy =
        tempfile::tempfile().map_err(|_| "Nie można utworzyć tymczasowego pliku pakietu.")?;
    let hash = hash_and_copy(file, &mut copy)?;
    copy.rewind()
        .map_err(|_| "Nie można odczytać tymczasowego pliku.")?;
    Ok((copy, hash))
}
impl Candidate {
    pub fn preview(c: &mut SqliteConnection, path: PathBuf) -> Result<(Self, Summary)> {
        let canonical_path = path
            .canonicalize()
            .map_err(|_| "Nie można odczytać wybranego pliku.")?;
        let mut file = File::open(&path).map_err(|_| "Nie można odczytać wybranego pliku.")?;
        let identity =
            Handle::from_file(file.try_clone().map_err(|_| "Nie można sprawdzić pliku.")?)
                .map_err(|_| "Nie można ustalić tożsamości pliku.")?;
        // The digest and SQLite reconstruction must describe exactly the same bytes,
        // even if the selected path is replaced or modified while preview is running.
        let (immutable, hash) = snapshot(&mut file)?;
        let mut stage = stage(immutable)?;
        // Obtain the counts and change markers from one read snapshot.
        let (expected, live) = c
            .transaction::<_, TransactionError, _>(|c| {
                stage.check_local_retention(c)?;
                Ok((stamp(c)?, summary(c, &stage.schema)?))
            })
            .map_err(|e| e.0)?;
        Ok((
            Self {
                stage,
                identity,
                canonical_path,
                path,
                hash,
                expected,
            },
            live,
        ))
    }
    pub fn confirm(self, c: &mut SqliteConnection) -> Result<()> {
        let mut file = File::open(&self.path).map_err(|_| "Nie można odczytać wybranego pliku.")?;
        if hash_and_copy(&mut file, &mut std::io::sink())? != self.hash {
            return Err("Plik zmienił się po podglądzie. Wybierz go ponownie.".into());
        }
        self.stage.replace(c, self.expected, || Ok(()))
    }
}
impl Stage {
    fn check_local_retention(&mut self, live: &mut SqliteConnection) -> Result<()> {
        #[derive(QueryableByName)]
        struct Decision {
            #[diesel(sql_type = Text)]
            stay_id: String,
            #[diesel(sql_type = Text)]
            category: String,
        }
        let known = diesel::sql_query("SELECT stay_id,category FROM local_retention_history")
            .load_iter::<Decision, diesel::connection::DefaultLoadingMode>(live)
            .map_err(database_error)?;
        self.connection.transaction::<_, TransactionError, _>(|stage| {
            for decision in known {
                let decision = decision.map_err(database_error)?;
                diesel::sql_query("INSERT OR IGNORE INTO local_retention_history(stay_id,category) VALUES (?,?)")
                    .bind::<Text,_>(decision.stay_id).bind::<Text,_>(decision.category)
                    .execute(stage).map_err(database_error)?;
            }
            let conflict = diesel::sql_query("SELECT EXISTS (
                SELECT 1 FROM local_retention_history h JOIN stays s ON s.id=h.stay_id
                WHERE NOT EXISTS (SELECT 1 FROM retention_decisions d WHERE d.stay_id=h.stay_id AND d.category=h.category)
            ) AS value").get_result::<Count>(stage).map_err(database_error)?;
            if conflict.value != 0 {
                return Err(TransactionError("Ten pakiet zawiera pobyt w wersji sprzed decyzji o usunięciu danych. Wybierz eksport zapisany po tej decyzji.".into()));
            }
            Ok(())
        }).map_err(|e| e.0)
    }

    fn replace(
        mut self,
        live: &mut SqliteConnection,
        expected: Stamp,
        after_clear: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        // The live file and all triggers are covered by SQLite's rollback journal.
        // BEGIN IMMEDIATE also excludes concurrent writers during the final check.
        live.immediate_transaction::<_,TransactionError,_>(|live| {
            if stamp(live)? != expected { return Err(TransactionError("Ewidencja zmieniła się po podglądzie. Wczytaj plik ponownie i sprawdź obie ewidencje.".into())); }
            self.schema.clear(live)?;
            after_clear()?;
            for table in &self.schema.tables {
                table.pages(&mut self.connection, |src, rows| {
                    for row in rows {
                        let bytes = table.blobs.iter().map(|i| table.blob(src,&row,*i)).collect::<Result<_>>()?;
                        table.insert(live,&row,bytes)?;
                    }
                    Ok(())
                })?;
            }
            self.schema.restore_triggers(live)?;
            live.batch_execute("INSERT OR IGNORE INTO local_retention_history(stay_id,category) SELECT stay_id,category FROM retention_decisions").map_err(database_error)?;
            db::check(live)?;
            Ok(())
        }).map_err(|e| e.0)
    }
}
