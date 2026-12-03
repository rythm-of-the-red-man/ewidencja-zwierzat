use crate::{
    db::Result,
    schema::{animals, outing_exceptions as history, stays},
};
use chrono::{Local, NaiveDate};
use diesel::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

diesel::table! {
    current_outing_exceptions (id) {
        id -> Text,
        revision -> Integer,
        stay_id -> Text,
        reason -> Text,
        started_on -> Text,
        ended_on -> Nullable<Text>,
        voided -> Bool,
    }
}
diesel::joinable!(current_outing_exceptions -> stays (stay_id));
diesel::allow_tables_to_appear_in_same_query!(current_outing_exceptions, stays);
use current_outing_exceptions::dsl as current;

#[derive(Clone, Debug, Deserialize, Serialize, Queryable, Selectable, PartialEq)]
#[diesel(table_name = current_outing_exceptions)]
pub struct Input {
    pub id: String,
    pub revision: i32,
    pub reason: String,
    #[diesel(column_name=started_on)]
    pub start: String,
    #[diesel(column_name=ended_on)]
    pub end: Option<String>,
    pub voided: bool,
}

pub fn list(c: &mut SqliteConnection, stay_id: &str) -> Result<Vec<Input>> {
    current::current_outing_exceptions
        .filter(current::stay_id.eq(stay_id))
        .order((current::started_on.desc(), current::id))
        .select(Input::as_select())
        .load(c)
        .map_err(|_| "Nie udało się odczytać wyjątków od częstotliwości wyjść.".into())
}

pub fn active_on(c: &mut SqliteConnection, day: &str) -> Result<HashMap<String, Vec<String>>> {
    let rows = current::current_outing_exceptions
        .inner_join(stays::table)
        .filter(stays::ended_on.is_null().or(stays::ended_on.ge(day)))
        .filter(current::started_on.le(day))
        .filter(current::ended_on.is_null().or(current::ended_on.ge(day)))
        .select((current::stay_id, current::reason))
        .distinct()
        .order((current::stay_id, current::reason))
        .load::<(String, String)>(c)
        .map_err(|_| "Nie udało się odczytać wyjątków od częstotliwości wyjść.")?;
    let mut result = HashMap::<String, Vec<String>>::new();
    for (stay, reason) in rows {
        result.entry(stay).or_default().push(reason);
    }
    Ok(result)
}

struct SaveError(String);
impl From<diesel::result::Error> for SaveError {
    fn from(_: diesel::result::Error) -> Self {
        Self("Zapis wyjątku nie powiódł się.".into())
    }
}
fn date(raw: &str) -> bool {
    raw.len() == 10 && raw.parse::<NaiveDate>().is_ok_and(|d| d.to_string() == raw)
}

pub fn save(c: &mut SqliteConnection, stay_id: &str, input: &Input) -> Result<()> {
    if uuid::Uuid::parse_str(&input.id).is_err()
        || input.revision < 0
        || !matches!(
            input.reason.as_str(),
            "fearful" | "aggressive" | "dam" | "puppy" | "vet"
        )
    {
        return Err("Sprawdź dane wyjątku i jego przyczynę.".into());
    }
    if !date(&input.start)
        || input.start > Local::now().date_naive().to_string()
        || input
            .end
            .as_deref()
            .is_some_and(|end| !date(end) || end < input.start.as_str())
    {
        return Err(
            "Podaj faktyczny początek wyjątku i koniec przypadający najwcześniej tego samego dnia."
                .into(),
        );
    }
    c.immediate_transaction::<_, SaveError, _>(|c| {
        let stay = stays::table
            .inner_join(animals::table)
            .filter(stays::id.eq(stay_id))
            .filter(animals::species.eq("dog"))
            .select((stays::admitted_on, stays::ended_on))
            .first::<(String, Option<String>)>(c)
            .optional()?
            .ok_or_else(|| SaveError("Wybierz pobyt psa.".into()))?;
        if input.start < stay.0 || stay.1.as_ref().is_some_and(|end| &input.start > end) {
            return Err(SaveError(
                "Początek wyjątku musi przypadać podczas pobytu psa.".into(),
            ));
        }
        let previous = history::table
            .filter(history::id.eq(&input.id))
            .order(history::revision.desc())
            .select((history::stay_id, history::revision, history::voided))
            .first::<(String, i32, bool)>(c)
            .optional()?;
        let expected = match previous {
            Some((ref stay, revision, false)) if stay == stay_id => Some(revision),
            None if !input.voided => Some(0),
            _ => None,
        };
        if expected != Some(input.revision) {
            return Err(SaveError(
                "Ten wyjątek zmienił się. Odśwież historię i sprawdź jego treść.".into(),
            ));
        }
        diesel::insert_into(history::table)
            .values((
                history::id.eq(&input.id),
                history::revision.eq(input.revision + 1),
                history::stay_id.eq(stay_id),
                history::reason.eq(&input.reason),
                history::started_on.eq(&input.start),
                history::ended_on.eq(&input.end),
                history::voided.eq(input.voided),
            ))
            .execute(c)?;
        Ok(())
    })
    .map_err(|e| e.0)
}
