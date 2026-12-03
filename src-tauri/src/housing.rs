use crate::{
    db::Result,
    desktop::Database,
    schema::{animals, housing_entries, housing_legacy_stays, stay_detail_history, stays},
};
use chrono::{Local, NaiveDate};
use diesel::{
    dsl::{exists, sql},
    expression::SqlLiteral,
    prelude::*,
    sql_types::{Bool, Nullable, Text},
};
use serde::{Deserialize, Serialize};
use tauri::State;

diesel::table! {
    current_housing_entries (id) {
        id -> Text,
        revision -> Integer,
        stay_id -> Text,
        kind -> Text,
        day -> Text,
        end -> Nullable<Text>,
        approved_until -> Nullable<Text>,
        place -> Nullable<Text>,
        reason -> Nullable<Text>,
        vet_approved -> Bool,
        voided -> Bool,
        sequence -> Integer,
    }
}
diesel::joinable!(current_housing_entries -> stays (stay_id));
diesel::allow_tables_to_appear_in_same_query!(current_housing_entries, stays);
use current_housing_entries::dsl as active;

pub(crate) fn current_place() -> SqlLiteral<Nullable<Text>> {
    sql("COALESCE((SELECT e.place FROM current_housing_entries e WHERE e.stay_id=stays.id AND e.kind='move' ORDER BY e.day DESC, e.sequence DESC LIMIT 1), stays.housing)")
}

