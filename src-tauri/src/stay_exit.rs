use crate::health::current_health_entries::dsl as health;
use crate::{
    db::Result,
    gaps::admission_source,
    schema::{animals, quarantine_observations, stay_care, stay_exits, stays},
    worklist::Item,
};
use chrono::{Local, NaiveDate};
use diesel::{
    dsl::{exists, sql},
    prelude::*,
    sql_types::{BigInt, Bool, Nullable, Text},
};
use serde::{Deserialize, Serialize};

// The composite primary key supports finding the latest revision for each stay.
const CURRENT: &str = "stay_exits.revision = (SELECT MAX(e.revision) FROM stay_exits e WHERE e.stay_id = stay_exits.stay_id)";

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, Queryable, Selectable, Insertable)]
#[diesel(table_name=stay_exits)]
#[serde(rename_all = "camelCase")]
pub struct ExitInput {
    pub ended_on: String,
    pub reason: String,
    pub party: Option<String>,
    pub name: Option<String>,
    pub surname: Option<String>,
    pub location: Option<String>,
    pub address: Option<String>,
    pub destination_number: Option<String>,
}

#[derive(Serialize, Queryable, Selectable)]
#[diesel(table_name=stay_exits)]
#[serde(rename_all = "camelCase")]
pub struct ExitRecord {
    pub stay_id: String,
    pub revision: i32,
    #[serde(flatten)]
    #[diesel(embed)]
    pub input: ExitInput,
}

pub fn for_card(c: &mut SqliteConnection, animal: &str) -> Result<Vec<ExitRecord>> {
    stay_exits::table
        .inner_join(stays::table)
        .filter(stays::animal_id.eq(animal))
        .filter(sql::<Bool>(CURRENT))
        .select(ExitRecord::as_select())
        .load(c)
        .map_err(|_| "Nie udało się odczytać zakończeń pobytów.".into())
}
pub(crate) fn recorded_death() -> diesel::expression::SqlLiteral<Bool> {
    sql(&format!(
        "EXISTS (SELECT 1 FROM stays s JOIN stay_exits ON stay_exits.stay_id = s.id
         WHERE s.animal_id = animals.id AND stay_exits.reason = 'death' AND {CURRENT})"
    ))
}

impl ExitInput {
    fn validate(&mut self) -> Result<()> {
        let day = self
            .ended_on
            .parse::<NaiveDate>()
            .ok()
            .filter(|d| d.to_string() == self.ended_on && self.ended_on.len() == 10);
        if day.is_none_or(|d| d > Local::now().date_naive()) {
            return Err("Podaj faktyczną datę zakończenia pobytu, najpóźniej dzisiejszą.".into());
        }
        for field in [
            &mut self.name,
            &mut self.surname,
            &mut self.location,
            &mut self.address,
            &mut self.destination_number,
        ] {
            *field = field
                .take()
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty());
        }
        let has_contact = self.name.is_some()
            || self.surname.is_some()
            || self.location.is_some()
            || self.address.is_some();
        let valid = match (self.reason.as_str(), self.party.as_deref()) {
            ("release", Some("person" | "owner" | "establishment" | "organization")) => true,
            ("release" | "missing", None) => !has_contact,
            ("death", None) => true,
            _ => false,
        };
        if !valid
            || (self.surname.is_some()
                && !matches!(self.party.as_deref(), Some("person" | "owner")))
            || (self.destination_number.is_some() && self.party.as_deref() != Some("establishment"))
        {
            return Err("Sprawdź dane odbiorcy dla wybranego zdarzenia.".into());
        }
        Ok(())
    }

    fn gap(&self) -> Option<(&'static str, &'static str)> {
        match (self.reason.as_str(), self.party.as_deref()) {
            ("release", None) => Some(("party", "Ustal, komu wydano zwierzę")),
            ("release", Some("person" | "owner")) if self.name.is_none() => {
                Some(("name", "Uzupełnij imię odbiorcy"))
            }
            ("release", Some("person" | "owner")) if self.surname.is_none() => {
                Some(("surname", "Uzupełnij nazwisko odbiorcy"))
            }
            ("release", Some("owner")) => None,
            ("release", Some("person")) if self.location.is_none() => {
                Some(("location", "Uzupełnij miejscowość zamieszkania nabywcy"))
            }
            ("release", Some("person")) if self.address.is_none() => {
                Some(("address", "Uzupełnij szczegóły adresu nabywcy"))
            }
            ("release", _) if self.name.is_none() => {
                Some(("name", "Uzupełnij nazwę podmiotu odbierającego zwierzę"))
            }
            ("release", _) if self.location.is_none() => {
                Some(("location", "Uzupełnij siedzibę odbiorcy"))
            }
            ("release", _) if self.address.is_none() => {
                Some(("address", "Uzupełnij adres odbiorcy"))
            }
            ("release", Some("establishment")) if self.destination_number.is_none() => {
                Some(("destinationNumber", "Uzupełnij numer zakładu przeznaczenia"))
            }
            ("death", _) if self.name.is_none() => {
                Some(("name", "Uzupełnij nazwę zakładu po przekazaniu zwłok"))
            }
            ("death", _) if self.location.is_none() => Some((
                "location",
                "Uzupełnij siedzibę zakładu odbierającego zwłoki",
            )),
            ("death", _) if self.address.is_none() => {
                Some(("address", "Uzupełnij adres zakładu odbierającego zwłoki"))
            }
            _ => None,
        }
    }

    fn source(&self, species: &str, field: &str) -> String {
        if field == "destinationNumber" {
            return "Rozporządzenie (UE) 2019/2035, art. 22 lit. c".into();
        }
        match (self.reason.as_str(), self.party.as_deref()) {
            ("release", Some("person")) => {
                "Ustawa o ochronie zwierząt, art. 11b ust. 3 pkt 2 (dane nabywcy)".into()
            }
            ("release", Some("owner")) => {
                "Ewidencja odbioru przez dotychczasowego właściciela".into()
            }
            ("release", _) => admission_source(species, "pkt 10"),
            _ => admission_source(species, "pkt 11"),
        }
    }
}

