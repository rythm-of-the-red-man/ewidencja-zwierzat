use crate::{
    db::Result,
    schema::{animals, stays, vaccination_entries as history},
    worklist::Item,
};
use chrono::{Days, Local, Months, NaiveDate};
use diesel::{
    prelude::*,
    sql_types::{Nullable, Text},
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

diesel::table! {
    current_vaccinations (id) {
        id -> Text,
        revision -> Integer,
        animal_id -> Text,
        stay_id -> Nullable<Text>,
        kind -> Text,
        occurred_on -> Text,
        disease_codes -> Text,
        due_on -> Nullable<Text>,
        note -> Nullable<Text>,
        write_order -> BigInt,
    }
}
diesel::allow_tables_to_appear_in_same_query!(current_vaccinations, stays);
use current_vaccinations::dsl as current;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Input {
    pub id: String,
    pub revision: i32,
    pub stay_id: Option<String>,
    pub kind: String,
    pub on: String,
    pub diseases: Vec<String>,
    pub due_on: Option<String>,
    pub note: Option<String>,
}

#[derive(Queryable, Selectable)]
#[diesel(table_name=current_vaccinations)]
struct Row {
    animal_id: String,
    id: String,
    revision: i32,
    stay_id: Option<String>,
    kind: String,
    occurred_on: String,
    disease_codes: String,
    due_on: Option<String>,
    note: Option<String>,
}
impl Row {
    fn into_input(self) -> Input {
        Input {
            id: self.id,
            revision: self.revision,
            stay_id: self.stay_id,
            kind: self.kind,
            on: self.occurred_on,
            diseases: self.disease_codes.split(',').map(str::to_owned).collect(),
            due_on: self.due_on,
            note: self.note,
        }
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub diseases: Vec<String>,
    pub label: String,
    pub source: String,
    pub due_on: Option<String>,
}
#[derive(Serialize)]
pub struct Card {
    pub entries: Vec<Input>,
    pub schedule: Vec<Reminder>,
}

const DOG: &[(&str, &str)] = &[
    ("rabies", "wścieklizna"),
    ("parvovirus", "parwowiroza"),
    ("parainfluenza", "parainfluenza"),
    ("distemper", "nosówka"),
];
const CAT: &[(&str, &str)] = &[
    ("rabies", "wścieklizna"),
    ("panleukopenia", "panleukopenia"),
    ("herpesvirus", "herpeswiroza"),
    ("calicivirus", "kaliciwiroza"),
];
const SHELTER: &str = "Rozporządzenie MRiRW z 7 lutego 2026 r., § 9 ust. 1 pkt 2 lit. b.";
const DOG_RABIES: &str = "Ustawa o zdrowiu zwierząt, art. 44 ust. 1–2.";
const VET: &str = "Termin wskazany przez lekarza weterynarii.";
pub(crate) fn targets(species: &str) -> &'static [(&'static str, &'static str)] {
    match species {
        "dog" => DOG,
        "cat" => CAT,
        _ => &[],
    }
}
fn date(raw: &str) -> Result<NaiveDate> {
    raw.parse::<NaiveDate>()
        .ok()
        .filter(|d| raw.len() == 10 && d.to_string() == raw)
        .ok_or_else(|| "Podaj poprawną datę.".into())
}
impl Input {
    fn validate(&mut self, species: &str) -> Result<()> {
        self.diseases.sort();
        self.diseases.dedup();
        self.note = self
            .note
            .take()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty());
        if self.diseases.is_empty()
            || self
                .diseases
                .iter()
                .any(|d| d != "custom" && !targets(species).iter().any(|(code, _)| code == d))
        {
            return Err("Wskaż zakres szczepienia właściwy dla gatunku.".into());
        }
        let custom = self.diseases.iter().any(|d| d == "custom");
        if custom
            && (self.note.is_none()
                || self.diseases.len() != 1
                || self.kind != "given"
                || self.due_on.is_some())
        {
            return Err("Przy innym szczepieniu wpisz jego nazwę w opisie.".into());
        }
        let on = date(&self.on)?;
        if on > Local::now().date_naive() {
            return Err("Data czynności nie może przypadać w przyszłości.".into());
        }
        match self.kind.as_str() {
            "given" => (),
            "plan" if self.due_on.is_some() => (),
            "first" | "unknown" if self.diseases == ["rabies"] && self.due_on.is_none() => (),
            _ => return Err("Sprawdź rodzaj wpisu, zakres szczepienia i termin zalecenia.".into()),
        }
        if let Some(raw) = &self.due_on {
            let due = date(raw)?;
            if due < on || (due == on && self.kind == "given") {
                return Err("Sprawdź termin zalecenia względem daty czynności.".into());
            }
        }
        Ok(())
    }
}
struct SaveError(String);
impl From<diesel::result::Error> for SaveError {
    fn from(_: diesel::result::Error) -> Self {
        Self("Nie udało się zapisać szczepienia.".into())
    }
}
pub fn save(c: &mut SqliteConnection, animal: &str, mut input: Input) -> Result<()> {
    if uuid::Uuid::parse_str(&input.id).is_err() || input.revision < 0 {
        return Err("Niepoprawny identyfikator lub wersja wpisu.".into());
    }
    c.immediate_transaction::<_, SaveError, _>(|c| {
        let species = animals::table.find(animal).select(animals::species).first::<String>(c)?;
        input.validate(&species).map_err(SaveError)?;
        let birth = crate::description::read(c, animal).map_err(SaveError)?.and_then(|r| r.description.born_on);
        if birth.as_ref().is_some_and(|b| &input.on < b) {
            return Err(SaveError("Data wpisu poprzedza urodzenie zwierzęcia.".into()));
        }
        let exits = crate::stay_exit::for_card(c, animal).map_err(SaveError)?;
        if exits.iter().any(|e| e.input.reason == "death" && e.input.ended_on < input.on) {
            return Err(SaveError("Data czynności przypada po śmierci zwierzęcia.".into()));
        }
        if let Some(stay) = &input.stay_id {
            let visit = stays::table.find(stay)
                .filter(stays::animal_id.eq(animal))
                .select((stays::admitted_on, stays::ended_on))
                .first::<(String, Option<String>)>(c)
                .optional()?;
            if !visit.is_some_and(|(start,end)| start <= input.on && end.is_none_or(|d| input.on <= d)) {
                return Err(SaveError("Data czynności musi przypadać w wybranym pobycie. Dla wpisu z książeczki wybierz dokumentację zewnętrzną.".into()));
            }
        }
        let old = current::current_vaccinations.find(&input.id)
            .select(Row::as_select()).first(c).optional()?;
        let revision = old.as_ref().map_or(0, |row| row.revision);
        if let Some(row) = old {
            if row.animal_id != animal {
                return Err(SaveError("Ten wpis należy do innej karty.".into()));
            }
            if input.revision == revision || input.revision == revision - 1 {
                let mut previous = row.into_input();
                previous.revision = input.revision;
                if previous == input { return Ok(()); }
            }
        }
        if revision != input.revision {
            return Err(SaveError("Wpis został już zmieniony. Otwórz ponownie kartę.".into()));
        }
        if input.kind == "first" {
            let earlier = current::current_vaccinations.filter(current::animal_id.eq(animal))
                .filter(current::id.ne(&input.id)).filter(current::kind.eq("given"))
                .filter(current::occurred_on.lt(&input.on))
                .select(current::disease_codes).load::<String>(c)?;
            if earlier.iter().any(|s| s.split(',').any(|code| code == "rabies")) {
                return Err(SaveError("W karcie jest wcześniejsze szczepienie przeciw wściekliźnie. Sprawdź datę i rodzaj wpisu.".into()));
            }
        }
        diesel::insert_into(history::table).values((
            history::id.eq(&input.id),
            history::revision.eq(revision + 1),
            history::animal_id.eq(animal),
            history::stay_id.eq(&input.stay_id),
            history::kind.eq(&input.kind),
            history::occurred_on.eq(&input.on),
            history::disease_codes.eq(input.diseases.join(",")),
            history::due_on.eq(&input.due_on),
            history::note.eq(&input.note),
        )).execute(c)?;
        Ok(())
    }).map_err(|e| e.0)
}

