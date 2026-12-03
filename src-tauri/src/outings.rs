use crate::{
    db::Result,
    schema::{animals, outing_records as records, outing_revisions as revisions, stay_care, stays},
};
use chrono::{Local, NaiveDate, Weekday};
use diesel::prelude::*;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dog {
    pub stay_id: String,
    pub animal_id: String,
    pub name: Option<String>,
    pub registry_number: Option<String>,
    pub admitted_on: String,
    pub ended_on: Option<String>,
    pub housing: Option<String>,
    pub in_foster_care: bool,
    pub weekly_count: i64,
    pub in_quarantine: bool,
    pub exception_reasons: Vec<String>,
}

#[derive(Debug, Queryable, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub stay_id: String,
    pub animal_id: String,
    pub name: Option<String>,
    pub registry_number: Option<String>,
    pub day: String,
    pub kind: String,
    pub revision: i32,
}

diesel::table! {
    current_outings (id) {
        id -> Text,
        stay_id -> Text,
        revision -> Integer,
        day -> Text,
        kind -> Text,
    }
}
diesel::joinable!(current_outings -> stays (stay_id));
diesel::allow_tables_to_appear_in_same_query!(current_outings, stays);
diesel::allow_tables_to_appear_in_same_query!(current_outings, animals);
use current_outings::dsl as current;

fn date(raw: &str) -> Result<NaiveDate> {
    raw.parse::<NaiveDate>()
        .ok()
        .filter(|d| raw.len() == 10 && d.to_string() == raw)
        .ok_or_else(|| "Podaj poprawną datę.".into())
}

fn actual_date(raw: &str) -> Result<NaiveDate> {
    let day = date(raw)?;
    if day > Local::now().date_naive() {
        return Err("Data wyjścia nie może przypadać w przyszłości.".into());
    }
    Ok(day)
}

fn validate_outing(day: &str, kind: &str) -> Result<()> {
    actual_date(day)?;
    if !matches!(kind, "walk" | "run") {
        return Err("Wybierz spacer lub wybieg.".into());
    }
    Ok(())
}

#[derive(Queryable)]
struct Resident {
    stay_id: String,
    animal_id: String,
    name: Option<String>,
    registry_number: Option<String>,
    admitted_on: String,
    ended_on: Option<String>,
    housing: Option<String>,
    in_foster_care: bool,
    quarantine_start: Option<String>,
    quarantine_end: Option<String>,
}

