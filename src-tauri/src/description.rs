use crate::{
    db::Result,
    schema::{animal_descriptions, stays},
    worklist::Item,
};
use chrono::{Local, NaiveDate};
use diesel::{prelude::*, sql_types::Text};
use serde::{Deserialize, Serialize};

#[derive(
    Clone,
    Debug,
    Default,
    PartialEq,
    Deserialize,
    Serialize,
    Queryable,
    QueryableByName,
    Selectable,
    Insertable,
)]
#[diesel(table_name = animal_descriptions)]
#[serde(rename_all = "camelCase")]
pub struct Description {
    pub born_on: Option<String>,
    pub estimated_age: Option<String>,
    pub estimated_on: Option<String>,
    pub sex: Option<String>,
    pub breed: Option<String>,
    pub coat: Option<String>,
    pub marks: Option<String>,
}

#[derive(Queryable, Selectable, Serialize)]
#[diesel(table_name = animal_descriptions)]
pub struct Record {
    pub revision: i32,
    #[serde(flatten)]
    #[diesel(embed)]
    pub description: Description,
}

pub fn read(c: &mut SqliteConnection, animal: &str) -> Result<Option<Record>> {
    animal_descriptions::table
        .filter(animal_descriptions::animal_id.eq(animal))
        .order(animal_descriptions::revision.desc())
        .select(Record::as_select())
        .first(c)
        .optional()
        .map_err(|_| "Nie udało się odczytać opisu zwierzęcia.".into())
}

fn valid_date(raw: &str) -> bool {
    raw.len() == 10
        && raw
            .parse::<NaiveDate>()
            .is_ok_and(|d| d.to_string() == raw && d <= Local::now().date_naive())
}

impl Description {
    fn normalize(&mut self, first_admission: &str) -> Result<()> {
        for field in [
            &mut self.born_on,
            &mut self.estimated_age,
            &mut self.estimated_on,
            &mut self.sex,
            &mut self.breed,
            &mut self.coat,
            &mut self.marks,
        ] {
            *field = field
                .take()
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty());
        }
        if let Some(birth) = self.born_on.as_deref() {
            if !valid_date(birth) || birth > first_admission {
                return Err("Data urodzenia musi być poprawna i przypadać najpóźniej w dniu pierwszego przyjęcia.".into());
            }
            if self.estimated_age.is_some() {
                return Err("Wybierz znaną datę urodzenia albo wiek oszacowany.".into());
            }
        }
        if self
            .estimated_on
            .as_deref()
            .is_some_and(|s| !valid_date(s) || self.estimated_age.is_none())
        {
            return Err("Do daty oszacowania wpisz oszacowany wiek. Data może przypadać najpóźniej dzisiaj.".into());
        }
        if self
            .sex
            .as_deref()
            .is_some_and(|s| !matches!(s, "female" | "male" | "intersex"))
        {
            return Err("Wybierz płeć z listy.".into());
        }
        Ok(())
    }
}

pub(crate) fn write(
    c: &mut SqliteConnection,
    animal: &str,
    mut input: Description,
    expected_revision: i32,
) -> Result<()> {
    let first = stays::table
        .filter(stays::animal_id.eq(animal))
        .select(diesel::dsl::min(stays::admitted_on))
        .first::<Option<String>>(c)
        .map_err(|_| "Nie można sprawdzić daty pierwszego przyjęcia.")?
        .ok_or("Nie znaleziono karty z pobytem.")?;
    input.normalize(&first)?;
    if let Some(birth) = &input.born_on {
        use crate::clinical::current_clinical_entries::dsl as e;
        let before_birth = e::current_clinical_entries
            .inner_join(stays::table)
            .filter(e::voided.eq(false))
            .filter(stays::animal_id.eq(animal))
            .filter(e::occurred_on.lt(birth));
        if diesel::select(diesel::dsl::exists(before_birth))
            .get_result::<bool>(c)
            .map_err(|_| "Nie udało się sprawdzić historii weterynaryjnej.")?
        {
            return Err("Data urodzenia przypada po zapisanej czynności weterynaryjnej.".into());
        }
        use crate::vaccination::current_vaccinations::dsl as v;
        let earlier = v::current_vaccinations
            .filter(v::animal_id.eq(animal))
            .filter(v::occurred_on.lt(birth));
        if diesel::select(diesel::dsl::exists(earlier))
            .get_result::<bool>(c)
            .map_err(|_| "Nie udało się sprawdzić historii szczepień.")?
        {
            return Err(
                "Data urodzenia przypada po zapisanej czynności dotyczącej szczepienia.".into(),
            );
        }
    }
    let old = read(c, animal)?;
    let revision = old.as_ref().map_or(0, |row| row.revision);
    let unchanged = old.map(|row| row.description).unwrap_or_default() == input;
    if unchanged
        && (expected_revision == revision || (revision > 0 && expected_revision == revision - 1))
    {
        return Ok(());
    }
    if expected_revision != revision {
        return Err(
            "Opis został już zmieniony. Otwórz ponownie kartę, aby wczytać aktualną wersję.".into(),
        );
    }
    diesel::insert_into(animal_descriptions::table)
        .values((
            animal_descriptions::animal_id.eq(animal),
            animal_descriptions::revision.eq(revision + 1),
            &input,
        ))
        .execute(c)
        .map_err(|_| "Nie udało się zapisać opisu zwierzęcia.")?;
    Ok(())
}

