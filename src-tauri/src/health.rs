use crate::{
    db::Result,
    schema::{animals, health_entries, stays},
    worklist::Item,
};
use chrono::{Datelike, Local, NaiveDate};
use diesel::{
    prelude::*,
    sql_types::{BigInt, Integer, Text},
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

// Diesel CLI generates table definitions. This read-only view selects the latest revision.
diesel::table! {
    current_health_entries (id) {
        id -> Text,
        revision -> Integer,
        stay_id -> Text,
        kind -> Text,
        observed_on -> Text,
        grams -> Nullable<Integer>,
        note -> Nullable<Text>,
    }
}
diesel::joinable!(current_health_entries -> stays (stay_id));
diesel::allow_tables_to_appear_in_same_query!(current_health_entries, stays);

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthInput {
    pub id: String,
    pub revision: i32,
    pub kind: String,
    pub on: String,
    pub grams: Option<i32>,
    pub note: Option<String>,
}

#[derive(Queryable, Selectable, Serialize)]
#[diesel(table_name = current_health_entries)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub revision: i32,
    pub stay_id: String,
    pub kind: String,
    #[diesel(column_name = observed_on)]
    pub on: String,
    pub grams: Option<i32>,
    pub note: Option<String>,
}

pub fn for_card(c: &mut SqliteConnection, animal: &str) -> Result<Vec<Entry>> {
    use current_health_entries::dsl as health;
    health::current_health_entries
        .inner_join(stays::table)
        .filter(stays::animal_id.eq(animal))
        .order((health::observed_on.desc(), health::kind.desc(), health::id))
        .select(Entry::as_select())
        .load(c)
        .map_err(|_| "Nie udało się odczytać ważeń i ocen kondycji.".into())
}

struct SaveError(String);
impl From<diesel::result::Error> for SaveError {
    fn from(_: diesel::result::Error) -> Self {
        Self("Nie udało się zapisać wpisu w historii pobytu.".into())
    }
}

pub fn save(c: &mut SqliteConnection, stay: &str, mut input: HealthInput) -> Result<()> {
    if uuid::Uuid::parse_str(&input.id).is_err() || input.revision < 0 {
        return Err("Niepoprawny identyfikator lub wersja wpisu.".into());
    }
    let parsed = input
        .on
        .parse::<NaiveDate>()
        .ok()
        .filter(|d| d.to_string() == input.on && input.on.len() == 10);
    if parsed.is_none_or(|d| d > Local::now().date_naive()) {
        return Err("Podaj faktyczną datę czynności, najpóźniej dzisiejszą.".into());
    }
    input.note = input.note.map(|s| s.trim().to_owned());
    match input.kind.as_str() {
        "weight" if input.grams.is_some_and(|g| g > 0) && input.note.is_none() => (),
        "assessment"
            if input.grams.is_none() && input.note.as_deref().is_some_and(|s| !s.is_empty()) =>
        {
            ()
        }
        "weight" => return Err("Podaj dodatnią masę ciała.".into()),
        "assessment" => return Err("Opisz kondycję i stan zdrowia zwierzęcia.".into()),
        _ => return Err("Nieznany rodzaj wpisu.".into()),
    }
    c.immediate_transaction::<_, SaveError, _>(|c| {
        let (start, end) = stays::table
            .find(stay)
            .select((stays::admitted_on, stays::ended_on))
            .first::<(String, Option<String>)>(c)
            .optional()?
            .ok_or_else(|| SaveError("Nie znaleziono pobytu.".into()))?;
        if input.on < start || end.as_ref().is_some_and(|end| &input.on > end) {
            return Err(SaveError("Data wpisu musi przypadać w tym pobycie.".into()));
        }
        let current = current_health_entries::table
            .find(&input.id)
            .select(Entry::as_select())
            .first(c)
            .optional()?;
        let revision = current.as_ref().map_or(0, |row| row.revision);
        if let Some(row) = current {
            if row.stay_id != stay || row.kind != input.kind {
                return Err(SaveError("Wpis należy do innej czynności lub pobytu.".into()));
            }
            let unchanged = row.on == input.on && row.grams == input.grams && row.note == input.note;
            if unchanged && (input.revision == revision || input.revision == revision - 1) {
                return Ok(());
            }
        }
        if revision != input.revision {
            return Err(SaveError(
                "Ta wersja wpisu jest już nieaktualna. Otwórz ponownie kartę i sprawdź zapisane dane.".into(),
            ));
        }
        diesel::insert_into(health_entries::table)
            .values((
                health_entries::id.eq(&input.id),
                health_entries::revision.eq(revision + 1),
                health_entries::stay_id.eq(stay),
                health_entries::kind.eq(&input.kind),
                health_entries::observed_on.eq(&input.on),
                health_entries::grams.eq(input.grams),
                health_entries::note.eq(&input.note),
            ))
            .execute(c)?;
        Ok(())
    })
    .map_err(|e| e.0)
}