fn rabies_reminder(
    species: &str,
    birth: Option<&str>,
    given: Option<&Input>,
    status: Option<&str>,
    has_plan: bool,
) -> Result<Option<(&'static str, Option<String>)>> {
    let three_months = if species == "dog" {
        birth
            .map(date)
            .transpose()?
            .and_then(|d| d.checked_add_months(Months::new(3)))
    } else {
        None
    };
    if let Some(last) = given {
        let on = date(&last.on)?;
        if three_months.is_some_and(|start| on < start) {
            return Ok(Some((
                "Sprawdź z lekarzem szczepienie wykonane przed ukończeniem 3. miesiąca życia",
                None,
            )));
        }
        let due = on
            .checked_add_months(Months::new(12))
            .ok_or("Nie można wyliczyć terminu szczepienia.")?;
        return Ok(Some(("Kolejne szczepienie", Some(due.to_string()))));
    }
    match status {
        Some("first") => (),
        Some("unknown") => {
            return Ok((!has_plan).then_some((
                "Ustal z lekarzem dalsze postępowanie przy nieznanej historii",
                None,
            )))
        }
        _ => return Ok(Some(("Sprawdź historię szczepienia", None))),
    }
    if let Some(start) = three_months {
        let due = start
            .checked_add_days(Days::new(30))
            .ok_or("Nie można wyliczyć daty pierwszego szczepienia.")?;
        return Ok(Some(("Pierwsze szczepienie", Some(due.to_string()))));
    }
    Ok((!has_plan).then_some(("Ustal z lekarzem termin pierwszego szczepienia", None)))
}

