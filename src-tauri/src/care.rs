mod admission_date;
use crate::{
    db::Result,
    schema::{animals, care_history, quarantine_observations, stay_care, stays},
    worklist::Item,
};
pub(crate) use admission_date::correct_admission_date;
use chrono::{Days, Local, NaiveDate};
use diesel::{
    dsl::{exists, sql},
    prelude::*,
    result::{DatabaseErrorKind, Error},
    sql_types::BigInt,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, PartialEq, Queryable, Selectable, Serialize)]
#[diesel(table_name = quarantine_observations)]
pub struct Observation {
    #[diesel(column_name = observed_on)]
    pub on: String,
    pub note: String,
}

#[derive(AsChangeset, Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[diesel(table_name = stay_care, treat_none_as_null = true)]
#[serde(rename_all = "camelCase")]
pub struct CareInput {
    pub started_on: Option<String>,
    pub ended_on: Option<String>,
    #[serde(default)]
    #[diesel(skip_update)]
    pub observations: Vec<Observation>,
    pub chip_status: Option<String>,
    pub admission_chip: Option<String>,
    pub booked_on: Option<String>,
    #[serde(default)]
    pub awaiting_vet: bool,
    pub vet_note: Option<String>,
    pub vet_due_on: Option<String>,
    pub marked_on: Option<String>,
    pub marked_number: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Care {
    pub input: CareInput,
    pub due_on: Option<String>,
    pub standard_due_on: Option<String>,
    pub planned_on: Option<String>,
}

#[derive(Queryable, Selectable)]
#[diesel(table_name = stay_care)]
struct Stored {
    manual_quarantine_start: bool,
    manual_quarantine_end: bool,
    initial_chip: Option<String>,
    started_on: Option<String>,
    ended_on: Option<String>,
    chip_status: Option<String>,
    admission_chip: Option<String>,
    booked_on: Option<String>,
    awaiting_vet: bool,
    vet_note: Option<String>,
    vet_due_on: Option<String>,
    marked_on: Option<String>,
    marked_number: Option<String>,
}

impl Stored {
    fn input(self, observations: Vec<Observation>) -> CareInput {
        CareInput {
            started_on: self.started_on,
            ended_on: self.ended_on,
            chip_status: self.chip_status,
            admission_chip: self.admission_chip,
            booked_on: self.booked_on,
            awaiting_vet: self.awaiting_vet,
            vet_note: self.vet_note,
            vet_due_on: self.vet_due_on,
            marked_on: self.marked_on,
            marked_number: self.marked_number,
            observations,
        }
    }
}

#[derive(Queryable, Selectable)]
#[diesel(table_name = stays)]
struct Stay {
    id: String,
    animal_id: String,
    admitted_on: String,
    ended_on: Option<String>,
}

struct CareError(String);
impl From<Error> for CareError {
    fn from(value: Error) -> Self {
        Self(
            match value {
                Error::NotFound => "Nie znaleziono pobytu.",
                Error::DatabaseError(DatabaseErrorKind::UniqueViolation, _) => {
                    "Ten numer czipa należy już do innej karty. Sprawdź numer."
                }
                _ => "Nie udało się odczytać lub zapisać danych opieki.",
            }
            .into(),
        )
    }
}

fn record(c: &mut SqliteConnection, stay_id: &str) -> QueryResult<(Stay, String, Stored)> {
    stays::table
        .inner_join(animals::table)
        .inner_join(stay_care::table.on(stay_care::stay_id.eq(stays::id)))
        .filter(stays::id.eq(stay_id))
        .select((Stay::as_select(), animals::species, Stored::as_select()))
        .first(c)
}

fn observations(c: &mut SqliteConnection, stay_id: &str) -> QueryResult<Vec<Observation>> {
    quarantine_observations::table
        .filter(quarantine_observations::stay_id.eq(stay_id))
        .order((
            quarantine_observations::observed_on,
            quarantine_observations::id,
        ))
        .select(Observation::as_select())
        .load(c)
}

impl CareInput {
    fn needs_marking(&self) -> bool {
        matches!(
            self.chip_status.as_deref(),
            Some("missing" | "noncompliant")
        )
    }

