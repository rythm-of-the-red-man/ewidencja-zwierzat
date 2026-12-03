use crate::{
    db::Result,
    schema::{clinical_records, clinical_revisions, stays},
    worklist::Item,
};
use chrono::{Days, Local, NaiveDate};
use diesel::{prelude::*, sql_types::Text};
use serde::{Deserialize, Serialize};

diesel::table! {
    current_clinical_entries (id) {
        id -> Text,
        revision -> Integer,
        stay_id -> Text,
        kind -> Text,
        occurred_on -> Text,
        note -> Text,
        external -> Bool,
        due_on -> Nullable<Text>,
        follow_up_of -> Nullable<Text>,
        voided -> Bool,
    }
}
diesel::joinable!(current_clinical_entries -> stays (stay_id));
diesel::allow_tables_to_appear_in_same_query!(current_clinical_entries, stays);
use current_clinical_entries::dsl as current;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, Queryable, Selectable)]
#[diesel(table_name = current_clinical_entries)]
#[serde(rename_all = "camelCase")]
pub struct Input {
    pub id: String,
    pub revision: i32,
    pub kind: String,
    #[diesel(column_name = occurred_on)]
    pub on: String,
    pub note: String,
    pub external: bool,
    pub due_on: Option<String>,
    pub follow_up_of: Option<String>,
}

#[derive(Queryable, Selectable, Serialize)]
#[diesel(table_name = current_clinical_entries)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub voided: bool,
    pub stay_id: String,
    #[serde(flatten)]
    #[diesel(embed)]
    pub input: Input,
}

pub(crate) fn kind_label(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "exam" => "badanie",
        "treatment" => "leczenie",
        "deworming" => "odrobaczanie",
        "externalParasites" => "zwalczanie pasożytów zewnętrznych",
        "prevention" => "profilaktyka",
        "sterilization" => "kastracja lub sterylizacja",
        "contraindication" => "przeciwwskazanie",
        "checkup" => "kontrola",
        _ => return None,
    })
}

fn date(raw: &str) -> Result<NaiveDate> {
    raw.parse::<NaiveDate>()
        .ok()
        .filter(|d| raw.len() == 10 && d.to_string() == raw)
        .ok_or_else(|| "Podaj poprawną datę.".into())
}

impl Input {
    fn validate(&mut self) -> Result<()> {
        if uuid::Uuid::parse_str(&self.id).is_err() || self.revision < 0 {
            return Err("Niepoprawny identyfikator lub wersja wpisu.".into());
        }
        if kind_label(&self.kind).is_none() {
            return Err("Wybierz rodzaj czynności weterynaryjnej.".into());
        }
        self.note = self.note.trim().to_owned();
        if self.note.is_empty() && self.kind != "sterilization" {
            return Err("Wpisz opis czynności lub treść przeciwwskazania.".into());
        }
        let on = date(&self.on)?;
        if on > Local::now().date_naive() {
            return Err("Podaj faktyczną datę czynności, najpóźniej dzisiejszą.".into());
        }
        if let Some(due) = &self.due_on {
            if date(due)? <= on {
                return Err("Termin kontroli musi przypadać po dacie czynności.".into());
            }
        }
        if self.follow_up_of.is_some() && (self.kind != "checkup" || self.external) {
            return Err("Zalecenie można zamknąć wpisem kontroli wykonanej podczas pobytu.".into());
        }
        Ok(())
    }
}

pub(crate) fn for_card(c: &mut SqliteConnection, animal: &str) -> Result<Vec<Entry>> {
    current::current_clinical_entries
        .inner_join(stays::table)
        .filter(stays::animal_id.eq(animal))
        .order((current::occurred_on.desc(), current::id))
        .select(Entry::as_select())
        .load(c)
        .map_err(|_| "Nie udało się odczytać historii weterynaryjnej.".into())
}

struct SaveError(String);
impl From<diesel::result::Error> for SaveError {
    fn from(_: diesel::result::Error) -> Self {
        Self("Nie udało się zapisać czynności weterynaryjnej.".into())
    }
}

fn active_child_date(c: &mut SqliteConnection, id: &str) -> QueryResult<Option<String>> {
    current::current_clinical_entries
        .filter(current::follow_up_of.eq(id))
        .filter(current::voided.eq(false))
        .select(current::occurred_on)
        .first::<String>(c)
        .optional()
}

