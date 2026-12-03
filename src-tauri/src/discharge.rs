use crate::{db::Result, discharge_content, schema::discharge_versions as copies, worklist::Item};
use base64::{engine::general_purpose::STANDARD, Engine};
use chrono::{Local, NaiveDate};
use diesel::{
    prelude::*,
    sql_types::{Nullable, Text},
};
use serde::Serialize;

pub use discharge_content::Document;

pub(crate) fn has_stored_discharge() -> diesel::expression::SqlLiteral<diesel::sql_types::Bool> {
    diesel::dsl::sql(
        "EXISTS (SELECT 1 FROM discharge_versions WHERE stay_id = stays.id)
         OR EXISTS (SELECT 1 FROM paper_discharges WHERE stay_id = stays.id)",
    )
}

// Diesel CLI generates table definitions. The view selects eligible stays and their actual release date.
diesel::table! {
    discharge_stays (stay_id) {
        stay_id -> Text,
        animal_id -> Text,
        admitted_on -> Text,
        released_on -> Nullable<Text>,
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub version: i32,
    pub created_on: String,
    pub handed_on: Option<String>,
    pub document: Document,
}

// Listing or confirming versions never needs to load their PDFs.
#[derive(Queryable, Selectable)]
#[diesel(table_name = copies)]
struct StoredVersion {
    version: i32,
    created_on: String,
    handed_on: Option<String>,
    document: String,
}

impl StoredVersion {
    fn decode(self) -> Result<Version> {
        let document = serde_json::from_str(&self.document)
            .map_err(|_| "Nie udało się odczytać treści zachowanej wersji wypisu.")?;
        Ok(Version {
            version: self.version,
            created_on: self.created_on,
            handed_on: self.handed_on,
            document,
        })
    }
}

pub(crate) struct DischargeError(pub(crate) String);
impl From<diesel::result::Error> for DischargeError {
    fn from(_: diesel::result::Error) -> Self {
        Self("Nie udało się wykonać operacji na wypisie w bazie danych.".into())
    }
}
impl From<String> for DischargeError {
    fn from(message: String) -> Self {
        Self(message)
    }
}

pub(crate) fn release_date(c: &mut SqliteConnection, stay: &str) -> Result<Option<String>> {
    crate::retention::ensure_active(c, stay, crate::retention::Category::Documents)?;
    discharge_stays::table
        .find(stay)
        .select(discharge_stays::released_on)
        .first::<Option<String>>(c)
        .optional()
        .map_err(|_| "Nie udało się sprawdzić pobytu.")?
        .ok_or_else(|| "Wypis jest dostępny dla psa lub kota podczas pobytu i po odnotowaniu wydania zwierzęcia.".into())
}

pub fn preview(c: &mut SqliteConnection, stay: &str) -> Result<Document> {
    c.transaction::<_, DischargeError, _>(|c| {
        release_date(c, stay)?;
        Ok(discharge_content::preview(c, stay)?)
    })
    .map_err(|e| e.0)
}

pub fn list(c: &mut SqliteConnection, stay: &str) -> Result<Vec<Version>> {
    copies::table
        .filter(copies::stay_id.eq(stay))
        .order(copies::version.desc())
        .select(StoredVersion::as_select())
        .load(c)
        .map_err(|_| "Nie udało się odczytać wersji wypisu.")?
        .into_iter()
        .map(StoredVersion::decode)
        .collect()
}

pub fn pdf(c: &mut SqliteConnection, stay: &str, version: i32) -> Result<Vec<u8>> {
    copies::table
        .find((stay, version))
        .select(copies::pdf)
        .first(c)
        .map_err(|_| "Nie udało się odczytać pliku PDF wskazanej wersji wypisu.".into())
}

pub(crate) fn decode_pdf(encoded: &str) -> Result<Vec<u8>> {
    const MAX_BYTES: usize = 32 * 1024 * 1024;
    if encoded.len() > MAX_BYTES.div_ceil(3) * 4 {
        return Err("Plik PDF przekracza 32 MiB.".into());
    }
    let bytes = STANDARD
        .decode(encoded)
        .map_err(|_| "Niepoprawne dane pliku PDF.")?;
    if bytes.len() > MAX_BYTES {
        return Err("Plik PDF przekracza 32 MiB.".into());
    }
    if !bytes.starts_with(b"%PDF-") || !bytes.trim_ascii_end().ends_with(b"%%EOF") {
        return Err("Plik jest niekompletny lub ma format inny niż PDF.".into());
    }
    Ok(bytes)
}

pub fn issue(
    c: &mut SqliteConnection,
    stay: &str,
    expected_version: i32,
    expected_document: &Document,
    pdf_base64: &str,
) -> Result<Version> {
    let bytes = decode_pdf(pdf_base64)?;
    c.immediate_transaction::<_, DischargeError, _>(|c| {
        let released = release_date(c, stay)?.ok_or_else(|| {
            DischargeError("Najpierw odnotuj faktyczne wydanie zwierzęcia.".into())
        })?;
        let today = Local::now().date_naive().to_string();
        if released > today {
            return Err(DischargeError("Data wydania zwierzęcia przypada w przyszłości.".into()));
        }
        let document = discharge_content::preview(c, stay)?;
        if &document != expected_document {
            return Err(DischargeError("Dane wypisu zmieniły się od otwarcia podglądu. Odśwież podgląd i sprawdź jego treść.".into()));
        }
        let latest = copies::table
            .filter(copies::stay_id.eq(stay))
            .order(copies::version.desc())
            .select(StoredVersion::as_select())
            .first(c)
            .optional()?
            .map(StoredVersion::decode)
            .transpose()?;
        let latest_version = latest.as_ref().map_or(0, |row| row.version);
        if let Some(latest) = latest {
            if latest.document == document {
                if expected_version == latest.version - 1 {
                    return Ok(latest);
                }
                if expected_version == latest.version {
                    return Err(DischargeError("Treść jest zgodna z ostatnią wersją. Wybierz jej zachowaną kopię.".into()));
                }
            }
        }
        if expected_version != latest_version {
            return Err(DischargeError("Lista wersji wypisu zmieniła się. Otwórz ponownie wypis i sprawdź ostatnią wersję.".into()));
        }
        let version = latest_version.checked_add(1)
            .ok_or_else(|| DischargeError("Osiągnięto maksymalną liczbę wersji wypisu.".into()))?;
        let json = serde_json::to_string(&document)
            .map_err(|_| DischargeError("Nie udało się przygotować treści wypisu.".into()))?;
        diesel::insert_into(copies::table)
            .values((
                copies::stay_id.eq(stay),
                copies::version.eq(version),
                copies::created_on.eq(&today),
                copies::document.eq(json),
                copies::pdf.eq(&bytes),
            ))
            .execute(c)?;
        Ok(Version { version, created_on: today, handed_on: None, document })
    })
    .map_err(|e| e.0)
}

pub fn confirm(c: &mut SqliteConnection, stay: &str, version: i32, handed_on: &str) -> Result<()> {
    let day = handed_on
        .parse::<NaiveDate>()
        .ok()
        .filter(|date| handed_on.len() == 10 && date.to_string() == handed_on);
    if day.is_none_or(|date| date > Local::now().date_naive()) {
        return Err("Podaj faktyczną datę przekazania wypisu, najpóźniej dzisiejszą.".into());
    }
    c.immediate_transaction::<_, DischargeError, _>(|c| {
        let released = release_date(c, stay)?.ok_or_else(|| {
            DischargeError("Przekazanie wypisu wymaga odnotowanego wydania zwierzęcia.".into())
        })?;
        let target = copies::table.find((stay, version));
        let (created, confirmed) = target
            .select((copies::created_on, copies::handed_on))
            .first::<(String, Option<String>)>(c)
            .optional()?
            .ok_or_else(|| DischargeError("Nie znaleziono tej wersji wypisu w pobycie.".into()))?;
        if handed_on < released.as_str() || handed_on < created.as_str() {
            return Err(DischargeError("Data przekazania wypisu nie może poprzedzać wydania zwierzęcia ani utworzenia tej wersji.".into()));
        }
        if let Some(confirmed) = confirmed {
            if confirmed == handed_on {
                return Ok(());
            }
            return Err(DischargeError(format!("Przekazanie tej wersji zostało już potwierdzone z datą {confirmed}.")));
        }
        diesel::update(target).set(copies::handed_on.eq(handed_on)).execute(c)?;
        Ok(())
    })
    .map_err(|e| e.0)
}

pub(crate) fn items(c: &mut SqliteConnection) -> Result<Vec<Item>> {
    #[derive(QueryableByName)]
    struct Outstanding {
        #[diesel(sql_type = Text)]
        animal_id: String,
        #[diesel(sql_type = Text)]
        stay_id: String,
        #[diesel(sql_type = Text)]
        admitted_on: String,
        #[diesel(sql_type = Text)]
        released_on: String,
        #[diesel(sql_type = Text)]
        target: String,
        #[diesel(sql_type = Nullable<Text>)]
        field: Option<String>,
        #[diesel(sql_type = Text)]
        label: String,
    }
    let rows = diesel::sql_query(
        "WITH numbered_papers AS (
            SELECT id, stay_id, handed_on,
                   row_number() OVER (PARTITION BY stay_id ORDER BY recorded_on, rowid) AS number
            FROM paper_discharges
         ), paper_gaps(stay_id, paper_id, label) AS (
            SELECT p.stay_id, p.id, 'Dołącz skan papierowego wypisu (wpis ' || p.number || ')'
            FROM numbered_papers p
            WHERE NOT EXISTS (SELECT 1 FROM paper_discharge_scans WHERE paper_id = p.id)
            UNION ALL
            SELECT stay_id, id, 'Ustal datę przekazania papierowego wypisu (wpis ' || number || ')'
            FROM numbered_papers WHERE handed_on IS NULL
         )
         SELECT s.animal_id, s.stay_id, s.admitted_on, s.released_on, 'discharge' AS target,
                CASE WHEN d.version IS NULL THEN 'verifyCopy' END AS field,
                CASE WHEN d.version IS NULL THEN 'Sprawdź, czy przekazano wypis i zachowano kopię'
                     ELSE 'Potwierdź przekazanie wypisu – wersja ' || d.version END AS label
         FROM discharge_stays s LEFT JOIN discharge_versions d
             ON d.stay_id = s.stay_id AND d.version = (
                 SELECT MAX(version) FROM discharge_versions WHERE stay_id = s.stay_id)
         WHERE s.released_on IS NOT NULL AND d.handed_on IS NULL
             AND NOT EXISTS (SELECT 1 FROM retention_decisions WHERE stay_id=s.stay_id AND category='documents')
             AND (d.version IS NOT NULL OR NOT EXISTS (
                 SELECT 1 FROM paper_discharges WHERE stay_id = s.stay_id))
         UNION ALL
         SELECT s.animal_id, s.stay_id, s.admitted_on, s.released_on, 'paperDischarge', g.paper_id, g.label
         FROM discharge_stays s JOIN paper_gaps g ON g.stay_id = s.stay_id
         WHERE s.released_on IS NOT NULL",
    )
    .load::<Outstanding>(c)
    .map_err(|_| "Nie udało się sprawdzić braków dotyczących wypisów.")?;
    Ok(rows
        .into_iter()
        .map(|row| Item {
            animal_id: row.animal_id,
            stay_id: row.stay_id,
            admitted_on: row.admitted_on,
            target: row.target,
            field: row.field,
            label: row.label,
            source: if row.released_on.as_str() < "2026-03-18" {
                "Dokumentacja archiwalna wydania".into()
            } else {
                "Rozporządzenie w sprawie wymagań dla schronisk, § 12 ust. 1–2".into()
            },
            kind: "gap".into(),
            year: None,
            due_on: None,
        })
        .collect())
}