// Entries arrive newest first. An administration closes earlier recommendations for that disease.
fn schedule(
    species: &str,
    birth: Option<&str>,
    entries: &[Input],
    today: NaiveDate,
) -> Result<Vec<Reminder>> {
    let mut groups: Vec<Reminder> = Vec::new();
    let day = today.to_string();
    for &(code, _) in targets(species) {
        let matching: Vec<_> = entries
            .iter()
            .filter(|r| r.on <= day && r.diseases.iter().any(|d| d == code))
            .collect();
        let given = matching.iter().copied().find(|r| r.kind == "given");
        let vet_due = matching.iter().find_map(|r| {
            let due = r.due_on.as_deref()?;
            let applies = match (r.kind.as_str(), given) {
                ("given", Some(shot)) => r.id == shot.id,
                ("plan", Some(shot)) => {
                    r.on > shot.on || (r.on == shot.on && due > shot.on.as_str())
                }
                ("plan", None) => true,
                _ => false,
            };
            applies.then_some(due)
        });
        let mut add = |label: &str, source: &str, due: Option<String>| {
            if let Some(g) = groups
                .iter_mut()
                .find(|g| g.label == label && g.source == source && g.due_on == due)
            {
                g.diseases.push(code.into())
            } else {
                groups.push(Reminder {
                    diseases: vec![code.into()],
                    label: label.into(),
                    source: source.into(),
                    due_on: due,
                })
            }
        };
        if code == "rabies" {
            let status = matching
                .iter()
                .find(|r| matches!(r.kind.as_str(), "first" | "unknown"))
                .map(|r| r.kind.as_str());
            if let Some((label, due)) =
                rabies_reminder(species, birth, given, status, vet_due.is_some())?
            {
                let source = if species == "dog" {
                    DOG_RABIES
                } else {
                    SHELTER
                };
                if due.is_some() && due.as_deref() == vet_due {
                    add(label, &format!("{source} {VET}"), due);
                    continue;
                }
                add(label, source, due);
            }
        } else if given.is_none() && vet_due.is_none() {
            add("Sprawdź historię lub zalecenia lekarza", SHELTER, None);
        }
        if let Some(due) = vet_due {
            add("Termin wskazany przez lekarza", VET, Some(due.into()));
        }
    }
    Ok(groups)
}