fn check_links(
    c: &mut SqliteConnection,
    stay: &str,
    input: &Input,
) -> std::result::Result<(), SaveError> {
    if let Some(parent_id) = &input.follow_up_of {
        let parent = current::current_clinical_entries
            .find(parent_id)
            .filter(current::stay_id.eq(stay))
            .filter(current::due_on.is_not_null())
            .filter(current::voided.eq(false))
            .select(current::occurred_on)
            .first::<String>(c)
            .optional()?
            .ok_or_else(|| SaveError("Nie znaleziono zalecenia kontroli w tym pobycie.".into()))?;
        if parent > input.on || parent_id == &input.id {
            return Err(SaveError(
                "Data kontroli nie może poprzedzać czynności, której dotyczy.".into(),
            ));
        }
        // The immediate transaction serializes this check with corrections and other completions.
        let other = current::current_clinical_entries
            .filter(current::follow_up_of.eq(parent_id))
            .filter(current::voided.eq(false))
            .filter(current::id.ne(&input.id));
        if diesel::select(diesel::dsl::exists(other)).get_result::<bool>(c)? {
            return Err(SaveError(
                "Zalecenie ma już zapisaną kontrolę. Otwórz ponownie kartę.".into(),
            ));
        }
    }
    let child_date = active_child_date(c, &input.id)?;
    if child_date.is_some_and(|day| input.due_on.is_none() || day < input.on) {
        return Err(SaveError("Zapisana kontrola wymaga zachowania zalecenia i daty czynności najpóźniej w dniu kontroli.".into()));
    }
    Ok(())
}

fn append_revision(
    c: &mut SqliteConnection,
    input: &Input,
    revision: i32,
    voided: bool,
) -> QueryResult<usize> {
    diesel::insert_into(clinical_revisions::table)
        .values((
            clinical_revisions::id.eq(&input.id),
            clinical_revisions::revision.eq(revision),
            clinical_revisions::kind.eq(&input.kind),
            clinical_revisions::occurred_on.eq(&input.on),
            clinical_revisions::note.eq(&input.note),
            clinical_revisions::external.eq(input.external),
            clinical_revisions::due_on.eq(&input.due_on),
            clinical_revisions::voided.eq(voided),
        ))
        .execute(c)
}

pub fn void_followup(
    c: &mut SqliteConnection,
    stay: &str,
    id: &str,
    expected_revision: i32,
) -> Result<()> {
    c.immediate_transaction::<_, SaveError, _>(|c| {
        let row = current::current_clinical_entries
            .find(id)
            .filter(current::stay_id.eq(stay))
            .filter(current::kind.eq("checkup"))
            .filter(current::follow_up_of.is_not_null())
            .select(Entry::as_select())
            .first(c)
            .optional()?
            .ok_or_else(|| {
                SaveError("Nie znaleziono kontroli powiązanej z zaleceniem w tym pobycie.".into())
            })?;
        let revision = row.input.revision;
        if row.voided && (expected_revision == revision || expected_revision == revision - 1) {
            return Ok(());
        }
        if expected_revision != revision {
            return Err(SaveError(
                "Wpis został już zmieniony. Otwórz ponownie kartę.".into(),
            ));
        }
        if active_child_date(c, id)?.is_some() {
            return Err(SaveError(
                "Ta kontrola ma już własną wykonaną kontrolę. Najpierw sprawdź zależny wpis."
                    .into(),
            ));
        }
        append_revision(c, &row.input, revision + 1, true)?;
        Ok(())
    })
    .map_err(|e| e.0)
}