pub fn candidates(c: &mut SqliteConnection, day: &str) -> Result<Vec<Dog>> {
    let week = actual_date(day)?.week(Weekday::Mon);
    let counts = current::current_outings
        .inner_join(stays::table)
        .filter(current::day.between(week.first_day().to_string(), week.last_day().to_string()))
        .group_by(stays::animal_id)
        .select((stays::animal_id, diesel::dsl::count_star()))
        .load::<(String, i64)>(c)
        .map_err(|_| "Nie udało się policzyć wyjść psów w tym tygodniu.")?
        .into_iter()
        .collect::<HashMap<_, _>>();
    let mut reasons = crate::outing_exceptions::active_on(c, day)?;
    let rows = stays::table
        .inner_join(animals::table)
        .left_join(stay_care::table)
        .filter(animals::species.eq("dog"))
        .filter(stays::admitted_on.le(day))
        .filter(stays::ended_on.is_null().or(stays::ended_on.ge(day)))
        .order((
            animals::registry_number,
            animals::name,
            stays::admitted_on,
            stays::id,
        ))
        .select((
            stays::id,
            stays::animal_id,
            animals::name,
            animals::registry_number,
            stays::admitted_on,
            stays::ended_on,
            diesel::dsl::sql::<diesel::sql_types::Nullable<diesel::sql_types::Text>>(
                "COALESCE((SELECT place FROM current_housing_entries h WHERE h.stay_id=stays.id AND h.kind='move' AND h.day<="
            ).bind::<diesel::sql_types::Text,_>(day)
            .sql(" ORDER BY h.day DESC,h.sequence DESC LIMIT 1), CASE WHEN NOT EXISTS (SELECT 1 FROM housing_legacy_stays l WHERE l.stay_id=stays.id AND l.imported_on>")
            .bind::<diesel::sql_types::Text,_>(day).sql(") THEN stays.housing END)"),
            diesel::dsl::sql::<diesel::sql_types::Bool>(
                "EXISTS (SELECT 1 FROM current_foster_placements p WHERE p.stay_id=stays.id AND p.started_on<="
            ).bind::<diesel::sql_types::Text, _>(day)
                .sql(" AND (p.returned_on IS NULL OR p.returned_on>")
                .bind::<diesel::sql_types::Text, _>(day)
                .sql("))"),
            stay_care::started_on.nullable(),
            stay_care::ended_on.nullable(),
        ))
        .load::<Resident>(c)
        .map_err(|_| "Nie udało się odczytać psów obecnych tego dnia.")?;
    Ok(rows
        .into_iter()
        .map(|row| Dog {
            weekly_count: counts.get(&row.animal_id).copied().unwrap_or_default(),
            in_quarantine: row
                .quarantine_start
                .as_deref()
                .is_some_and(|start| start <= day)
                && row.quarantine_end.as_deref().is_none_or(|end| day <= end),
            exception_reasons: reasons.remove(&row.stay_id).unwrap_or_default(),
            stay_id: row.stay_id,
            animal_id: row.animal_id,
            name: row.name,
            registry_number: row.registry_number,
            admitted_on: row.admitted_on,
            ended_on: row.ended_on,
            housing: row.housing,
            in_foster_care: row.in_foster_care,
        })
        .collect())
}

enum Scope<'a> {
    Period(&'a str, &'a str),
    Stay(&'a str),
}

fn entries(c: &mut SqliteConnection, scope: Scope<'_>) -> Result<Vec<Entry>> {
    let query = current::current_outings
        .inner_join(stays::table.inner_join(animals::table))
        .select((
            current::id,
            current::stay_id,
            stays::animal_id,
            animals::name,
            animals::registry_number,
            current::day,
            current::kind,
            current::revision,
        ))
        .into_boxed();
    let query = match scope {
        Scope::Period(from, to) => query.filter(current::day.between(from, to)).order((
            current::day,
            animals::registry_number,
            current::stay_id,
            current::id,
        )),
        Scope::Stay(id) => query
            .filter(current::stay_id.eq(id))
            .order((current::day.desc(), current::id)),
    };
    query
        .load(c)
        .map_err(|_| "Nie udało się odczytać ewidencji wyjść.".into())
}

pub fn list(c: &mut SqliteConnection, from: &str, to: &str) -> Result<Vec<Entry>> {
    if date(from)? > date(to)? {
        return Err("Początek okresu musi przypadać najpóźniej w dniu końcowym.".into());
    }
    entries(c, Scope::Period(from, to))
}

pub fn for_stay(c: &mut SqliteConnection, stay_id: &str) -> Result<Vec<Entry>> {
    entries(c, Scope::Stay(stay_id))
}

struct SaveError(String);

impl From<diesel::result::Error> for SaveError {
    fn from(_: diesel::result::Error) -> Self {
        Self("Nie udało się zapisać wyjścia.".into())
    }
}

fn present_dog(
    c: &mut SqliteConnection,
    stay: &str,
    day: &str,
) -> std::result::Result<String, SaveError> {
    stays::table
        .inner_join(animals::table)
        .filter(stays::id.eq(stay))
        .filter(animals::species.eq("dog"))
        .filter(stays::admitted_on.le(day))
        .filter(stays::ended_on.is_null().or(stays::ended_on.ge(day)))
        .select(stays::animal_id)
        .first(c)
        .optional()?
        .ok_or_else(|| {
            SaveError("Wybrany pies musi być obecny w dniu wyjścia. Sprawdź datę i pobyt.".into())
        })
}

