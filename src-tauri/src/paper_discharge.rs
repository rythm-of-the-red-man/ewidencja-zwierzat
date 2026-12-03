use crate::{
    db::Result,
    discharge::{release_date, DischargeError},
    schema::{paper_discharge_scans as pages, paper_discharges as papers},
};
use chrono::{Local, NaiveDate};
use diesel::{
    dsl::{exists, sql},
    prelude::*,
    sql_types::BigInt,
};
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Paper {
    pub id: String,
    pub recorded_on: String,
    pub handed_on: Option<String>,
    pub note: Option<String>,
    pub scans: Vec<ScanInfo>,
}

#[derive(Debug, Serialize)]
pub struct ScanInfo {
    pub id: String,
    pub name: String,
    pub format: String,
}

#[derive(Debug, Queryable, Selectable)]
#[diesel(table_name = pages)]
pub struct ScanFile {
    pub name: String,
    pub format: String,
    pub bytes: Vec<u8>,
}

#[derive(Queryable, Selectable)]
#[diesel(table_name = papers)]
struct Header {
    id: String,
    recorded_on: String,
    handed_on: Option<String>,
    note: Option<String>,
}

pub fn list(c: &mut SqliteConnection, stay: &str) -> Result<Vec<Paper>> {
    // One consistent read, fetching only the metadata of each original page.
    let rows = papers::table
        .left_join(pages::table)
        .filter(papers::stay_id.eq(stay))
        .order((
            papers::recorded_on.desc(),
            sql::<BigInt>("paper_discharges.rowid").desc(),
            pages::id,
        ))
        .select((
            Header::as_select(),
            (pages::id, pages::name, pages::format).nullable(),
        ))
        .load::<(Header, Option<(i32, String, String)>)>(c)
        .map_err(|_| "Nie udało się odczytać ewidencji papierowych wypisów.")?;
    let mut result = Vec::<Paper>::new();
    for (header, page) in rows {
        let paper = match result.last_mut() {
            Some(last) if last.id == header.id => last,
            _ => result.push_mut(Paper {
                id: header.id,
                recorded_on: header.recorded_on,
                handed_on: header.handed_on,
                note: header.note,
                scans: Vec::new(),
            }),
        };
        if let Some((id, name, format)) = page {
            paper.scans.push(ScanInfo {
                id: id.to_string(),
                name,
                format,
            });
        }
    }
    Ok(result)
}

fn paper_id(id: &str) -> Result<String> {
    uuid::Uuid::parse_str(id)
        .map(|id| id.to_string())
        .map_err(|_| "Niepoprawny identyfikator papierowego wypisu.".into())
}

fn check_release(c: &mut SqliteConnection, stay: &str, handed_on: Option<&str>) -> Result<()> {
    let release = release_date(c, stay)?.ok_or("Najpierw odnotuj faktyczne wydanie zwierzęcia.")?;
    let today = Local::now().date_naive().to_string();
    if release > today {
        return Err("Data wydania zwierzęcia przypada w przyszłości.".into());
    }
    if let Some(day) = handed_on {
        if day.len() != 10
            || day
                .parse::<NaiveDate>()
                .ok()
                .is_none_or(|d| d.to_string() != day)
            || day < release.as_str()
            || day > today.as_str()
        {
            return Err(
                "Podaj faktyczną datę przekazania wypisu od dnia wydania zwierzęcia do dzisiaj."
                    .into(),
            );
        }
    }
    Ok(())
}

fn header(
    c: &mut SqliteConnection,
    stay: &str,
    id: &str,
) -> std::result::Result<Header, DischargeError> {
    papers::table
        .find(id)
        .filter(papers::stay_id.eq(stay))
        .select(Header::as_select())
        .first(c)
        .optional()?
        .ok_or_else(|| DischargeError("Nie znaleziono tego papierowego wypisu w pobycie.".into()))
}

fn has_page(c: &mut SqliteConnection, id: &str, page: &ScanFile) -> QueryResult<bool> {
    diesel::select(exists(
        pages::table
            .filter(pages::paper_id.eq(id))
            .filter(pages::name.eq(&page.name))
            .filter(
                sql::<BigInt>("length(paper_discharge_scans.bytes)").eq(page.bytes.len() as i64),
            )
            .filter(pages::bytes.eq(&page.bytes)),
    ))
    .get_result(c)
}