pub(crate) fn legacy_baseline() -> SqlLiteral<Bool> {
    sql("EXISTS (SELECT 1 FROM housing_legacy_stays l WHERE l.stay_id=stays.id)")
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, Selectable, Queryable)]
#[diesel(table_name = housing_entries)]
#[serde(rename_all = "camelCase")]
pub struct HousingEntry {
    pub id: String,
    pub revision: i32,
    pub kind: String,
    pub day: String,
    pub end: Option<String>,
    pub approved_until: Option<String>,
    pub place: Option<String>,
    pub reason: Option<String>,
    pub vet_approved: bool,
    pub voided: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaselineChange {
    pub previous: Option<String>,
    pub replacement: Option<String>,
    pub recorded_at: String,
}
#[derive(Serialize, Selectable, Queryable)]
#[diesel(table_name = housing_entries)]
#[serde(rename_all = "camelCase")]
pub struct Revision {
    #[diesel(embed)]
    #[serde(flatten)]
    pub entry: HousingEntry,
    pub recorded_at: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HousingTimeline {
    pub baseline: Option<String>,
    pub legacy_baseline: bool,
    pub current: Option<String>,
    pub entries: Vec<HousingEntry>,
    pub legacy: Vec<BaselineChange>,
    pub corrections: Vec<BaselineChange>,
    pub revisions: Vec<Revision>,
}

pub fn read(c: &mut SqliteConnection, stay_id: &str) -> Result<HousingTimeline> {
    use housing_entries::dsl as e;
    use stay_detail_history::dsl as h;
    const ERROR: &str = "Nie udało się odczytać historii zakwaterowania.";
    let (baseline, current) = stays::table
        .find(stay_id)
        .select((stays::housing, current_place()))
        .first::<(Option<String>, Option<String>)>(c)
        .map_err(|_| ERROR)?;
    let cutoff = housing_legacy_stays::table
        .find(stay_id)
        .select(housing_legacy_stays::history_through)
        .first::<i32>(c)
        .optional()
        .map_err(|_| ERROR)?;
    let changes = h::stay_detail_history
        .filter(h::stay_id.eq(stay_id))
        .order(h::id)
        .select((h::id, h::replaced_at, h::housing))
        .load::<(i32, String, Option<String>)>(c)
        .map_err(|_| ERROR)?;
    let mut legacy = vec![];
    let mut corrections = vec![];
    for (index, (id, recorded_at, previous)) in changes.iter().enumerate() {
        // Each old trigger captured the whole stay, including edits to unrelated fields.
        let replacement = changes
            .get(index + 1)
            .map(|row| &row.2)
            .unwrap_or(&baseline);
        if replacement != previous {
            let dest = if cutoff.is_some_and(|last| *id <= last) {
                &mut legacy
            } else {
                &mut corrections
            };
            dest.push(BaselineChange {
                previous: previous.clone(),
                replacement: replacement.clone(),
                recorded_at: recorded_at.clone(),
            });
        }
    }
    let entries = active::current_housing_entries
        .filter(active::stay_id.eq(stay_id))
        .order((active::day, active::sequence))
        .select((
            active::id,
            active::revision,
            active::kind,
            active::day,
            active::end,
            active::approved_until,
            active::place,
            active::reason,
            active::vet_approved,
            active::voided,
        ))
        .load::<HousingEntry>(c)
        .map_err(|_| ERROR)?;
    let superseded = sql::<Bool>("EXISTS (SELECT 1 FROM housing_entries newer WHERE newer.id=housing_entries.id AND newer.revision>housing_entries.revision)");
    let revisions = e::housing_entries
        .filter(e::stay_id.eq(stay_id))
        .filter(e::voided.eq(true).or(superseded))
        .order((e::recorded_at, e::sequence, e::revision))
        .select(Revision::as_select())
        .load(c)
        .map_err(|_| ERROR)?;
    Ok(HousingTimeline {
        baseline,
        legacy_baseline: cutoff.is_some(),
        current,
        legacy,
        corrections,
        entries,
        revisions,
    })
}

pub(crate) fn missing_periods(
    c: &mut SqliteConnection,
    today: NaiveDate,
) -> Result<Vec<crate::worklist::Item>> {
    let day = today.to_string();
    let rows = active::current_housing_entries
        .inner_join(stays::table)
        .filter(active::kind.eq("exception"))
        .filter(
            active::approved_until
                .is_null()
                .or(active::end.is_null().and(
                    stays::ended_on
                        .is_not_null()
                        .or(active::approved_until.lt(&day)),
                )),
        )
        .select((
            stays::animal_id,
            stays::id,
            stays::admitted_on,
            active::id,
            active::day,
            active::approved_until.is_null(),
            stays::ended_on.is_not_null().and(active::end.is_null()),
        ))
        .load::<(String, String, String, String, String, bool, bool)>(c)
        .map_err(|_| "Nie udało się odczytać braków w okresach odstępstw.")?;
    let mut items = Vec::with_capacity(rows.len());
    for (animal_id, stay_id, admitted_on, id, day, missing_approval, missing_end) in rows {
        let action = if missing_approval && missing_end {
            "Ustal okres zgody lekarza i faktyczny koniec odstępstwa"
        } else if missing_approval {
            "Ustal okres zgody lekarza na odstępstwo"
        } else if missing_end {
            "Ustal faktyczny koniec odstępstwa"
        } else {
            "Sprawdź zakończenie lub przedłużenie zgody na odstępstwo"
        };
        items.push(crate::worklist::Item {
            animal_id,
            stay_id,
            admitted_on,
            target: "housingException".into(),
            field: Some(id),
            label: format!("{action} z {day}"),
            source: "Rozporządzenie MRiRW z 7 lutego 2026 r., § 4 ust. 7 i § 11 pkt 9 (Dz.U. 2026 poz. 154)".into(),
            kind: "gap".into(),
            year: None,
            due_on: None,
        });
    }
    Ok(items)
}

pub(crate) fn before_admission(
    c: &mut SqliteConnection,
    stay_id: &str,
    day: &str,
) -> QueryResult<bool> {
    diesel::select(exists(
        active::current_housing_entries
            .filter(active::stay_id.eq(stay_id))
            .filter(active::day.lt(day)),
    ))
    .get_result(c)
}
pub(crate) fn check_exit(c: &mut SqliteConnection, stay_id: &str, day: &str) -> Result<()> {
    let entries = active::current_housing_entries.filter(active::stay_id.eq(stay_id));
    if diesel::select(exists(
        entries.filter(active::day.gt(day).or(active::end.gt(day))),
    ))
    .get_result::<bool>(c)
    .map_err(|_| "Nie można sprawdzić dat zakwaterowania.")?
    {
        return Err("Po dacie zakończenia pobytu odnotowano przeniesienie lub odstępstwo dotyczące zakwaterowania. Sprawdź daty w karcie.".into());
    }
    Ok(())
}

struct WriteError(String);
impl From<diesel::result::Error> for WriteError {
    fn from(_: diesel::result::Error) -> Self {
        Self("Nie udało się zapisać zakwaterowania.".into())
    }
}
fn actual_day(raw: &str) -> bool {
    raw.len() == 10
        && raw
            .parse::<NaiveDate>()
            .is_ok_and(|d| d.to_string() == raw && d <= Local::now().date_naive())
}
pub fn save(c: &mut SqliteConnection, stay_id: &str, mut input: HousingEntry) -> Result<()> {
    if uuid::Uuid::parse_str(&input.id).is_err() || input.revision < 0 {
        return Err("Niepoprawny identyfikator lub wersja wpisu.".into());
    }
    for field in [&mut input.place, &mut input.reason] {
        *field = field
            .take()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
    }
    let is_exception = match input.kind.as_str() {
        "move" if input.place.is_some() && input.reason.is_none() && input.end.is_none() && input.approved_until.is_none() && !input.vet_approved => false,
        "exception" if input.vet_approved && input.reason.is_some() => true,
        _ => return Err("Podaj nowe miejsce przeniesienia albo przyczynę odstępstwa i potwierdź zgodę lekarza weterynarii.".into()),
    };
    if !actual_day(&input.day)
        || input
            .end
            .as_ref()
            .is_some_and(|end| !actual_day(end) || end < &input.day)
    {
        return Err(
            "Wpisz faktyczne daty w kolejności od początku do końca, najpóźniej dzisiejsze.".into(),
        );
    }
    if input.approved_until.as_deref().is_some_and(|until| {
        until.len() != 10
            || until
                .parse::<NaiveDate>()
                .map_or(true, |date| date.to_string() != until)
            || until < input.day.as_str()
    }) {
        return Err(
            "Koniec okresu objętego zgodą lekarza nie może poprzedzać początku odstępstwa.".into(),
        );
    }
    c.immediate_transaction::<_, WriteError, _>(|c| {
        use housing_entries::dsl as e;
        let (species, admitted, ended) = stays::table
            .inner_join(animals::table)
            .filter(stays::id.eq(stay_id))
            .select((animals::species, stays::admitted_on, stays::ended_on))
            .first::<(String, String, Option<String>)>(c)
            .optional()?
            .ok_or_else(|| WriteError("Nie znaleziono pobytu.".into()))?;
        if is_exception && !matches!(species.as_str(), "dog" | "cat") {
            return Err(WriteError(
                "Odstępstwo od warunków zakwaterowania dotyczy pobytów psów i kotów.".into(),
            ));
        }
        if input.day < admitted
            || ended.as_ref().is_some_and(|last| {
                &input.day > last || input.end.as_ref().is_some_and(|end| end > last)
            })
        {
            return Err(WriteError(
                "Wszystkie daty zakwaterowania muszą mieścić się w tym pobycie.".into(),
            ));
        }
        let previous = e::housing_entries
            .filter(e::id.eq(&input.id))
            .order(e::revision.desc())
            .select((e::stay_id, e::sequence, HousingEntry::as_select()))
            .first::<(String, i32, HousingEntry)>(c)
            .optional()?;
        let requested_revision = input.revision;
        input.revision = requested_revision
            .checked_add(1)
            .ok_or_else(|| WriteError("Niepoprawna wersja wpisu.".into()))?;
        let sequence = match previous {
            Some((ref owner, _, ref row)) if owner == stay_id && *row == input => return Ok(()),
            Some((ref owner, sequence, ref row))
                if owner == stay_id
                    && row.kind == input.kind
                    && !row.voided
                    && row.revision == requested_revision =>
            {
                sequence
            }
            None if requested_revision == 0 && !input.voided => {
                let last = e::housing_entries
                    .filter(e::stay_id.eq(stay_id))
                    .select(diesel::dsl::max(e::sequence))
                    .first::<Option<i32>>(c)?;
                last.unwrap_or(0)
                    .checked_add(1)
                    .ok_or_else(|| WriteError("Osiągnięto limit wpisów dla tego pobytu.".into()))?
            }
            _ => {
                return Err(WriteError(
                    "Wpis został zmieniony. Odczytaj ponownie historię zakwaterowania.".into(),
                ))
            }
        };
        diesel::insert_into(e::housing_entries)
            .values((
                e::id.eq(&input.id),
                e::revision.eq(input.revision),
                e::stay_id.eq(stay_id),
                e::kind.eq(&input.kind),
                e::sequence.eq(sequence),
                e::approved_until.eq(&input.approved_until),
                e::day.eq(&input.day),
                e::end.eq(&input.end),
                e::place.eq(&input.place),
                e::reason.eq(&input.reason),
                e::vet_approved.eq(input.vet_approved),
                e::voided.eq(input.voided),
            ))
            .execute(c)?;
        Ok(())
    })
    .map_err(|err| err.0)
}

#[tauri::command]
pub(crate) fn get_stay_housing(
    database: State<Database>,
    stay_id: String,
) -> Result<HousingTimeline> {
    database.with(|c| read(c, &stay_id))
}
#[tauri::command]
pub(crate) fn save_housing_entry(
    database: State<Database>,
    stay_id: String,
    input: HousingEntry,
) -> Result<()> {
    database.with(|c| save(c, &stay_id, input))
}