    fn needs_marking_for(&self, species: &str) -> bool {
        self.needs_marking() && matches!(species, "dog" | "cat")
    }

    fn standard_due_date(&self, species: &str) -> Option<NaiveDate> {
        if !matches!(species, "dog" | "cat") {
            return None;
        }
        let end = self.ended_on.as_ref()?.parse::<NaiveDate>().ok()?;
        end.checked_add_days(Days::new(7))
    }

    fn due_date(&self, species: &str) -> Option<NaiveDate> {
        if !self.needs_marking_for(species) {
            return None;
        }
        if self.vet_note.is_some() {
            return self.vet_due_on.as_ref()?.parse().ok();
        }
        self.standard_due_date(species)
    }

    fn normalize(&mut self, initial_chip: Option<&str>) {
        for field in [
            &mut self.started_on,
            &mut self.ended_on,
            &mut self.chip_status,
            &mut self.admission_chip,
            &mut self.booked_on,
            &mut self.vet_note,
            &mut self.vet_due_on,
            &mut self.marked_on,
            &mut self.marked_number,
        ] {
            *field = field
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
        }
        if self.chip_status.is_none() && self.admission_chip.is_none() {
            self.admission_chip = initial_chip.map(str::to_owned);
        }
        if self.chip_status.as_deref() == Some("missing") {
            self.admission_chip = None;
        }
        for observation in &mut self.observations {
            observation.note = observation.note.trim().to_owned();
        }
        // A backfilled observation belongs at its actual date. Keep same-day entries in input order.
        self.observations.sort_by(|a, b| a.on.cmp(&b.on));
    }