#[derive(QueryableByName)]
struct Count {
    #[diesel(sql_type = Text)]
    stay_id: String,
    #[diesel(sql_type = Text)]
    animal_id: String,
    #[diesel(sql_type = Integer)]
    year: i32,
    #[diesel(sql_type = Text)]
    kind: String,
    #[diesel(sql_type = BigInt)]
    total: i64,
}

pub(crate) fn items(c: &mut SqliteConnection, today: NaiveDate) -> Result<Vec<Item>> {
    let effective = NaiveDate::from_ymd_opt(2026, 3, 18).unwrap();
    if today < effective {
        return Ok(vec![]);
    }
    let day = today.to_string();
    let visits = stays::table
        .inner_join(animals::table)
        .filter(animals::species.eq_any(["dog", "cat"]))
        .filter(stays::admitted_on.le(&day))
        .order((
            stays::animal_id,
            stays::admitted_on,
            stays::ended_on.is_null(),
            stays::recorded_at,
            diesel::dsl::sql::<BigInt>("stays.rowid"),
        ))
        .select((
            stays::animal_id,
            stays::id,
            stays::admitted_on,
            stays::ended_on,
        ))
        .load::<(String, String, String, Option<String>)>(c)
        .map_err(|_| "Nie można odczytać pobytów do podsumowania ważeń i ocen.")?;
    let rows = diesel::sql_query(
        "SELECT s.animal_id, h.stay_id, CAST(substr(h.observed_on,1,4) AS INTEGER) AS year,
                h.kind, COUNT(*) AS total
           FROM current_health_entries h JOIN stays s ON s.id=h.stay_id
          WHERE h.observed_on <= ?
          GROUP BY h.stay_id, year, h.kind",
    )
    .bind::<Text, _>(&day)
    .load::<Count>(c)
    .map_err(|_| "Nie udało się obliczyć rocznej liczby ważeń i ocen.")?;
    let mut counts = HashMap::new();
    let mut documented_in_stay = HashSet::new();
    for row in &rows {
        *counts
            .entry((row.animal_id.as_str(), row.year, row.kind.as_str()))
            .or_insert(0) += row.total;
        documented_in_stay.insert((row.stay_id.as_str(), row.kind.as_str()));
    }
    let mut known = HashSet::new();
    let mut items = Vec::new();
    for (animal_id, stay_id, start, end) in &visits {
        let start_day = start
            .parse::<NaiveDate>()
            .map_err(|_| "Niepoprawna data początku pobytu.")?;
        let last = end
            .as_deref()
            .unwrap_or(&day)
            .parse::<NaiveDate>()
            .map_err(|_| "Niepoprawna data końca pobytu.")?
            .min(today);
        for (kind, action, review, archive, letter) in [
            (
                "weight",
                "Zapisz ważenie",
                "Sprawdź dokumentację ważeń",
                "Odszukaj wynik ważenia do dokumentacji zakończonego pobytu",
                "d",
            ),
            (
                "assessment",
                "Zapisz ocenę kondycji",
                "Sprawdź dokumentację kondycji",
                "Odszukaj ocenę kondycji do dokumentacji zakończonego pobytu",
                "k",
            ),
        ] {
            let key = (animal_id.as_str(), kind);
            if documented_in_stay.contains(&(stay_id.as_str(), kind)) {
                known.insert(key);
            }
            if last < effective {
                continue;
            }
            for year in start_day.year().max(effective.year())..=last.year() {
                let total = counts
                    .get(&(animal_id.as_str(), year, kind))
                    .copied()
                    .unwrap_or(0);
                let january = NaiveDate::from_ymd_opt(year, 1, 1).unwrap();
                let december = NaiveDate::from_ymd_opt(year, 12, 31).unwrap();
                let active = year == today.year() && end.is_none();
                let full_year = today > december
                    && effective <= january
                    && start_day <= january
                    && last >= december;
                let (label, period) = if (active || full_year) && total < 2 {
                    let verb = if active { action } else { review };
                    (format!("{verb} · {year} ({total}/2)"), Some(year))
                } else if end.is_some() && year == last.year() && !known.contains(&key) {
                    (archive.to_owned(), None)
                } else {
                    continue;
                };
                items.push(Item {
                    animal_id: animal_id.clone(),
                    stay_id: stay_id.clone(),
                    admitted_on: start.clone(),
                    target: "health".into(),
                    field: Some(kind.into()),
                    year: period,
                    kind: "gap".into(),
                    due_on: None,
                    label,
                    source: format!(
                        "Rozporządzenie MRiRW z 7 lutego 2026 r., § 11 pkt 1 lit. {letter}."
                    ),
                });
            }
        }
    }
    Ok(items)
}