pub(crate) fn items(c: &mut SqliteConnection) -> Result<Vec<Item>> {
    let rows = stays::table
        .inner_join(animals::table)
        .left_join(stay_exits::table)
        .filter(stays::ended_on.is_not_null())
        .filter(
            stay_exits::revision
                .nullable()
                .is_null()
                .or(sql::<Bool>(CURRENT)),
        )
        .select((
            stays::animal_id,
            stays::id,
            stays::admitted_on,
            animals::species,
            Option::<ExitInput>::as_select(),
            crate::retention::recipient_retired(),
        ))
        .load::<(String, String, String, String, Option<ExitInput>, bool)>(c)
        .map_err(|_| "Nie udało się odczytać braków w dokumentacji zakończenia pobytów.")?;
    Ok(rows
        .into_iter()
        .filter_map(
            |(animal_id, stay_id, admitted_on, species, input, retired)| {
                let (field, label, source) = match input {
                    None => (
                        "reason",
                        "Ustal sposób zakończenia pobytu",
                        "Archiwalny pobyt bez opisu zakończenia".into(),
                    ),
                    Some(input) => {
                        let (field, label) = if retired && input.reason == "release" {
                            if input.party.as_deref() == Some("establishment")
                                && input.destination_number.is_none()
                            {
                                ("destinationNumber", "Uzupełnij numer zakładu przeznaczenia")
                            } else {
                                return None;
                            }
                        } else {
                            input.gap()?
                        };
                        (field, label, input.source(&species, field))
                    }
                };
                Some(Item {
                    animal_id,
                    stay_id,
                    admitted_on,
                    target: "exit".into(),
                    field: Some(field.into()),
                    label: label.into(),
                    source,
                    kind: "gap".into(),
                    year: None,
                    due_on: None,
                })
            },
        )
        .collect())
}

struct SaveError(String);
impl From<diesel::result::Error> for SaveError {
    fn from(_: diesel::result::Error) -> Self {
        Self("Nie udało się zapisać zakończenia pobytu.".into())
    }
}

