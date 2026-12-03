use crate::{
    db::Result,
    desktop::Database,
    schema::{chip_submissions, reproduction_assessments},
    worklist::Item,
};
use chrono::{Local, Months, NaiveDate};
use diesel::{
    prelude::*,
    sql_types::{Bool, Integer, Nullable, Text},
};
use serde::{Deserialize, Serialize};
use tauri::State;

#[derive(Clone, Debug, Deserialize, PartialEq, QueryableByName, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Submission {
    #[diesel(sql_type = Integer, column_name = submission_revision)]
    pub revision: i32,
    #[diesel(sql_type = Text)]
    pub submitted_on: String,
    #[diesel(sql_type = Text)]
    pub database_name: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, QueryableByName, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Assessment {
    #[diesel(sql_type = Integer, column_name = assessment_revision)]
    pub revision: i32,
    #[diesel(sql_type = Text)]
    pub assessed_on: String,
    #[diesel(sql_type = Text)]
    pub maturity: String,
    #[diesel(sql_type = Text)]
    pub status: String,
    #[diesel(sql_type = Nullable<Text>)]
    pub reviewed_contraindication: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StayDuties {
    pub stay_id: String,
    pub marked_on: Option<String>,
    pub marked_number: Option<String>,
    pub chip_submission: Option<Submission>,
    pub submission_revision: i32,
    pub assessment: Option<Assessment>,
    pub reproduction_state: ReproductionState,
    pub window_start: Option<String>,
    pub due_on: Option<String>,
    pub evidence_on: Option<String>,
    pub contraindication_key: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReproductionState {
    AssessmentNeeded,
    Immature,
    SexNeeded,
    QuarantineNeeded,
    QuarantineConflict,
    Window,
    BeforeRelease,
    Completed,
    Contraindicated,
    ContraindicationReview,
}

#[derive(QueryableByName)]
struct Facts {
    #[diesel(sql_type = Text)]
    stay_id: String,
    #[diesel(sql_type = Text)]
    animal_id: String,
    #[diesel(sql_type = Text)]
    species: String,
    #[diesel(sql_type = Nullable<Text>)]
    sex: Option<String>,
    #[diesel(sql_type = Text)]
    admitted_on: String,
    #[diesel(sql_type = Nullable<Text>)]
    ended_on: Option<String>,
    #[diesel(sql_type = Nullable<Text>)]
    exit_reason: Option<String>,
    #[diesel(sql_type = Nullable<Text>)]
    quarantine_end: Option<String>,
    #[diesel(sql_type = Nullable<Text>)]
    marked_on: Option<String>,
    #[diesel(sql_type = Nullable<Text>)]
    marked_number: Option<String>,
    #[diesel(embed)]
    submission: Option<Submission>,
    #[diesel(sql_type = Bool)]
    submission_withdrawn: bool,
    #[diesel(embed)]
    assessment: Option<Assessment>,
    #[diesel(sql_type = Nullable<Text>)]
    sterilized_on: Option<String>,
    #[diesel(sql_type = Nullable<Text>)]
    contraindicated_on: Option<String>,
    #[diesel(sql_type = Bool)]
    review_contraindication: bool,
    #[diesel(sql_type = Nullable<Text>)]
    contraindication_key: Option<String>,
    #[diesel(sql_type = Bool)]
    clearance_applies: bool,
}

// Clinical corrections take effect immediately. A permanent procedure follows the animal
// through later stays, even with a same-day return. A contraindication is assessed per stay.
const FACTS: &str = "
    SELECT s.id AS stay_id, s.animal_id, a.species, d.sex, s.admitted_on, s.ended_on,
           x.reason AS exit_reason, k.ended_on AS quarantine_end, k.marked_on, k.marked_number,
           COALESCE(p.withdrawn,0) AS submission_withdrawn, p.revision AS submission_revision, p.database_name, p.submitted_on,
           r.revision AS assessment_revision, r.maturity, r.status, r.assessed_on, r.reviewed_contraindication,
           (SELECT MIN(e.occurred_on) FROM stays prior JOIN current_clinical_entries e ON e.stay_id=prior.id
            WHERE prior.animal_id=s.animal_id AND e.kind='sterilization' AND e.voided=0
              AND (prior.admitted_on,prior.ended_on IS NULL,prior.recorded_at,prior.rowid)
               <= (s.admitted_on,s.ended_on IS NULL,s.recorded_at,s.rowid)
              AND e.occurred_on <= MIN(?1,COALESCE(s.ended_on,?1))) AS sterilized_on,
           contra.occurred_on AS contraindicated_on,
           contra.id || '/' || contra.revision AS contraindication_key,
           EXISTS(SELECT 1 FROM reproduction_assessments clearance JOIN stays prior ON prior.id=clearance.stay_id
             WHERE prior.animal_id=s.animal_id AND clearance.reviewed_contraindication=(contra.id || '/' || contra.revision)
               AND clearance.assessed_on BETWEEN contra.occurred_on AND MIN(?1,COALESCE(s.ended_on,?1))
               AND (prior.admitted_on,prior.ended_on IS NULL,prior.recorded_at,prior.rowid)
                <= (s.admitted_on,s.ended_on IS NULL,s.recorded_at,s.rowid)
               AND clearance.revision=(SELECT MAX(revision) FROM reproduction_assessments WHERE stay_id=prior.id)
           ) AS clearance_applies,
           COALESCE(contra.stay_id <> s.id OR contra.due_on <= MIN(?1,COALESCE(s.ended_on,?1)),0) AS review_contraindication
    FROM stays s JOIN animals a ON a.id=s.animal_id JOIN stay_care k ON k.stay_id=s.id
    LEFT JOIN current_clinical_entries contra ON contra.id=(
      SELECT e.id FROM stays prior JOIN current_clinical_entries e ON e.stay_id=prior.id JOIN clinical_records cr ON cr.id=e.id
      WHERE prior.animal_id=s.animal_id AND e.kind='contraindication' AND e.voided=0
        AND (prior.admitted_on,prior.ended_on IS NULL,prior.recorded_at,prior.rowid)
         <= (s.admitted_on,s.ended_on IS NULL,s.recorded_at,s.rowid)
        AND e.occurred_on <= MIN(?1,COALESCE(s.ended_on,?1))
      ORDER BY e.occurred_on DESC, prior.admitted_on DESC, prior.rowid DESC, cr.rowid DESC LIMIT 1)
    LEFT JOIN animal_descriptions d ON d.animal_id=a.id AND d.revision=(
      SELECT MAX(revision) FROM animal_descriptions WHERE animal_id=a.id)
    LEFT JOIN stay_exits x ON x.stay_id=s.id AND x.revision=(
      SELECT MAX(revision) FROM stay_exits WHERE stay_id=s.id)
    LEFT JOIN chip_submissions p ON p.stay_id=s.id AND p.marked_on=k.marked_on
      AND p.marked_number=k.marked_number AND p.submitted_on <= ?1 AND p.revision=(
      SELECT MAX(revision) FROM chip_submissions WHERE stay_id=s.id
        AND marked_on=k.marked_on AND marked_number=k.marked_number)
    LEFT JOIN reproduction_assessments r ON r.stay_id=s.id AND r.assessed_on <= ?1 AND r.revision=(
      SELECT MAX(revision) FROM reproduction_assessments WHERE stay_id=s.id)
    WHERE a.species IN ('dog','cat')";

enum Scope<'a> {
    All,
    Animal(&'a str),
    Stay(&'a str),
}

fn facts(c: &mut SqliteConnection, scope: Scope, today: NaiveDate) -> Result<Vec<Facts>> {
    let query = diesel::sql_query(FACTS)
        .bind::<Text, _>(today.to_string())
        .into_boxed();
    let query = match scope {
        Scope::All => query.sql(" AND s.admitted_on <= ?1"),
        Scope::Animal(id) => query.sql(" AND s.animal_id=?2").bind::<Text, _>(id),
        Scope::Stay(id) => query.sql(" AND s.id=?2").bind::<Text, _>(id),
    };
    query
        .load(c)
        .map_err(|_| "Nie udało się odczytać zgłoszeń czipów lub oceny rozrodczości.".into())
}

impl Facts {
    fn state(&self) -> ReproductionState {
        use ReproductionState::*;
        if self.sterilized_on.is_some() {
            return Completed;
        }
        if self.contraindicated_on.is_some() && !self.clearance_applies {
            return if self.review_contraindication {
                ContraindicationReview
            } else {
                Contraindicated
            };
        }
        let Some(assessment) = &self.assessment else {
            return AssessmentNeeded;
        };
        if assessment.maturity == "immature" {
            return Immature;
        }
        if assessment.maturity != "mature" || assessment.status == "unknown" {
            return AssessmentNeeded;
        }
        if self.species == "cat" {
            match self.sex.as_deref() {
                Some("male") => return BeforeRelease,
                Some("female") => (),
                _ => return SexNeeded,
            }
        }
        if self.quarantine_end.is_none() {
            return QuarantineNeeded;
        }
        Window
    }

    fn duties(&self) -> Result<StayDuties> {
        let mut state = self.state();
        let (window_start, due_on) = if state == ReproductionState::Window {
            let due = day(&self.admitted_on)?
                .checked_add_months(Months::new(8))
                .ok_or("Nie można wyliczyć ośmiu miesięcy od dnia przyjęcia.")?;
            let limit = due.to_string();
            if self.quarantine_end.as_ref().is_some_and(|end| end > &limit) {
                state = ReproductionState::QuarantineConflict;
            }
            (self.quarantine_end.clone(), Some(limit))
        } else {
            (None, None)
        };
        Ok(StayDuties {
            stay_id: self.stay_id.clone(),
            marked_on: self.marked_on.clone(),
            marked_number: self.marked_number.clone(),
            chip_submission: self
                .submission
                .clone()
                .filter(|_| !self.submission_withdrawn),
            submission_revision: self.submission.as_ref().map_or(0, |p| p.revision),
            assessment: self.assessment.clone(),
            reproduction_state: state,
            contraindication_key: self.contraindication_key.clone(),
            window_start,
            due_on,
            evidence_on: match state {
                ReproductionState::Completed => self.sterilized_on.clone(),
                ReproductionState::Contraindicated | ReproductionState::ContraindicationReview => {
                    self.contraindicated_on.clone()
                }
                _ => None,
            },
        })
    }

    fn item(
        &self,
        target: &str,
        field: &str,
        label: &str,
        source: &str,
        kind: &str,
        due_on: Option<String>,
    ) -> Item {
        Item {
            animal_id: self.animal_id.clone(),
            stay_id: self.stay_id.clone(),
            admitted_on: self.admitted_on.clone(),
            target: target.into(),
            field: Some(field.into()),
            label: label.into(),
            source: if self
                .ended_on
                .as_deref()
                .is_some_and(|end| end < "2026-03-18")
            {
                "Dokumentacja archiwalna pobytu".into()
            } else {
                source.into()
            },
            kind: kind.into(),
            due_on,
            year: None,
        }
    }

    fn reproduction_item(&self, duties: &StayDuties, today: NaiveDate) -> Result<Option<Item>> {
        use ReproductionState::*;
        let today_iso = today.to_string();
        let end = self.ended_on.as_ref().filter(|end| **end <= today_iso);
        let release = self.exit_reason.as_deref() == Some("release");
        let (field, label, kind, due) = match duties.reproduction_state {
            Window => {
                let (Some(due), Some(start)) =
                    (duties.due_on.as_deref(), duties.window_start.as_deref())
                else {
                    return Ok(None);
                };
                if start > today_iso.as_str()
                    || end.is_some_and(|end| end.as_str() < due || end.as_str() < start)
                {
                    return Ok(None);
                }
                let remaining = (day(due)? - today).num_days();
                if remaining > 7 {
                    return Ok(None);
                }
                if end.is_some() {
                    (
                        "procedure",
                        "Sprawdź dokumentację kastracji lub przeciwwskazań z zakończonego pobytu",
                        "gap",
                        Some(due.into()),
                    )
                } else {
                    (
                        "procedure",
                        "Kastracja lub sterylizacja do 8 miesięcy od przyjęcia",
                        if remaining < 0 { "overdue" } else { "upcoming" },
                        Some(due.into()),
                    )
                }
            }
            BeforeRelease if end.is_none() => (
                "procedure",
                "Sprawdź dokumentację kastracji kocura przed wydaniem",
                "gap",
                None,
            ),
            BeforeRelease if release => (
                "procedure",
                "Uzupełnij dokumentację kastracji lub przeciwwskazań przed wydaniem kocura",
                "gap",
                None,
            ),
            ContraindicationReview if end.is_none() || release => (
                "assessment",
                "Sprawdź z lekarzem aktualność wcześniejszych przeciwwskazań do zabiegu",
                "gap",
                None,
            ),
            AssessmentNeeded if end.is_none() || release => (
                "assessment",
                "Ustal dojrzałość płciową i stan po zabiegu",
                "gap",
                None,
            ),
            SexNeeded if end.is_none() || release => (
                "sex",
                "Sprawdź płeć w opisie zwierzęcia do oceny obowiązku zabiegu",
                "gap",
                None,
            ),
            Immature if end.is_none() => (
                "assessment",
                "Ponownie oceń dojrzałość płciową w trakcie pobytu",
                "gap",
                None,
            ),
            QuarantineConflict
                if end.is_none()
                    || end.is_some_and(|day| {
                        duties.due_on.as_ref().is_some_and(|due| day >= due)
                    }) =>
            {
                return Ok(Some(self.item(
                    "quarantine",
                    "endedOn",
                    "Sprawdź koniec kwarantanny przypadający po 8 miesiącach od przyjęcia",
                    REPRODUCTION_SOURCE,
                    "gap",
                    duties.due_on.clone(),
                )));
            }
            _ => return Ok(None),
        };
        Ok(Some(self.item(
            "reproduction",
            field,
            label,
            REPRODUCTION_SOURCE,
            kind,
            due,
        )))
    }
}
const REPRODUCTION_SOURCE: &str =
    "§ 9 ust. 5 oraz § 11 pkt 1 lit. e i pkt 6 rozporządzenia, Dz.U. 2026 poz. 154.";

pub(crate) fn items(c: &mut SqliteConnection, today: NaiveDate) -> Result<Vec<Item>> {
    let today_iso = today.to_string();
    let mut list = Vec::new();
    for row in facts(c, Scope::All, today)? {
        if row.marked_on.as_ref().is_some_and(|on| on <= &today_iso)
            && row.marked_number.is_some()
            && (row.submission.is_none() || row.submission_withdrawn)
        {
            list.push(row.item(
                "chipSubmission",
                "databaseName",
                "Potwierdź udostępnienie danych czipa w zewnętrznej bazie",
                "§ 12 ust. 3 rozporządzenia, Dz.U. 2026 poz. 154.",
                "gap",
                None,
            ));
        }
        if let Some(item) = row.reproduction_item(&row.duties()?, today)? {
            list.push(item);
        }
    }
    Ok(list)
}

pub(crate) fn for_card(c: &mut SqliteConnection, animal: &str) -> Result<Vec<StayDuties>> {
    facts(c, Scope::Animal(animal), Local::now().date_naive())?
        .iter()
        .map(Facts::duties)
        .collect()
}

fn stay(c: &mut SqliteConnection, id: &str) -> Result<Facts> {
    facts(c, Scope::Stay(id), Local::now().date_naive())?
        .pop()
        .ok_or_else(|| "Wybierz pobyt psa lub kota.".into())
}
pub fn read(c: &mut SqliteConnection, id: &str) -> Result<StayDuties> {
    stay(c, id)?.duties()
}

fn day(raw: &str) -> Result<NaiveDate> {
    raw.parse::<NaiveDate>()
        .ok()
        .filter(|d| raw.len() == 10 && d.to_string() == raw)
        .ok_or_else(|| "Podaj poprawną datę kalendarzową.".into())
}

struct WriteError(String);
impl From<diesel::result::Error> for WriteError {
    fn from(_: diesel::result::Error) -> Self {
        Self("Nie udało się zapisać danych opieki.".into())
    }
}
fn check_revision(expected: i32, current: i32) -> std::result::Result<(), WriteError> {
    if expected != current {
        return Err(WriteError(
            "Wpis został zmieniony. Otwórz ponownie kartę.".into(),
        ));
    }
    Ok(())
}
pub fn record_submission(
    c: &mut SqliteConnection,
    id: &str,
    marked_on: &str,
    number: &str,
    mut input: Submission,
) -> Result<()> {
    input.database_name = input.database_name.trim().to_owned();
    if input.database_name.is_empty()
        || day(&input.submitted_on)? > Local::now().date_naive()
        || input.submitted_on.as_str() < marked_on
    {
        return Err("Podaj nazwę bazy i faktyczną datę udostępnienia danych, od dnia wszczepienia czipa do dziś.".into());
    }
    c.immediate_transaction::<_, WriteError, _>(|c| {
        let row = stay(c, id).map_err(WriteError)?;
        if row.marked_on.as_deref() != Some(marked_on)
            || row.marked_number.as_deref() != Some(number)
        {
            return Err(WriteError(
                "Dane wszczepionego czipa uległy zmianie. Sprawdź numer i datę w tym pobycie."
                    .into(),
            ));
        }
        let current = row.submission.as_ref().map_or(0, |p| p.revision);
        if !row.submission_withdrawn
            && row.submission.is_some_and(|old| {
                old.database_name == input.database_name
                    && old.submitted_on == input.submitted_on
                    && (current == input.revision || current - 1 == input.revision)
            })
        {
            return Ok(());
        }
        check_revision(input.revision, current)?;
        use chip_submissions::dsl as p;
        diesel::insert_into(p::chip_submissions)
            .values((
                p::stay_id.eq(id),
                p::marked_on.eq(marked_on),
                p::marked_number.eq(number),
                p::revision.eq(current + 1),
                p::database_name.eq(input.database_name),
                p::submitted_on.eq(input.submitted_on),
            ))
            .execute(c)?;
        Ok(())
    })
    .map_err(|e| e.0)
}

pub fn withdraw_submission(
    c: &mut SqliteConnection,
    id: &str,
    marked_on: &str,
    number: &str,
    expected: i32,
) -> Result<()> {
    c.immediate_transaction::<_, WriteError, _>(|c| {
        let row = stay(c, id).map_err(WriteError)?;
        if row.marked_on.as_deref() != Some(marked_on)
            || row.marked_number.as_deref() != Some(number)
        {
            return Err(WriteError(
                "Dane wszczepionego czipa uległy zmianie. Sprawdź bieżący wpis.".into(),
            ));
        }
        let old = row
            .submission
            .ok_or_else(|| WriteError("Brak potwierdzenia do wycofania.".into()))?;
        if row.submission_withdrawn && (old.revision == expected || old.revision - 1 == expected) {
            return Ok(());
        }
        check_revision(expected, old.revision)?;
        use chip_submissions::dsl as p;
        diesel::insert_into(p::chip_submissions)
            .values((
                p::stay_id.eq(id),
                p::marked_on.eq(marked_on),
                p::marked_number.eq(number),
                p::revision.eq(old.revision + 1),
                p::withdrawn.eq(true),
                p::submitted_on.eq(old.submitted_on),
                p::database_name.eq(old.database_name),
            ))
            .execute(c)?;
        Ok(())
    })
    .map_err(|e| e.0)
}

pub fn record_assessment(c: &mut SqliteConnection, id: &str, input: Assessment) -> Result<()> {
    if day(&input.assessed_on)? > Local::now().date_naive()
        || !matches!(input.status.as_str(), "intact" | "unknown" | "cleared")
        || !matches!(input.maturity.as_str(), "unknown" | "immature" | "mature")
    {
        return Err("Sprawdź datę i wynik oceny dojrzałości oraz stan po zabiegu.".into());
    }
    c.immediate_transaction::<_, WriteError, _>(|c| {
        let row = stay(c, id).map_err(WriteError)?;
        if input.assessed_on < row.admitted_on
            || row.ended_on.is_some_and(|end| input.assessed_on > end)
        {
            return Err(WriteError(
                "Data oceny musi przypadać w tym pobycie.".into(),
            ));
        }
        if input.status == "cleared" && (row.contraindication_key.is_none() || row.contraindication_key != input.reviewed_contraindication
            || row.contraindicated_on.as_ref().is_some_and(|on| on > &input.assessed_on)) {
            return Err(WriteError("Sprawdź datę oceny i aktualny wpis lekarza o przeciwwskazaniach. Otwórz ponownie kartę.".into()));
        }
        if input.status != "cleared" && input.reviewed_contraindication.is_some() {
            return Err(WriteError("Powiąż wpis o przeciwwskazaniach tylko z potwierdzeniem ich ustania.".into()));
        }
        let current = row.assessment.as_ref().map_or(0, |a| a.revision);
        if row.assessment.is_some_and(|old| {
            old.assessed_on == input.assessed_on
                && old.status == input.status
                && old.maturity == input.maturity
                && old.reviewed_contraindication == input.reviewed_contraindication
                && (current == input.revision || current - 1 == input.revision)
        }) {
            return Ok(());
        }
        check_revision(input.revision, current)?;
        use reproduction_assessments::dsl as a;
        diesel::insert_into(a::reproduction_assessments)
            .values((
                a::stay_id.eq(id),
                a::revision.eq(current + 1),
                a::assessed_on.eq(input.assessed_on),
                a::maturity.eq(input.maturity),
                a::status.eq(input.status),
                a::reviewed_contraindication.eq(input.reviewed_contraindication),
            ))
            .execute(c)?;
        Ok(())
    })
    .map_err(|e| e.0)
}

// Compare the latest assessment only, so a correction can fix a mistakenly entered date.
pub(crate) fn assessed_on(c: &mut SqliteConnection, stay: &str) -> QueryResult<Option<String>> {
    use reproduction_assessments::dsl as a;
    a::reproduction_assessments
        .filter(a::stay_id.eq(stay))
        .order(a::revision.desc())
        .select(a::assessed_on)
        .first(c)
        .optional()
}

#[tauri::command]
pub(crate) fn get_stay_duties(database: State<Database>, stay_id: String) -> Result<StayDuties> {
    database.with(|c| read(c, &stay_id))
}
#[tauri::command]
pub(crate) fn save_chip_submission(
    database: State<Database>,
    stay_id: String,
    marked_on: String,
    marked_number: String,
    input: Submission,
) -> Result<()> {
    database.with(|c| record_submission(c, &stay_id, &marked_on, &marked_number, input))
}
#[tauri::command]
pub(crate) fn save_reproduction_assessment(
    database: State<Database>,
    stay_id: String,
    input: Assessment,
) -> Result<()> {
    database.with(|c| record_assessment(c, &stay_id, input))
}

#[tauri::command]
pub(crate) fn withdraw_chip_submission(
    database: State<Database>,
    stay_id: String,
    marked_on: String,
    marked_number: String,
    expected_revision: i32,
) -> Result<()> {
    database
        .with(|c| withdraw_submission(c, &stay_id, &marked_on, &marked_number, expected_revision))
}