pub(crate) fn for_card(
    c: &mut SqliteConnection,
    animal: &str,
    species: &str,
    birth: Option<&str>,
    active: bool,
) -> Result<Card> {
    let entries = current::current_vaccinations
        .filter(current::animal_id.eq(animal))
        .order((current::occurred_on.desc(), current::write_order.desc()))
        .select(Row::as_select())
        .load(c)
        .map_err(|_| "Nie udało się odczytać szczepień.")?
        .into_iter()
        .map(Row::into_input)
        .collect::<Vec<_>>();
    let schedule = if active {
        schedule(species, birth, &entries, Local::now().date_naive())?
    } else {
        vec![]
    };
    Ok(Card { entries, schedule })
}

#[derive(QueryableByName)]
struct Resident {
    #[diesel(sql_type=Text)]
    animal_id: String,
    #[diesel(sql_type=Text)]
    species: String,
    #[diesel(sql_type=Text)]
    stay_id: String,
    #[diesel(sql_type=Text)]
    admitted_on: String,
    #[diesel(sql_type=Nullable<Text>)]
    born_on: Option<String>,
}
pub(crate) fn items(c: &mut SqliteConnection, today: NaiveDate) -> Result<Vec<Item>> {
    let day = today.to_string();
    if day.as_str() < "2026-03-18" {
        return Ok(vec![]);
    }
    let residents=diesel::sql_query("SELECT s.animal_id, a.species, s.id AS stay_id, s.admitted_on, d.born_on FROM stays s
        JOIN animals a ON a.id=s.animal_id LEFT JOIN animal_descriptions d ON d.animal_id=a.id AND d.revision=(SELECT MAX(revision) FROM animal_descriptions WHERE animal_id=a.id)
        WHERE s.ended_on IS NULL AND s.admitted_on<=? AND a.species IN ('dog','cat')").bind::<Text,_>(&day).load::<Resident>(c)
        .map_err(|_|"Nie udało się sprawdzić pobytów dla terminów szczepień.")?;
    let rows = current::current_vaccinations
        .filter(
            current::animal_id.eq_any(
                stays::table
                    .filter(stays::ended_on.is_null())
                    .select(stays::animal_id),
            ),
        )
        .filter(current::occurred_on.le(&day))
        .order((current::occurred_on.desc(), current::write_order.desc()))
        .select(Row::as_select())
        .load(c)
        .map_err(|_| "Nie udało się sprawdzić terminów szczepień.")?;
    let mut by_animal = HashMap::<String, Vec<Input>>::new();
    for row in rows {
        by_animal
            .entry(row.animal_id.clone())
            .or_default()
            .push(row.into_input())
    }
    let mut items = Vec::new();
    for r in residents {
        let entries = by_animal.remove(&r.animal_id).unwrap_or_default();
        for group in schedule(&r.species, r.born_on.as_deref(), &entries, today)? {
            let kind = match group.due_on.as_deref() {
                Some(s) if (date(s)? - today).num_days() > 7 => continue,
                Some(s) if s < day.as_str() => "overdue",
                Some(_) => "upcoming",
                None => "gap",
            };
            let names = targets(&r.species)
                .iter()
                .filter(|(code, _)| group.diseases.iter().any(|d| d == code))
                .map(|(_, name)| *name)
                .collect::<Vec<_>>()
                .join(", ");
            let label = format!("{} · {names}", group.label);
            items.push(Item {
                animal_id: r.animal_id.clone(),
                stay_id: r.stay_id.clone(),
                admitted_on: r.admitted_on.clone(),
                target: "vaccination".into(),
                field: group.diseases.first().cloned(),
                year: None,
                label,
                source: group.source,
                kind: kind.into(),
                due_on: group.due_on,
            });
        }
    }
    Ok(items)
}