fn append(
    c: &mut SqliteConnection,
    id: &str,
    revision: i32,
    day: &str,
    kind: &str,
    voided: bool,
) -> QueryResult<()> {
    diesel::insert_into(revisions::table)
        .values((
            revisions::id.eq(id),
            revisions::revision.eq(revision),
            revisions::day.eq(day),
            revisions::kind.eq(kind),
            revisions::voided.eq(voided),
        ))
        .execute(c)?;
    Ok(())
}

pub fn save(
    c: &mut SqliteConnection,
    request_id: &str,
    day: &str,
    kind: &str,
    stay_ids: &[String],
) -> Result<()> {
    let request_id = Uuid::parse_str(request_id)
        .map_err(|_| "Brak identyfikatora grupowego zapisu.")?
        .to_string();
    validate_outing(day, kind)?;
    if stay_ids.is_empty() {
        return Err("Zaznacz co najmniej jednego psa.".into());
    }
    let mut group = stay_ids.iter().collect::<Vec<_>>();
    group.sort_unstable();
    c.immediate_transaction::<_, SaveError, _>(|c| {
        // Read revision one so retrying the group never undoes a later correction.
        let original = records::table
            .inner_join(revisions::table)
            .filter(records::request_id.eq(&request_id))
            .filter(revisions::revision.eq(1))
            .order(records::stay_id)
            .select((records::stay_id, revisions::day, revisions::kind))
            .load::<(String, String, String)>(c)?;
        if !original.is_empty() {
            let matches = original.len() == group.len()
                && original
                    .iter()
                    .zip(&group)
                    .all(|((stay, original_day, original_kind), id)| {
                        stay == *id && original_day == day && original_kind == kind
                    });
            return if matches {
                Ok(())
            } else {
                Err(SaveError(
                    "Zapis grupowy już wykonano z inną datą, rodzajem lub listą psów.".into(),
                ))
            };
        }
        let mut dogs = HashSet::new();
        for stay in group {
            if !dogs.insert(present_dog(c, stay, day)?) {
                return Err(SaveError(
                    "Zaznacz jeden pobyt dla każdego psa w grupie.".into(),
                ));
            }
            let id = Uuid::new_v4().to_string();
            diesel::insert_into(records::table)
                .values((
                    records::id.eq(&id),
                    records::request_id.eq(&request_id),
                    records::stay_id.eq(stay),
                ))
                .execute(c)?;
            append(c, &id, 1, day, kind, false)?;
        }
        Ok(())
    })
    .map_err(|e| e.0)
}

pub fn correct(
    c: &mut SqliteConnection,
    id: &str,
    expected_revision: i32,
    day: &str,
    kind: &str,
    voided: bool,
) -> Result<()> {
    validate_outing(day, kind)?;
    c.immediate_transaction::<_, SaveError, _>(|c| {
        let (stay, revision, old_day, old_kind, was_voided) = records::table
            .inner_join(revisions::table)
            .filter(records::id.eq(id))
            .order(revisions::revision.desc())
            .select((
                records::stay_id,
                revisions::revision,
                revisions::day,
                revisions::kind,
                revisions::voided,
            ))
            .first::<(String, i32, String, String, bool)>(c)
            .optional()?
            .ok_or_else(|| SaveError("Nie znaleziono wpisu wyjścia.".into()))?;
        if expected_revision > 0
            && (expected_revision == revision || expected_revision == revision - 1)
            && old_day == day
            && old_kind == kind
            && was_voided == voided
        {
            return Ok(());
        }
        if revision != expected_revision || was_voided {
            return Err(SaveError(
                "Wpis został już zmieniony. Odśwież ewidencję.".into(),
            ));
        }
        present_dog(c, &stay, day)?;
        append(c, id, revision + 1, day, kind, voided)?;
        Ok(())
    })
    .map_err(|e| e.0)
}