pub fn save(
    c: &mut SqliteConnection,
    animal: &str,
    input: Description,
    expected_revision: i32,
) -> Result<()> {
    #[derive(Debug)]
    struct SaveError(String);
    impl From<diesel::result::Error> for SaveError {
        fn from(_: diesel::result::Error) -> Self {
            Self("Nie udało się zapisać opisu zwierzęcia.".into())
        }
    }
    c.immediate_transaction::<_, SaveError, _>(|c| {
        write(c, animal, input, expected_revision).map_err(SaveError)
    })
    .map_err(|e| e.0)
}

#[derive(QueryableByName)]
struct Candidate {
    #[diesel(sql_type = Text)]
    animal_id: String,
    #[diesel(sql_type = Text)]
    stay_id: String,
    #[diesel(sql_type = Text)]
    admitted_on: String,
    #[diesel(embed)]
    description: Description,
}

pub(crate) fn items(c: &mut SqliteConnection, today: NaiveDate) -> Result<Vec<Item>> {
    let effective = "2026-03-18";
    let day = today.to_string();
    if day.as_str() < effective {
        return Ok(Vec::new());
    }
    let candidates = diesel::sql_query(
        "SELECT a.id AS animal_id, s.id AS stay_id, s.admitted_on, d.born_on, d.estimated_age,
                d.estimated_on, d.sex, d.breed, d.coat, d.marks
           FROM animals a JOIN stays s ON s.id = (
               SELECT r.id FROM stays r WHERE r.animal_id = a.id AND r.admitted_on <= ?
               ORDER BY (r.ended_on IS NULL) DESC, r.admitted_on DESC, r.recorded_at DESC, r.rowid DESC LIMIT 1)
           LEFT JOIN animal_descriptions d ON d.animal_id = a.id AND d.revision = (
               SELECT MAX(p.revision) FROM animal_descriptions p WHERE p.animal_id = a.id)
          WHERE a.species IN ('dog','cat') AND (s.ended_on IS NULL OR s.ended_on >= ?)"
    ).bind::<Text,_>(day).bind::<Text,_>(effective).load::<Candidate>(c)
        .map_err(|_| "Nie udało się sprawdzić braków w opisie zwierząt.")?;
    let mut result = Vec::new();
    for row in candidates {
        let d = row.description;
        let fields = [
            (
                d.born_on.is_none() && d.estimated_age.is_none(),
                "age",
                "Uzupełnij datę urodzenia lub wiek oszacowany",
                "c",
            ),
            (d.sex.is_none(), "sex", "Uzupełnij płeć", "e"),
            (
                d.breed.is_none(),
                "breed",
                "Uzupełnij rasę lub typ rasy",
                "f",
            ),
            (d.coat.is_none(), "coat", "Uzupełnij umaszczenie", "g"),
            (
                d.marks.is_none(),
                "marks",
                "Uzupełnij znaki szczególne",
                "h",
            ),
        ];
        let missing: Vec<_> = fields.iter().filter(|(absent, ..)| *absent).collect();
        if let Some((_, field, label, _)) = missing.first() {
            let count = missing.len();
            let label = match count {
                1 => label.to_string(),
                2..=4 => format!("Uzupełnij opis zwierzęcia ({count} pola)"),
                _ => format!("Uzupełnij opis zwierzęcia ({count} pól)"),
            };
            let letters = missing.iter().map(|f| f.3).collect::<Vec<_>>().join(", ");
            result.push(Item {
                animal_id: row.animal_id,
                stay_id: row.stay_id,
                admitted_on: row.admitted_on,
                target: "description".into(),
                field: Some(field.to_string()),
                year: None,
                label,
                source: format!(
                    "Rozporządzenie MRiRW z 7 lutego 2026 r., § 11 pkt 1 lit. {letters}."
                ),
                kind: "gap".into(),
                due_on: None,
            });
        }
    }
    Ok(result)
}