    fn validate(&self, stay: &Stay, stored: &Stored, today: NaiveDate) -> Result<()> {
        for (planned, previous) in [
            (&self.started_on, &stored.started_on),
            (&self.ended_on, &stored.ended_on),
        ] {
            let Some(raw) = planned else { continue };
            date(raw)?;
            // A stay may have ended early. Preserve its original plan when editing other data.
            if raw < &stay.admitted_on
                || (planned != previous && stay.ended_on.as_ref().is_some_and(|exit| raw > exit))
            {
                return Err("Data kwarantanny musi przypadać w okresie tego pobytu.".into());
            }
        }
        for raw in self
            .marked_on
            .iter()
            .chain(self.observations.iter().map(|o| &o.on))
        {
            let date = date(raw)?;
            if date > today
                || raw < &stay.admitted_on
                || stay.ended_on.as_ref().is_some_and(|end| raw > end)
            {
                return Err("Podaj faktyczną datę przypadającą w okresie tego pobytu.".into());
            }
        }
        if let (Some(start), Some(end)) = (&self.started_on, &self.ended_on) {
            if end < start {
                return Err("Koniec kwarantanny poprzedza jej początek.".into());
            }
        }
        for observation in &self.observations {
            if observation.note.is_empty() {
                return Err("Wpisz treść obserwacji.".into());
            }
            if self
                .started_on
                .as_ref()
                .is_some_and(|start| &observation.on < start)
                || self
                    .ended_on
                    .as_ref()
                    .is_some_and(|end| &observation.on > end)
            {
                return Err("Data obserwacji musi przypadać w okresie kwarantanny.".into());
            }
        }
        if !matches!(
            self.chip_status.as_deref(),
            None | Some("compliant" | "missing" | "noncompliant")
        ) {
            return Err("Wybierz prawidłowy stan czipa przy przyjęciu.".into());
        }
        if !self.needs_marking()
            && (self.booked_on.is_some()
                || self.awaiting_vet
                || self.vet_note.is_some()
                || self.vet_due_on.is_some()
                || self.marked_on.is_some()
                || self.marked_number.is_some())
        {
            return Err(
                "Aby zapisać dane oznakowania w schronisku, podaj stan czipa przy przyjęciu."
                    .into(),
            );
        }
        if let Some(booked) = &self.booked_on {
            date(booked)?;
            if booked < &stay.admitted_on {
                return Err(
                    "Zaplanowana data czipowania poprzedza przyjęcie do schroniska.".into(),
                );
            }
        }
        if self.awaiting_vet && self.vet_note.is_some() {
            return Err("Po wpisaniu zalecenia lekarza zakończ oczekiwanie na konsultację.".into());
        }
        if let Some(due) = &self.vet_due_on {
            date(due)?;
            if due < &stay.admitted_on {
                return Err("Zalecony termin poprzedza przyjęcie do schroniska.".into());
            }
            if self.vet_note.is_none() {
                return Err("Zapisz zalecenie lekarza dotyczące terminu oznakowania.".into());
            }
        }
        Ok(())
    }
}

fn date(raw: &str) -> Result<NaiveDate> {
    raw.parse::<NaiveDate>()
        .ok()
        .filter(|d| raw.len() == 10 && d.to_string() == raw)
        .ok_or_else(|| "Podaj poprawną datę kalendarzową.".to_owned())
}

pub fn read(c: &mut SqliteConnection, stay_id: &str) -> Result<Care> {
    c.transaction::<_, CareError, _>(|c| {
        let (_, species, stored) = record(c, stay_id)?;
        let input = stored.input(observations(c, stay_id)?);
        let due_on = input.due_date(&species).map(|due| due.to_string());
        let standard_due_on = input.standard_due_date(&species).map(|due| due.to_string());
        let planned_on = if input.needs_marking_for(&species) {
            input.booked_on.clone().or_else(|| due_on.clone())
        } else {
            None
        };
        Ok(Care {
            input,
            due_on,
            standard_due_on,
            planned_on,
        })
    })
    .map_err(|e| e.0)
}

fn archive(
    c: &mut SqliteConnection,
    stay_id: &str,
    previous: &CareInput,
) -> std::result::Result<(), CareError> {
    let json = serde_json::to_string(previous)
        .map_err(|_| CareError("Nie udało się zachować poprzedniego wpisu.".into()))?;
    diesel::insert_into(care_history::table)
        .values((
            care_history::stay_id.eq(stay_id),
            care_history::previous_data.eq(json),
        ))
        .execute(c)?;
    Ok(())
}

pub fn save(c: &mut SqliteConnection, stay_id: &str, input: CareInput) -> Result<()> {
    save_for_admission(c, stay_id, input, None)
}

pub fn save_for_admission(
    c: &mut SqliteConnection,
    stay_id: &str,
    mut input: CareInput,
    expected_admission: Option<&str>,
) -> Result<()> {
    c.immediate_transaction::<_, CareError, _>(|c| {
        let (stay, _, stored) = record(c, stay_id)?;
        if expected_admission.is_some_and(|date| date != stay.admitted_on) {
            return Err(CareError("Data przyjęcia została zmieniona. Otwórz ponownie kartę, aby wczytać aktualne terminy.".into()));
        }
        input.normalize(stored.initial_chip.as_deref());
        input
            .validate(&stay, &stored, Local::now().date_naive())
            .map_err(CareError)?;
        let current_chip = input
            .marked_number
            .as_deref()
            .or(input.admission_chip.as_deref());
        let manual_start = stored.manual_quarantine_start || input.started_on != stored.started_on;
        let manual_end = stored.manual_quarantine_end || input.ended_on != stored.ended_on;
        let previous = stored.input(observations(c, stay_id)?);
        if previous == input {
            return Ok(());
        }
        archive(c, stay_id, &previous)?;
        diesel::update(stay_care::table.find(stay_id))
            .set((
                &input,
                stay_care::manual_quarantine_start.eq(manual_start),
                stay_care::manual_quarantine_end.eq(manual_end),
            ))
            .execute(c)?;
        if previous.observations != input.observations {
            diesel::delete(
                quarantine_observations::table.filter(quarantine_observations::stay_id.eq(stay_id)),
            )
            .execute(c)?;
            for observation in &input.observations {
                diesel::insert_into(quarantine_observations::table)
                    .values((
                        quarantine_observations::stay_id.eq(stay_id),
                        quarantine_observations::observed_on.eq(&observation.on),
                        quarantine_observations::note.eq(&observation.note),
                    ))
                    .execute(c)?;
            }
        }
        // Admission order breaks ties when two stays start and end on the same day.
        let latest = stays::table
            .filter(stays::animal_id.eq(&stay.animal_id))
            .order((
                stays::ended_on.is_null().desc(),
                stays::admitted_on.desc(),
                stays::recorded_at.desc(),
                sql::<BigInt>("stays.rowid").desc(),
            ))
            .select(stays::id)
            .first::<String>(c)?;
        if latest == stay_id {
            diesel::update(animals::table.find(stay.animal_id))
                .set(animals::chip.eq(current_chip))
                .execute(c)?;
        }
        Ok(())
    })
    .map_err(|e| e.0)
}

const QUARANTINE_SOURCE: &str = "Dokumentacja okresu kwarantanny i obserwacji (§ 11 pkt 4 rozporządzenia, Dz.U. 2026 poz. 154).";
const CHIP_SOURCE: &str = "Stan oznakowania przy przyjęciu i numer transpondera (§ 10 ust. 1 i § 11 pkt 1 lit. j rozporządzenia, Dz.U. 2026 poz. 154).";

impl Stay {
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
            stay_id: self.id.clone(),
            admitted_on: self.admitted_on.clone(),
            target: target.into(),
            field: Some(field.into()),
            label: label.into(),
            source: source.into(),
            kind: kind.into(),
            year: None,
            due_on,
        }
    }

    fn quarantine_items(
        &self,
        input: &CareInput,
        observed: bool,
        today: &str,
        items: &mut Vec<Item>,
    ) {
        for (date, field, label) in [
            (
                &input.started_on,
                "startedOn",
                "Ustal datę rozpoczęcia kwarantanny w tym pobycie",
            ),
            (
                &input.ended_on,
                "endedOn",
                "Ustal datę zakończenia kwarantanny w tym pobycie",
            ),
        ] {
            if date
                .as_ref()
                .is_none_or(|day| self.ended_on.as_ref().is_some_and(|exit| day > exit))
            {
                items.push(self.item("quarantine", field, label, QUARANTINE_SOURCE, "gap", None));
            }
        }

        let last_day_in_stay = self
            .ended_on
            .as_deref()
            .map_or(today, |exit| exit.min(today));
        let observations_expected = match input.started_on.as_deref() {
            Some(start) => start <= last_day_in_stay,
            None => {
                self.ended_on.is_some()
                    || input
                        .ended_on
                        .as_deref()
                        .is_some_and(|end| end <= last_day_in_stay)
            }
        };
        if !observed && observations_expected {
            items.push(self.item(
                "quarantine",
                "observations",
                "Uzupełnij obserwacje z kwarantanny",
                QUARANTINE_SOURCE,
                "gap",
                None,
            ));
        }
    }

    fn chip_reminder(
        &self,
        field: &str,
        label: &str,
        source: &str,
        due: NaiveDate,
        today: NaiveDate,
    ) -> Option<Item> {
        let days = (due - today).num_days();
        if days > 7 {
            return None;
        }
        let kind = if days < 0 { "overdue" } else { "upcoming" };
        Some(self.item("chip", field, label, source, kind, Some(due.to_string())))
    }

    fn chip_items(
        &self,
        input: &CareInput,
        species: &str,
        today: NaiveDate,
        items: &mut Vec<Item>,
    ) {
        let mut gap = |field: &str, label: &str| {
            items.push(self.item("chip", field, label, CHIP_SOURCE, "gap", None));
        };
        match input.chip_status.as_deref() {
            None => return gap("chipStatus", "Ustal stan czipa przy przyjęciu"),
            Some("compliant") => {
                if input.admission_chip.is_none() {
                    gap(
                        "admissionChip",
                        "Uzupełnij numer zgodnego czipa przy przyjęciu",
                    );
                }
                return;
            }
            _ => (),
        }
        match (&input.marked_on, &input.marked_number) {
            (Some(_), Some(_)) => return,
            (Some(_), None) => return gap("markedNumber", "Uzupełnij numer wszczepionego czipa"),
            (None, Some(_)) => return gap("markedOn", "Ustal datę oznakowania w schronisku"),
            (None, None) => (),
        }
        if self.ended_on.is_some() {
            return gap(
                "markedOn",
                "Ustal, czy wykonano oznakowanie podczas tego pobytu",
            );
        }

        let due = input.due_date(species);
        let booked = input
            .booked_on
            .as_deref()
            .and_then(|date| date.parse().ok());
        if let Some(day) = booked.filter(|day| Some(*day) != due) {
            items.extend(self.chip_reminder(
                "bookedOn",
                "Zaplanowane czipowanie",
                "Termin czipowania ustalony przez schronisko.",
                day,
                today,
            ));
        }
        if input.awaiting_vet {
            items.push(self.item(
                "chip",
                "vetNote",
                "Skonsultuj czipowanie z lekarzem weterynarii",
                "W karcie zaznaczono oczekiwanie na zalecenie lekarza.",
                "gap",
                None,
            ));
        }

        let source = if let Some(note) = &input.vet_note {
            if input.vet_due_on.is_none() {
                items.push(self.item(
                    "chip",
                    "vetNote",
                    "Sprawdź zalecenie lekarza bez daty oznakowania",
                    &format!(
                        "Zalecenie lekarza weterynarii dotyczące oznakowania (§ 10 ust. 2): {note}"
                    ),
                    "gap",
                    None,
                ));
                return;
            }
            format!("Termin z zalecenia lekarza weterynarii (§ 10 ust. 2): {note}")
        } else if let Some(end) = &input.ended_on {
            format!("Plan pobytu wskazuje koniec kwarantanny {end}. Termin oznakowania przypada 7 dni później (§ 10 ust. 2 rozporządzenia, Dz.U. 2026 poz. 154).")
        } else {
            return;
        };
        if let Some(day) = due {
            let label = if booked == Some(day) {
                "Czipowanie zaplanowane na dzień upływu terminu"
            } else {
                "Oznakuj zwierzę zgodnym transponderem"
            };
            items.extend(self.chip_reminder("markedOn", label, &source, day, today));
        }
    }
}

pub fn items(c: &mut SqliteConnection, today: NaiveDate) -> Result<Vec<Item>> {
    let records = stays::table
        .inner_join(animals::table)
        .inner_join(stay_care::table.on(stay_care::stay_id.eq(stays::id)))
        .filter(animals::species.eq_any(["dog", "cat"]))
        .select((
            Stay::as_select(),
            animals::species,
            Stored::as_select(),
            exists(
                quarantine_observations::table
                    .filter(quarantine_observations::stay_id.eq(stays::id)),
            ),
        ))
        .load::<(Stay, String, Stored, bool)>(c)
        .map_err(|_| "Nie udało się odczytać danych kwarantanny i oznakowania.")?;
    let mut result = Vec::new();
    let today_iso = today.to_string();
    for (stay, species, stored, observed) in records {
        let input = stored.input(Vec::new());
        stay.quarantine_items(&input, observed, &today_iso, &mut result);
        stay.chip_items(&input, &species, today, &mut result);
    }
    Ok(result)
}