pub fn save(c: &mut SqliteConnection, stay: &str, mut input: Input) -> Result<()> {
    input.validate()?;
    c.immediate_transaction::<_, SaveError, _>(|c| {
        let (animal, admitted, ended) = stays::table
            .find(stay)
            .select((stays::animal_id, stays::admitted_on, stays::ended_on))
            .first::<(String, String, Option<String>)>(c)
            .optional()?
            .ok_or_else(|| SaveError("Nie znaleziono pobytu.".into()))?;
        if input.external && input.on > admitted {
            return Err(SaveError(
                "Wpis z dokumentacji sprzed przyjęcia musi mieć datę najpóźniej w dniu przyjęcia."
                    .into(),
            ));
        }
        if !input.external && (input.on < admitted || ended.is_some_and(|end| input.on > end)) {
            return Err(SaveError(
                "Data czynności musi przypadać w wybranym pobycie.".into(),
            ));
        }
        let birth = crate::description::read(c, &animal)
            .map_err(SaveError)?
            .and_then(|row| row.description.born_on);
        if birth.is_some_and(|birth| input.on < birth) {
            return Err(SaveError(
                "Data czynności poprzedza urodzenie zwierzęcia.".into(),
            ));
        }
        let previous = current::current_clinical_entries
            .find(&input.id)
            .select(Entry::as_select())
            .first(c)
            .optional()?;
        let revision = previous.as_ref().map_or(0, |row| row.input.revision);
        if let Some(mut old) = previous {
            if old.voided {
                return Err(SaveError("Wpis tej kontroli został wycofany.".into()));
            }
            if old.stay_id != stay || old.input.follow_up_of != input.follow_up_of {
                return Err(SaveError(
                    "Wpis jest już powiązany z innym pobytem lub zaleceniem.".into(),
                ));
            }
            if input.revision == revision || input.revision == revision - 1 {
                old.input.revision = input.revision;
                if old.input == input {
                    return Ok(());
                }
            }
        }
        if input.revision != revision {
            return Err(SaveError(
                "Wpis został już zmieniony. Otwórz ponownie kartę.".into(),
            ));
        }
        check_links(c, stay, &input)?;
        if revision == 0 {
            diesel::insert_into(clinical_records::table)
                .values((
                    clinical_records::id.eq(&input.id),
                    clinical_records::stay_id.eq(stay),
                    clinical_records::follow_up_of.eq(&input.follow_up_of),
                ))
                .execute(c)?;
        }
        append_revision(c, &input, revision + 1, false)?;
        Ok(())
    })
    .map_err(|e| e.0)
}

#[derive(QueryableByName)]
struct Pending {
    #[diesel(sql_type = Text)]
    animal_id: String,
    #[diesel(sql_type = Text)]
    stay_id: String,
    #[diesel(sql_type = Text)]
    admitted_on: String,
    #[diesel(sql_type = Text)]
    id: String,
    #[diesel(sql_type = Text)]
    kind: String,
    #[diesel(sql_type = Text)]
    occurred_on: String,
    #[diesel(sql_type = Text)]
    due_on: String,
}

pub(crate) fn items(c: &mut SqliteConnection, today: NaiveDate) -> Result<Vec<Item>> {
    let day = today.to_string();
    let horizon = today
        .checked_add_days(Days::new(7))
        .ok_or("Nie można wyliczyć zakresu dat kontroli.")?;
    let rows = diesel::sql_query(
        "SELECT s.animal_id, e.stay_id, s.admitted_on, e.id, e.kind, e.occurred_on, e.due_on
         FROM stays s JOIN current_clinical_entries e ON e.stay_id = s.id
         WHERE e.voided = 0 AND s.ended_on IS NULL AND s.admitted_on <= ? AND e.occurred_on <= ? AND e.due_on <= ?
           AND NOT EXISTS (SELECT 1 FROM current_clinical_entries child
                           WHERE child.follow_up_of = e.id AND child.voided = 0 AND child.occurred_on <= ?)
         ORDER BY e.due_on, e.id",
    )
    .bind::<Text, _>(&day)
    .bind::<Text, _>(&day)
    .bind::<Text, _>(horizon.to_string())
    .bind::<Text, _>(&day)
    .load::<Pending>(c)
    .map_err(|_| "Nie udało się odczytać zaleconych kontroli.")?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let label = kind_label(&r.kind).unwrap_or("czynność weterynaryjna");
            Item {
                animal_id: r.animal_id,
                stay_id: r.stay_id,
                admitted_on: r.admitted_on,
                target: "clinical".into(),
                field: Some(r.id),
                year: None,
                label: format!("Zalecona kontrola · {label} z {}", r.occurred_on),
                source: "Termin wskazany przez lekarza weterynarii.".into(),
                kind: if r.due_on < day {
                    "overdue"
                } else {
                    "upcoming"
                }
                .into(),
                due_on: Some(r.due_on),
            }
        })
        .collect())
}
