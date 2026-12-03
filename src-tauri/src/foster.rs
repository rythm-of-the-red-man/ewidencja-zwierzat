use crate::{
    db::Result,
    retention::{self, Category},
    schema::{foster_placements, stays},
};
use chrono::{Local, NaiveDate};
use diesel::{
    dsl::{exists, sql},
    expression::SqlLiteral,
    prelude::*,
    sql_types::Bool,
};
use serde::{Deserialize, Serialize};

diesel::table! {
    current_foster_placements (id) {
        id -> Text,
        revision -> Integer,
        stay_id -> Text,
        started_on -> Text,
        returned_on -> Nullable<Text>,
        caregiver_name -> Nullable<Text>,
        caregiver_surname -> Nullable<Text>,
        caregiver_address -> Nullable<Text>,
        voided -> Bool,
    }
}
diesel::joinable!(current_foster_placements -> stays (stay_id));
diesel::allow_tables_to_appear_in_same_query!(current_foster_placements, stays);
use current_foster_placements::dsl as current;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, Queryable, Insertable, Selectable)]
#[diesel(table_name = foster_placements)]
#[serde(rename_all = "camelCase")]
pub struct Input {
    pub id: String,
    pub revision: i32,
    pub started_on: String,
    pub returned_on: Option<String>,
    pub caregiver_name: Option<String>,
    pub caregiver_surname: Option<String>,
    pub caregiver_address: Option<String>,
    #[serde(default)]
    pub voided: bool,
}

#[derive(Debug, Serialize, Queryable, Selectable)]
#[diesel(table_name = foster_placements)]
#[serde(rename_all = "camelCase")]
pub struct Placement {
    pub stay_id: String,
    #[serde(flatten)]
    #[diesel(embed)]
    pub input: Input,
}

pub(crate) fn in_foster_care() -> SqlLiteral<Bool> {
    sql("stays.ended_on IS NULL AND EXISTS (SELECT 1 FROM current_foster_placements p WHERE p.stay_id=stays.id AND p.returned_on IS NULL)")
}

pub(crate) fn for_card(c: &mut SqliteConnection, animal: &str) -> Result<Vec<Placement>> {
    current::current_foster_placements
        .inner_join(stays::table)
        .filter(stays::animal_id.eq(animal))
        .order((
            current::started_on.desc(),
            current::returned_on.is_null().desc(),
            current::returned_on.desc(),
            current::id,
        ))
        .select((
            current::stay_id,
            (
                current::id,
                current::revision,
                current::started_on,
                current::returned_on,
                current::caregiver_name,
                current::caregiver_surname,
                current::caregiver_address,
                current::voided,
            ),
        ))
        .load(c)
        .map_err(|_| "Nie udało się odczytać historii domów tymczasowych.".into())
}

pub(crate) fn before_admission(
    c: &mut SqliteConnection,
    stay: &str,
    day: &str,
) -> QueryResult<bool> {
    diesel::select(exists(
        current::current_foster_placements
            .filter(current::stay_id.eq(stay))
            .filter(current::started_on.lt(day)),
    ))
    .get_result(c)
}

pub(crate) fn after_exit(c: &mut SqliteConnection, stay: &str, day: &str) -> QueryResult<bool> {
    diesel::select(exists(
        current::current_foster_placements
            .filter(current::stay_id.eq(stay))
            .filter(current::started_on.gt(day).or(current::returned_on.gt(day))),
    ))
    .get_result(c)
}

struct WriteError(String);
impl From<diesel::result::Error> for WriteError {
    fn from(_: diesel::result::Error) -> Self {
        Self("Nie udało się zapisać pobytu w domu tymczasowym.".into())
    }
}

fn actual_date(raw: &str, today: NaiveDate) -> bool {
    raw.len() == 10
        && raw
            .parse::<NaiveDate>()
            .is_ok_and(|d| d.to_string() == raw && d <= today)
}

