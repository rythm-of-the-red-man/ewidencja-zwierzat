use crate::{
    care, clinical,
    db::Result,
    description, health,
    schema::{animal_descriptions, animals, stays},
    vaccination,
};
use chrono::{Local, NaiveDate};
use diesel::{
    dsl::sql,
    prelude::*,
    sql_types::{BigInt, Text},
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub format_version: i32,
    pub sections: Vec<Section>,
    pub missing: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct Section {
    pub title: String,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct Row {
    pub label: String,
    pub value: String,
}

type Field = (&'static str, Option<String>);

impl Document {
    fn section(&mut self, title: &str, fields: Vec<Field>) {
        let rows = fields
            .into_iter()
            .map(|(label, value)| Row {
                label: label.to_owned(),
                value: value.filter(|v| !v.trim().is_empty()).unwrap_or_else(|| {
                    self.missing.push(label.to_owned());
                    "Brak danych w ewidencji".to_owned()
                }),
            })
            .collect();
        self.sections.push(Section {
            title: title.into(),
            rows,
        });
    }
}

fn day(iso: &str) -> String {
    iso.parse::<NaiveDate>()
        .map(|d| d.format("%d.%m.%Y").to_string())
        .unwrap_or_else(|_| iso.to_owned())
}

fn dated(on: &str, text: &str) -> String {
    if text.is_empty() {
        day(on)
    } else {
        format!("{} · {}", day(on), text)
    }
}

// Order by actual admission; recorded time and rowid distinguish readmissions on the same day.
fn stay_order(c: &mut SqliteConnection, stay: &str) -> Result<HashMap<String, usize>> {
    #[derive(QueryableByName)]
    struct Id {
        #[diesel(sql_type = Text)]
        id: String,
    }
    let ids = diesel::sql_query(
        "SELECT s.id FROM stays s JOIN stays t ON s.animal_id = t.animal_id
         WHERE t.id = ? AND (s.admitted_on, s.ended_on IS NULL, s.recorded_at, s.rowid)
                         <= (t.admitted_on, t.ended_on IS NULL, t.recorded_at, t.rowid)
         ORDER BY s.admitted_on, s.ended_on IS NULL, s.recorded_at, s.rowid",
    )
    .bind::<Text, _>(stay)
    .load::<Id>(c)
    .map_err(|_| "Nie udało się odczytać kolejności pobytów.")?;
    Ok(ids
        .into_iter()
        .enumerate()
        .map(|(index, row)| (row.id, index))
        .collect())
}

fn body_mass(grams: i32) -> String {
    let fraction = format!("{:03}", grams % 1000);
    let decimal = fraction.trim_end_matches('0');
    if decimal.is_empty() {
        format!("{} kg", grams / 1000)
    } else {
        format!("{},{decimal} kg", grams / 1000)
    }
}

fn chip_fields(care: &care::Care, cutoff: &str) -> Vec<Field> {
    let input = &care.input;
    let status = input.chip_status.as_deref();
    let mut fields = vec![(
        "Stan oznakowania przy przyjęciu",
        match status {
            Some("compliant") => Some("Zgodny transponder".into()),
            Some("missing") => Some("Stwierdzono brak transpondera".into()),
            Some("noncompliant") => Some("Transponder niezgodny".into()),
            _ => None,
        },
    )];
    match status {
        Some("compliant") => fields.push((
            "Numer zgodnego transpondera przy przyjęciu",
            input.admission_chip.clone(),
        )),
        Some("missing" | "noncompliant") => {
            let marking_on = input.marked_on.as_deref().filter(|d| *d <= cutoff);
            if marking_on.is_none() {
                fields.push((
                    "Planowany termin oznakowania",
                    care.planned_on.as_deref().map(day),
                ));
            }
            fields.push(("Data wykonania oznakowania", marking_on.map(day)));
            let number = input
                .marked_number
                .clone()
                .filter(|_| input.marked_on.as_deref().is_none_or(|d| d <= cutoff));
            fields.push(("Numer wszczepionego transpondera", number));
        }
        _ => {
            if let Some(number) = &input.admission_chip {
                fields.push((
                    "Numer transpondera odnotowany przy przyjęciu (zgodność nieustalona)",
                    Some(number.clone()),
                ));
            }
        }
    }
    fields
}

fn quarantine_fields(input: &care::CareInput, cutoff: &str) -> Vec<Field> {
    let mut fields = vec![
        (
            "Początek kwarantanny",
            input
                .started_on
                .as_deref()
                .filter(|d| *d <= cutoff)
                .map(day),
        ),
        (
            "Zakończenie kwarantanny",
            input.ended_on.as_deref().filter(|d| *d <= cutoff).map(day),
        ),
    ];
    let mut observations: Vec<Field> = input
        .observations
        .iter()
        .filter(|o| o.on.as_str() <= cutoff)
        .map(|o| ("Obserwacja", Some(dated(&o.on, &o.note))))
        .collect();
    if observations.is_empty() {
        fields.push(("Obserwacje podczas kwarantanny", None));
    } else {
        fields.append(&mut observations);
    }
    fields
}

fn vaccination_fields(
    entries: &[vaccination::Input],
    species: &str,
    visits: &HashMap<String, usize>,
    cutoff: &str,
) -> Vec<Field> {
    let mut fields = Vec::new();
    for entry in entries.iter().filter(|v| {
        v.kind == "given"
            && v.on.as_str() <= cutoff
            && v.stay_id.as_ref().is_none_or(|id| visits.contains_key(id))
    }) {
        let diseases = entry
            .diseases
            .iter()
            .map(|d| {
                vaccination::targets(species)
                    .iter()
                    .find(|(code, _)| code == d)
                    .map(|(_, label)| *label)
                    .unwrap_or("inne szczepienie")
            })
            .collect::<Vec<_>>()
            .join(", ");
        let mut detail = dated(&entry.on, &diseases);
        if let Some(note) = &entry.note {
            detail.push_str(" · ");
            detail.push_str(note);
        }
        fields.push(("Szczepienie", Some(detail)));
    }
    if fields.is_empty() {
        fields.push(("Wykonane szczepienia", None));
    }
    fields
}

fn age_field(
    c: &mut SqliteConnection,
    animal: &str,
    description: &description::Description,
    cutoff: &str,
) -> Result<Field> {
    if let Some(birth) = &description.born_on {
        return Ok(("Data urodzenia", Some(day(birth))));
    }
    // A later estimate describes the animal at a different age. Retrieve the last
    // applicable revision, retaining corrections and explicit clearing of the estimate.
    let (age, estimated_on) = if description
        .estimated_on
        .as_deref()
        .is_some_and(|d| d > cutoff)
    {
        use animal_descriptions::dsl as history;
        history::animal_descriptions
            .filter(history::animal_id.eq(animal))
            .filter(
                history::estimated_on
                    .is_null()
                    .or(history::estimated_on.le(cutoff)),
            )
            .order(history::revision.desc())
            .select((history::estimated_age, history::estimated_on))
            .first(c)
            .optional()
            .map_err(|_| "Nie udało się odczytać historycznego oszacowania wieku.")?
            .unwrap_or_default()
    } else {
        (
            description.estimated_age.clone(),
            description.estimated_on.clone(),
        )
    };
    Ok(match age {
        Some(age) => {
            let value = match estimated_on {
                Some(iso) => format!("{age} (oszacowano {})", day(&iso)),
                None => age,
            };
            (
                "Wiek oszacowany przez lekarza lub technika weterynarii",
                Some(value),
            )
        }
        None => (
            "Data urodzenia lub wiek oszacowany przez lekarza lub technika weterynarii",
            None,
        ),
    })
}

pub fn preview(c: &mut SqliteConnection, stay_id: &str) -> Result<Document> {
    let (animal, species, species_name, name, number, ended) = stays::table
        .inner_join(animals::table)
        .filter(stays::id.eq(stay_id))
        .select((
            animals::id,
            animals::species,
            animals::species_name,
            animals::name,
            animals::registry_number,
            stays::ended_on,
        ))
        .first::<(
            String,
            String,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
        )>(c)
        .optional()
        .map_err(|_| "Nie udało się odczytać danych zwierzęcia do wypisu.")?
        .ok_or("Nie znaleziono pobytu.")?;
    let today = Local::now().date_naive().to_string();
    let cutoff = ended
        .as_deref()
        .map_or(today.as_str(), |end| end.min(&today));
    let visits = stay_order(c, stay_id)?;
    let description = description::read(c, &animal)?
        .map(|record| record.description)
        .unwrap_or_default();
    use health::current_health_entries::dsl as h;
    // Original insertion order breaks ties between measurements on one day.
    // Correcting one measurement does not make it the last one performed that day.
    let first_write = sql::<BigInt>(
        "(SELECT original.rowid FROM health_entries original
          WHERE original.id = current_health_entries.id AND original.revision = 1)",
    );
    let measurements = h::current_health_entries
        .filter(h::stay_id.eq_any(visits.keys()))
        .filter(h::observed_on.le(cutoff))
        .select((health::Entry::as_select(), first_write))
        .load::<(health::Entry, i64)>(c)
        .map_err(|_| "Nie udało się odczytać pomiarów i ocen kondycji do wypisu.")?;
    let latest = |kind: &str| {
        measurements
            .iter()
            .filter(|(h, _)| h.kind == kind)
            .max_by_key(|(h, write)| (&h.on, visits[&h.stay_id], *write))
            .map(|(h, _)| h)
    };
    let care = care::read(c, stay_id)?;
    let vaccinations =
        vaccination::for_card(c, &animal, &species, description.born_on.as_deref(), false)?;
    let clinical: Vec<_> = clinical::for_card(c, &animal)?
        .into_iter()
        .filter(|e| !e.voided && e.input.on.as_str() <= cutoff && visits.contains_key(&e.stay_id))
        .collect();
    let duties = crate::care_duties::read(c, stay_id)?;

    let age = age_field(c, &animal, &description, cutoff)?;
    let species_label = match species.as_str() {
        "dog" => Some("Pies".into()),
        "cat" => Some("Kot".into()),
        _ => species_name,
    };
    let sex = match description.sex.as_deref() {
        Some("female") => Some("Samica".into()),
        Some("male") => Some("Samiec".into()),
        Some("intersex") => Some("Interpłciowe".into()),
        _ => None,
    };
    use crate::care_duties::ReproductionState;
    let reproductive_status = match duties.reproduction_state {
        ReproductionState::Completed => Some("Wykonanie zabiegu potwierdzone".into()),
        ReproductionState::Contraindicated => {
            Some("Odnotowano przeciwwskazania. Brak potwierdzenia wykonania zabiegu.".into())
        }
        ReproductionState::ContraindicationReview => Some(
            "Odnotowano wcześniejsze przeciwwskazania. Ich aktualność wymaga oceny lekarza.".into(),
        ),
        _ => duties.assessment.as_ref().and_then(|assessment| {
            let text = match assessment.status.as_str() {
                "intact" => "Według oceny zabiegu nie wykonano",
                "cleared" => {
                    "Według oceny zabiegu nie wykonano. Lekarz potwierdził ustanie przeciwwskazań"
                }
                _ => return None,
            };
            Some(dated(&assessment.assessed_on, text))
        }),
    };
    let weight =
        latest("weight").and_then(|entry| entry.grams.map(|g| dated(&entry.on, &body_mass(g))));
    let assessment = latest("assessment")
        .and_then(|entry| entry.note.as_deref().map(|note| dated(&entry.on, note)));
    let mut document = Document {
        format_version: 1,
        sections: Vec::new(),
        missing: Vec::new(),
    };
    let issuer = crate::issuer::read(c)?;
    if !issuer.name.is_empty() {
        let mut fields = vec![("Nazwa podmiotu", Some(issuer.name))];
        if !issuer.details.is_empty() {
            fields.push(("Dane adresowe i rejestrowe", Some(issuer.details)));
        }
        document.section("Podmiot wydający", fields);
    }
    document.section(
        "Opis zwierzęcia",
        vec![
            ("Gatunek", species_label),
            ("Imię", name),
            ("Numer ewidencyjny", number),
            age,
            ("Ostatnia masa ciała i data ważenia", weight),
            ("Płeć", sex),
            ("Kastracja lub sterylizacja", reproductive_status),
            ("Rasa lub typ rasy", description.breed),
            ("Umaszczenie", description.coat),
            ("Znaki szczególne", description.marks),
            ("Ostatnia ocena kondycji i stanu zdrowia", assessment),
        ],
    );
    document.section("Oznakowanie", chip_fields(&care, cutoff));
    document.section("Kwarantanna", quarantine_fields(&care.input, cutoff));
    document.section(
        "Szczepienia",
        vaccination_fields(&vaccinations.entries, &species, &visits, cutoff),
    );
    let mut procedures = Vec::new();
    let mut reproduction = Vec::new();
    for entry in clinical {
        let i = entry.input;
        let field = Some(dated(&i.on, &i.note));
        match i.kind.as_str() {
            "sterilization" => reproduction.push(("Data kastracji lub sterylizacji", field)),
            "contraindication" => reproduction.push((
                "Przeciwwskazania stwierdzone przez lekarza weterynarii",
                field,
            )),
            _ => {
                if let Some(label) = clinical::kind_label(&i.kind) {
                    procedures.push((label, field));
                }
            }
        }
    }
    if procedures.is_empty() {
        procedures.push(("Wykonane badania i zabiegi", None));
    }
    if reproduction.is_empty() {
        reproduction.push((
            "Data zabiegu lub przeciwwskazania stwierdzone przez lekarza weterynarii",
            None,
        ));
    }
    document.section("Badania, leczenie i profilaktyka", procedures);
    document.section(
        "Zabieg trwałego pozbawienia zdolności rozrodczych",
        reproduction,
    );
    Ok(document)
}