pub fn save(
    c: &mut SqliteConnection,
    id: &str,
    mut input: ExitInput,
    expected_revision: i32,
) -> Result<()> {
    input.validate()?;
    c.immediate_transaction::<_, SaveError, _>(|c| {
        let (animal, start, rowid) = stays::table
            .find(id)
            .select((
                stays::animal_id,
                stays::admitted_on,
                sql::<BigInt>("stays.rowid"),
            ))
            .first::<(String, String, i64)>(c)
            .optional()?
            .ok_or_else(|| SaveError("Nie znaleziono pobytu.".into()))?;
        let previous = stay_exits::table
            .filter(stay_exits::stay_id.eq(id))
            .order(stay_exits::revision.desc())
            .select(ExitRecord::as_select())
            .first(c)
            .optional()?;
        if previous.as_ref().is_some_and(|p| p.input == input) {
            return Ok(());
        }
        let revision = previous.map_or(0, |p| p.revision);
        if expected_revision != revision {
            return Err(SaveError(
                "Wpis zmienił się od otwarcia formularza. Otwórz ponownie kartę.".into(),
            ));
        }
        if input.ended_on < start {
            return Err(SaveError("Zakończenie pobytu poprzedza przyjęcie.".into()));
        }
        crate::retention::check_exit(c, id, &input).map_err(SaveError)?;
        crate::housing::check_exit(c, id, &input.ended_on).map_err(SaveError)?;
        if crate::foster::after_exit(c, id, &input.ended_on)? {
            return Err(SaveError("Po tej dacie zapisano przekazanie do domu tymczasowego lub powrót. Sprawdź datę zakończenia pobytu.".into()));
        }
        if input.reason == "release" && revision > 0 {
            use crate::schema::{discharge_versions as copies, paper_discharges as paper};
            let generated = copies::table
                .filter(copies::stay_id.eq(id))
                .select(diesel::dsl::min(copies::handed_on))
                .first::<Option<String>>(c)?;
            // Recording an already handed paper copy also sets an upper bound when its precise date is unknown.
            let paper_day = paper::table.filter(paper::stay_id.eq(id))
                .select(sql::<Nullable<Text>>(
                    "MIN(COALESCE(handed_on, recorded_on))"
                )).first::<Option<String>>(c)?;
            let cleared_day = crate::retention::earliest_handoff(c,id)?;
            let earliest = generated.into_iter().chain(paper_day).chain(cleared_day).min();
            if let Some(day) = earliest.filter(|day| day < &input.ended_on) {
                return Err(SaveError(format!(
                    "Odnotowano przekazanie wypisu najpóźniej {day}. Data wydania zwierzęcia nie może być późniejsza."
                )));
            }
        }
        let next = stays::table
            .filter(stays::animal_id.eq(&animal))
            .filter(stays::id.ne(id))
            .filter(
                stays::admitted_on.gt(&start).or(stays::admitted_on
                    .eq(&start)
                    .and(sql::<BigInt>("stays.rowid").gt(rowid))),
            )
            .order(stays::admitted_on)
            .select(stays::admitted_on)
            .first::<String>(c)
            .optional()?;
        if let Some(next) = next {
            if input.reason == "death" || input.ended_on > next {
                return Err(SaveError(format!(
                    "W tej karcie jest kolejny pobyt od {next}. Sprawdź rodzaj zdarzenia i datę."
                )));
            }
        }
        use crate::outing_exceptions::current_outing_exceptions::dsl as exception;
        let after_exit = exception::current_outing_exceptions
            .filter(exception::stay_id.eq(id))
            .filter(exception::started_on.gt(&input.ended_on));
        if diesel::select(exists(after_exit)).get_result::<bool>(c)? {
            return Err(SaveError("Po tej dacie zapisano początek wyjątku od częstotliwości wyjść. Sprawdź daty w karcie psa.".into()));
        }
        if crate::care_duties::assessed_on(c, id)?.is_some_and(|on| on > input.ended_on) {
            return Err(SaveError("Po tej dacie zapisano ocenę dojrzałości płciowej w tym pobycie.".into()));
        }
        let later_marking = diesel::select(exists(
            stay_care::table
                .find(id)
                .filter(stay_care::marked_on.gt(&input.ended_on)),
        ))
        .get_result::<bool>(c)?;
        let later_observation = diesel::select(exists(
            quarantine_observations::table
                .filter(quarantine_observations::stay_id.eq(id))
                .filter(quarantine_observations::observed_on.gt(&input.ended_on)),
        ))
        .get_result::<bool>(c)?;
        let later_health = diesel::select(exists(
            health::current_health_entries
                .filter(health::stay_id.eq(id))
                .filter(health::observed_on.gt(&input.ended_on)),
        ))
        .get_result::<bool>(c)?;
        use crate::clinical::current_clinical_entries::dsl as e;
        let later_clinical = e::current_clinical_entries.filter(e::stay_id.eq(id))
            .filter(e::voided.eq(false))
            .filter(e::occurred_on.gt(&input.ended_on));
        if diesel::select(exists(later_clinical)).get_result::<bool>(c)? {
            return Err(SaveError("Po tej dacie w pobycie zapisano czynność weterynaryjną. Sprawdź datę zakończenia pobytu.".into()));
        }
        use crate::outings::current_outings::dsl as o;
        let later_outing = o::current_outings.filter(o::stay_id.eq(id)).filter(o::day.gt(&input.ended_on));
        if diesel::select(exists(later_outing)).get_result::<bool>(c)? {
            return Err(SaveError("Po tej dacie zapisano spacer lub wybieg psa. Sprawdź datę zakończenia pobytu.".into()));
        }
        use crate::vaccination::current_vaccinations::dsl as v;
        let mut vaccination_rows = v::current_vaccinations
            .filter(v::animal_id.eq(&animal))
            .filter(v::occurred_on.gt(&input.ended_on))
            .into_boxed();
        if input.reason != "death" {
            vaccination_rows = vaccination_rows.filter(v::stay_id.eq(id));
        }
        if diesel::select(exists(vaccination_rows)).get_result::<bool>(c)? {
            return Err(SaveError("Po tej dacie w karcie jest czynność dotycząca szczepienia. Sprawdź datę zdarzenia.".into()));
        }
        if later_health {
            return Err(SaveError("Po tej dacie zapisano ważenie lub ocenę kondycji. Sprawdź datę zdarzenia w karcie.".into()));
        }
        if later_marking || later_observation {
            return Err(SaveError(
                "Po tej dacie zapisano wykonane czipowanie lub obserwację. Sprawdź daty w karcie."
                    .into(),
            ));
        }
        diesel::insert_into(stay_exits::table)
            .values((
                stay_exits::stay_id.eq(id),
                stay_exits::revision.eq(revision + 1),
                &input,
            ))
            .execute(c)?;
        diesel::update(stays::table.find(id))
            .set(stays::ended_on.eq(&input.ended_on))
            .execute(c)?;
        Ok(())
    })
    .map_err(|e| e.0)
}