fn add_pages(c: &mut SqliteConnection, id: &str, scans: &[ScanFile]) -> QueryResult<()> {
    for scan in scans {
        if !has_page(c, id, scan)? {
            diesel::insert_into(pages::table)
                .values((
                    pages::paper_id.eq(id),
                    pages::name.eq(&scan.name),
                    pages::format.eq(&scan.format),
                    pages::bytes.eq(&scan.bytes),
                ))
                .execute(c)?;
        }
    }
    Ok(())
}

pub fn record(
    c: &mut SqliteConnection,
    stay: &str,
    id: &str,
    handed_on: Option<&str>,
    note: Option<&str>,
    scans: &[ScanFile],
) -> Result<()> {
    let id = paper_id(id)?;
    let note = note.map(str::trim).filter(|s| !s.is_empty());
    c.immediate_transaction::<_, DischargeError, _>(|c| {
        check_release(c, stay, handed_on)?;
        let previous = papers::table.find(&id)
            .select((papers::stay_id, papers::handed_on, papers::note))
            .first::<(String, Option<String>, Option<String>)>(c)
            .optional()?;
        if let Some((original_stay, original_date, original_note)) = previous {
            const CONFLICT: &str = "Ten identyfikator należy już do innego wpisu. Otwórz ponownie listę papierowych wypisów.";
            if original_stay != stay || original_note.as_deref() != note
                || handed_on.is_some() && original_date.as_deref() != handed_on
            {
                return Err(DischargeError(CONFLICT.into()));
            }
            // A retry may arrive after an unknown date was filled or further pages were attached.
            for page in scans {
                if !has_page(c, &id, page)? {
                    return Err(DischargeError(CONFLICT.into()));
                }
            }
            return Ok(());
        }
        diesel::insert_into(papers::table)
            .values((
                papers::id.eq(&id),
                papers::stay_id.eq(stay),
                papers::handed_on.eq(handed_on),
                papers::note.eq(note),
            ))
            .execute(c)?;
        add_pages(c, &id, scans)?;
        Ok(())
    })
    .map_err(|error| error.0)
}

pub fn attach(c: &mut SqliteConnection, stay: &str, id: &str, scans: &[ScanFile]) -> Result<()> {
    if scans.is_empty() {
        return Err("Wybierz przynajmniej jeden plik skanu.".into());
    }
    let id = paper_id(id)?;
    c.immediate_transaction::<_, DischargeError, _>(|c| {
        check_release(c, stay, None)?;
        header(c, stay, &id)?;
        add_pages(c, &id, scans)?;
        Ok(())
    })
    .map_err(|error| error.0)
}

pub fn date(c: &mut SqliteConnection, stay: &str, id: &str, handed_on: &str) -> Result<()> {
    let id = paper_id(id)?;
    c.immediate_transaction::<_, DischargeError, _>(|c| {
        check_release(c, stay, Some(handed_on))?;
        let paper = header(c, stay, &id)?;
        if handed_on > paper.recorded_on.as_str() {
            return Err(DischargeError(
                "Data przekazania nie może być późniejsza niż dzień odnotowania papierowego wypisu.".into()
            ));
        }
        if let Some(previous) = paper.handed_on {
            if previous == handed_on {
                return Ok(());
            }
            return Err(DischargeError(format!(
                "Datę przekazania tego wypisu już odnotowano ({previous})."
            )));
        }
        diesel::update(papers::table.find(id))
            .set(papers::handed_on.eq(handed_on))
            .execute(c)?;
        Ok(())
    })
    .map_err(|error| error.0)
}

pub fn file(c: &mut SqliteConnection, stay: &str, id: &str, scan_id: &str) -> Result<ScanFile> {
    let id = paper_id(id)?;
    let scan_id = scan_id
        .parse::<i32>()
        .map_err(|_| "Niepoprawny identyfikator skanu.")?;
    pages::table
        .inner_join(papers::table)
        .filter(papers::stay_id.eq(stay))
        .filter(pages::paper_id.eq(id))
        .filter(pages::id.eq(scan_id))
        .select(ScanFile::as_select())
        .first(c)
        .map_err(|_| "Nie udało się odczytać wskazanego skanu wypisu.".into())
}