impl Input {
    fn normalize(&mut self) -> Result<()> {
        if uuid::Uuid::parse_str(&self.id).is_err() || self.revision < 0 {
            return Err("Sprawdź identyfikator i wersję wpisu domu tymczasowego.".into());
        }
        let today = Local::now().date_naive();
        if !actual_date(&self.started_on, today)
            || self
                .returned_on
                .as_deref()
                .is_some_and(|end| !actual_date(end, today) || end < self.started_on.as_str())
        {
            return Err("Podaj faktyczną datę przekazania. Powrót może przypadać najwcześniej w dniu przekazania.".into());
        }
        for field in [
            &mut self.caregiver_name,
            &mut self.caregiver_surname,
            &mut self.caregiver_address,
        ] {
            *field = field
                .as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_owned);
        }
        Ok(())
    }

    fn check_contact(
        &self,
        c: &mut SqliteConnection,
        stay: &str,
        previous: Option<&Placement>,
    ) -> Result<()> {
        // After erasure allow corrections of the dates already recorded, with the caregiver fields left empty.
        let was_redacted = previous.is_some_and(|row| row.input.caregiver_name.is_none());
        let fields = [
            &self.caregiver_name,
            &self.caregiver_surname,
            &self.caregiver_address,
        ];
        if was_redacted && fields.iter().all(|v| v.is_none()) {
            return Ok(());
        }
        retention::ensure_active(c, stay, Category::Foster)?;
        if fields.iter().any(|v| v.is_none()) {
            return Err(
                "Podaj imię i nazwisko osoby prowadzącej dom tymczasowy oraz adres tego domu."
                    .into(),
            );
        }
        Ok(())
    }

    fn overlaps(&self, c: &mut SqliteConnection, stay: &str) -> QueryResult<bool> {
        // A return and the next departure may occur on the same calendar day.
        let mut others = current::current_foster_placements
            .filter(current::stay_id.eq(stay))
            .filter(current::id.ne(&self.id))
            .filter(
                current::returned_on
                    .is_null()
                    .or(current::returned_on.gt(&self.started_on)),
            )
            .into_boxed();
        if let Some(end) = &self.returned_on {
            others = others.filter(current::started_on.lt(end));
        }
        diesel::select(exists(others)).get_result(c)
    }
}

pub fn save(c: &mut SqliteConnection, stay: &str, mut input: Input) -> Result<i32> {
    use foster_placements::dsl as p;
    input.normalize()?;
    c.immediate_transaction::<_, WriteError, _>(|c| {
        let (start, end) = stays::table.find(stay)
            .select((stays::admitted_on, stays::ended_on))
            .first::<(String, Option<String>)>(c)
            .optional()?
            .ok_or_else(|| WriteError("Nie znaleziono pobytu zwierzęcia.".into()))?;
        if input.started_on < start || end.as_ref().is_some_and(|end|
            &input.started_on > end || input.returned_on.as_ref().is_some_and(|on| on > end)
        ) {
            return Err(WriteError("Daty przekazania i powrotu muszą przypadać w tym pobycie zwierzęcia.".into()));
        }
        // Include withdrawn records for optimistic locking and replay of the withdrawal itself.
        let previous = p::foster_placements.filter(p::id.eq(&input.id))
            .order(p::revision.desc()).select(Placement::as_select()).first(c).optional()?;
        let revision = previous.as_ref().map_or(0, |row| row.input.revision);
        if previous.as_ref().is_some_and(|row| row.stay_id != stay) {
            return Err(WriteError("Ten wpis domu tymczasowego należy do innego pobytu.".into()));
        }
        input.check_contact(c, stay, previous.as_ref()).map_err(WriteError)?;
        if let Some(row) = previous {
            let mut last = row.input;
            last.revision = input.revision;
            if (input.revision == revision || input.revision == revision - 1) && last == input {
                return Ok(revision);
            }
            if last.voided {
                return Err(WriteError("Ten wpis domu tymczasowego został już wycofany.".into()));
            }
            if input.voided {
                last.voided = true;
                if last != input {
                    return Err(WriteError("Treść wpisu uległa zmianie. Odśwież kartę przed wycofaniem.".into()));
                }
            }
        } else if input.voided {
            return Err(WriteError("Można wycofać tylko zapisany wpis domu tymczasowego.".into()));
        }
        if revision != input.revision {
            return Err(WriteError("Wpis domu tymczasowego został już zmieniony. Odśwież kartę przed korektą.".into()));
        }
        if input.overlaps(c, stay)? {
            return Err(WriteError("W tym okresie zwierzę ma już zapisany pobyt w domu tymczasowym. Sprawdź daty przekazania i powrotu.".into()));
        }
        input.revision = revision.checked_add(1)
            .ok_or_else(|| WriteError("Wyczerpano liczbę korekt wpisu.".into()))?;
        diesel::insert_into(p::foster_placements)
            .values((p::stay_id.eq(stay), &input))
            .execute(c)?;
        Ok(input.revision)
    })
    .map_err(|e| e.0)
}

pub(crate) fn validate_import(c: &mut SqliteConnection) -> Result<()> {
    #[derive(QueryableByName)]
    struct Flag {
        #[diesel(sql_type=Bool)]
        invalid: bool,
    }

    const INVALID: &str = "Pakiet zawiera niespójną historię pobytów w domach tymczasowych.";
    const READ_ERROR: &str = "Nie można sprawdzić historii domów tymczasowych w pakiecie.";
    let ids = foster_placements::table
        .select(foster_placements::id)
        .distinct()
        .load_iter::<String, diesel::connection::DefaultLoadingMode>(c)
        .map_err(|_| READ_ERROR)?;
    for id in ids {
        if uuid::Uuid::parse_str(&id.map_err(|_| READ_ERROR)?).is_err() {
            return Err(INVALID.into());
        }
    }

    // Only the latest revision describes the actual dates. Earlier dates may have been corrected.
    let bad = diesel::sql_query("SELECT
        EXISTS (SELECT 1 FROM foster_placements GROUP BY id
            HAVING min(revision)!=1 OR max(revision)!=count(*) OR max(revision)>2147483647 OR min(stay_id)!=max(stay_id)) OR
        EXISTS (SELECT 1 FROM foster_placements p WHERE p.caregiver_name IS NULL AND NOT EXISTS
            (SELECT 1 FROM retention_decisions r WHERE r.stay_id=p.stay_id AND r.category='foster')) OR
        EXISTS (SELECT 1 FROM foster_placements v WHERE v.voided AND (v.revision=1 OR EXISTS
            (SELECT 1 FROM foster_placements newer WHERE newer.id=v.id AND newer.revision>v.revision))) OR
        EXISTS (SELECT 1 FROM current_foster_placements p JOIN stays s ON s.id=p.stay_id
            WHERE p.started_on<s.admitted_on OR p.started_on>s.ended_on OR p.returned_on>s.ended_on
                OR p.started_on>date('now','localtime') OR p.returned_on>date('now','localtime')) OR
        EXISTS (SELECT 1 FROM current_foster_placements a JOIN current_foster_placements b
            ON a.stay_id=b.stay_id AND a.id<b.id
            WHERE (b.returned_on IS NULL OR a.started_on<b.returned_on)
                AND (a.returned_on IS NULL OR b.started_on<a.returned_on))
        AS invalid").get_result::<Flag>(c).map_err(|_| READ_ERROR)?;
    if bad.invalid {
        return Err(INVALID.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use diesel::connection::SimpleConnection;

    #[test]
    fn import_rejects_malformed_history_and_invalid_current_dates_or_overlaps() {
        let temp = tempfile::tempdir().unwrap();
        let c = &mut crate::db::open(temp.path()).unwrap();
        c.batch_execute("INSERT INTO animals(id,species) VALUES('cat','cat');
          INSERT INTO stays(id,animal_id,request_id,admitted_on,ended_on) VALUES('stay','cat','req','2024-01-01','2024-01-15');
          INSERT INTO foster_placements(id,revision,stay_id,started_on,returned_on,caregiver_name,caregiver_surname,caregiver_address)
          VALUES('daa0d0e1-9ae5-4fde-99c0-3204c580c64f',1,'stay','2024-01-03','2024-01-07','Anna','Nowak','Hel 2');").unwrap();
        validate_import(c).unwrap();
        for change in [
            "UPDATE foster_placements SET id='unusable'",
            "UPDATE foster_placements SET caregiver_name=NULL,caregiver_surname=NULL,caregiver_address=NULL",
            "UPDATE foster_placements SET revision=2",
            "UPDATE foster_placements SET started_on='2023-12-31'",
            "UPDATE foster_placements SET returned_on='2024-01-20'",
            "UPDATE foster_placements SET voided=1",
            "INSERT INTO foster_placements(id,revision,stay_id,started_on,caregiver_name,caregiver_surname,caregiver_address)
             VALUES('90b69204-6058-4126-864d-0f96740b7dcf',1,'stay','2024-01-06','A','B','C')",
        ] {
            c.batch_execute("SAVEPOINT candidate").unwrap();
            c.batch_execute(change).unwrap();
            assert!(validate_import(c).is_err(), "{change}");
            c.batch_execute("ROLLBACK TO candidate; RELEASE candidate").unwrap();
        }
    }
}
