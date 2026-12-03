use crate::{
    db::Result,
    handover::Handover,
    schema::{animals, photos, registry_counter, stays},
};
use diesel::{
    prelude::*,
    result::{DatabaseErrorKind, Error},
    sql_types::Bool,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Admission {
    pub request_id: String,
    pub animal_id: Option<String>,
    pub species: Option<String>,
    pub species_name: Option<String>,
    pub registry_number: Option<String>,
    pub name: Option<String>,
    pub chip: Option<String>,
    pub admitted_on: String,
    pub condition: Option<String>,
    pub housing: Option<String>,
    #[serde(flatten)]
    pub handover: Handover,
    #[serde(default)]
    pub generate_number: bool,
    pub municipality: Option<String>,
    pub description: Option<crate::description::Description>,
}

#[derive(Debug, PartialEq, Serialize, Queryable)]
#[serde(rename_all = "camelCase")]
pub struct Receipt {
    pub animal_id: String,
    pub stay_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub label: &'static str,
    pub source: String,
    pub animal_id: String,
    pub stay_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnimalRow {
    pub animal_id: String,
    pub species: String,
    pub species_label: String,
    pub name: Option<String>,
    pub registry_number: Option<String>,
    pub chip: Option<String>,
    pub current_stay_id: Option<String>,
    pub in_foster_care: bool,
    pub recorded_death: bool,
    pub missing_photo: Option<Reminder>,
}

#[derive(Serialize, Queryable, Selectable)]
#[diesel(table_name = stays)]
#[serde(rename_all = "camelCase")]
pub struct Stay {
    #[diesel(embed)]
    pub retention: crate::retention::Status,
    pub id: String,
    pub admitted_on: String,
    pub ended_on: Option<String>,
    pub condition: Option<String>,
    #[diesel(select_expression = crate::housing::current_place(), select_expression_type = diesel::expression::SqlLiteral<diesel::sql_types::Nullable<diesel::sql_types::Text>>)]
    pub housing: Option<String>,
    #[diesel(column_name = housing)]
    pub baseline_housing: Option<String>,
    #[diesel(select_expression = crate::housing::legacy_baseline(), select_expression_type = diesel::expression::SqlLiteral<Bool>)]
    pub legacy_housing: bool,
    #[diesel(select_expression = crate::discharge::has_stored_discharge(), select_expression_type = diesel::expression::SqlLiteral<Bool>)]
    pub has_stored_discharge: bool,
    pub sender_name: Option<String>,
    pub sender_location: Option<String>,
    pub sender_address: Option<String>,
    pub sender_kind: Option<String>,
    pub arrival_note: Option<String>,
    pub municipality: Option<String>,
    pub origin_establishment: bool,
    pub origin_place: Option<String>,
    pub origin_number: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnimalCard {
    pub animal: AnimalRow,
    pub stays: Vec<Stay>,
    pub exits: Vec<crate::stay_exit::ExitRecord>,
    pub foster_placements: Vec<crate::foster::Placement>,
    pub health: Vec<crate::health::Entry>,
    pub clinical: Vec<crate::clinical::Entry>,
    pub vaccinations: crate::vaccination::Card,
    pub duties: Vec<crate::care_duties::StayDuties>,
    pub description: Option<crate::description::Record>,
    pub photo_preview: Option<String>,
}

fn clean(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|v| !v.is_empty())
}

struct WriteError(String);
impl From<Error> for WriteError {
    fn from(error: Error) -> Self {
        Self(
            match error {
                Error::DatabaseError(DatabaseErrorKind::UniqueViolation, _) => {
                    "Numer ewidencyjny lub czip jest już w kartotece. Wyszukaj istniejącą kartę."
                }
                Error::NotFound => "Nie znaleziono karty zwierzęcia.",
                _ => "Zapis przyjęcia nie powiódł się.",
            }
            .into(),
        )
    }
}

fn next_number(c: &mut SqliteConnection) -> QueryResult<(i64, String)> {
    let mut value: i64 = registry_counter::table
        .find(1)
        .select(registry_counter::last_value)
        .first(c)?;
    loop {
        value = value.checked_add(1).ok_or(Error::RollbackTransaction)?;
        let number = format!("EW-{value:06}");
        let used: bool = diesel::select(diesel::dsl::exists(
            animals::table.filter(animals::registry_number.eq(&number)),
        ))
        .get_result(c)?;
        if !used {
            return Ok((value, number));
        }
    }
}
pub fn suggest_number(c: &mut SqliteConnection) -> Result<String> {
    next_number(c)
        .map(|(_, number)| number)
        .map_err(|_| "Nie udało się wygenerować numeru.".into())
}

fn assign_number(
    c: &mut SqliteConnection,
    manual: Option<&str>,
    generate: bool,
) -> QueryResult<Option<String>> {
    if !generate {
        return Ok(clean(manual).map(str::to_owned));
    }
    let (sequence, number) = next_number(c)?;
    diesel::update(registry_counter::table.find(1))
        .set(registry_counter::last_value.eq(sequence))
        .execute(c)?;
    Ok(Some(number))
}

pub fn fill_identity(
    c: &mut SqliteConnection,
    id: &str,
    name: Option<&str>,
    number: Option<&str>,
    generate: bool,
) -> Result<()> {
    c.immediate_transaction::<_, WriteError, _>(|c| {
        let target = animals::table.find(id);
        let (old_name, old_number) = target
            .select((animals::name, animals::registry_number))
            .first::<(Option<String>, Option<String>)>(c)?;
        let saved_number = match old_number {
            Some(value) => Some(value),
            None => assign_number(c, number, generate)?,
        };
        let saved_name = old_name.as_deref().or_else(|| clean(name));
        diesel::update(target)
            .set((
                animals::name.eq(saved_name),
                animals::registry_number.eq(saved_number),
            ))
            .execute(c)?;
        Ok(())
    })
    .map_err(|e| e.0)
}

pub(crate) fn admission_date(raw: &str) -> Result<chrono::NaiveDate> {
    let day = chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .map_err(|_| "Podaj poprawną datę przyjęcia.")?;
    if day.to_string() != raw || day > chrono::Local::now().date_naive() {
        return Err("Podaj faktyczną datę przyjęcia.".into());
    }
    Ok(day)
}

pub fn admit(c: &mut SqliteConnection, data: Admission) -> Result<Receipt> {
    if Uuid::parse_str(&data.request_id).is_err() {
        return Err("Brak identyfikatora przyjęcia.".into());
    }
    admission_date(&data.admitted_on)?;
    c.immediate_transaction::<_, WriteError, _>(|c| {
        if let Some(old) = stays::table
            .filter(stays::request_id.eq(&data.request_id))
            .select((stays::animal_id, stays::id))
            .first::<Receipt>(c)
            .optional()?
        {
            return Ok(old);
        }
        let animal_id = if let Some(existing) = &data.animal_id {
            let recorded_death = animals::table
                .find(existing)
                .select(crate::stay_exit::recorded_death())
                .first::<bool>(c)?;
            if recorded_death {
                return Err(WriteError(
                    "W karcie zapisano śmierć zwierzęcia. Sprawdź wpis przed ponownym przyjęciem."
                        .into(),
                ));
            }
            let past = stays::table
                .filter(stays::animal_id.eq(existing))
                .select(stays::ended_on)
                .load::<Option<String>>(c)?;
            for end in past {
                match end {
                    None => return Err(WriteError("Zwierzę ma już otwarty pobyt.".into())),
                    Some(end) if end > data.admitted_on => {
                        return Err(WriteError(
                            "Data przyjęcia poprzedza koniec wcześniejszego pobytu.".into(),
                        ))
                    }
                    _ => (),
                }
            }
            existing.clone()
        } else {
            let kind = data.species.as_deref().unwrap_or("");
            let species_name = match kind {
                "dog" | "cat" => None,
                "other" => {
                    let name = clean(data.species_name.as_deref())
                        .ok_or_else(|| WriteError("Wpisz nazwę gatunku.".into()))?;
                    if ["pies", "kot"].contains(&name.to_lowercase().as_str()) {
                        return Err(WriteError("Wybierz ten gatunek z listy.".into()));
                    }
                    Some(name)
                }
                _ => return Err(WriteError("Wybierz gatunek.".into())),
            };
            let id = Uuid::new_v4().to_string();
            let number = assign_number(c, data.registry_number.as_deref(), data.generate_number)?;
            diesel::insert_into(animals::table)
                .values((
                    animals::id.eq(&id),
                    animals::species.eq(kind),
                    animals::species_name.eq(species_name),
                    animals::registry_number.eq(number.as_deref()),
                    animals::name.eq(clean(data.name.as_deref())),
                    animals::chip.eq(clean(data.chip.as_deref())),
                ))
                .execute(c)?;
            id
        };
        let stay_id = Uuid::new_v4().to_string();
        let handover = data.handover.values();
        diesel::insert_into(stays::table)
            .values((
                stays::id.eq(&stay_id),
                stays::animal_id.eq(&animal_id),
                stays::request_id.eq(&data.request_id),
                stays::admitted_on.eq(&data.admitted_on),
                stays::condition.eq(clean(data.condition.as_deref())),
                stays::housing.eq(clean(data.housing.as_deref())),
                stays::sender_name.eq(handover.sender_name),
                stays::sender_location.eq(handover.sender_location),
                stays::sender_address.eq(handover.sender_address),
                stays::sender_kind.eq(handover.sender_kind),
                stays::arrival_note.eq(handover.arrival_note),
                data.handover.origin(),
                stays::municipality.eq(clean(data.municipality.as_deref())),
            ))
            .execute(c)?;
        if let Some(description) = data.description {
            if data.animal_id.is_some() {
                return Err(WriteError(
                    "Opis istniejącego zwierzęcia można zmienić w jego karcie.".into(),
                ));
            }
            crate::description::write(c, &animal_id, description, 0).map_err(WriteError)?;
        }
        Ok(Receipt { animal_id, stay_id })
    })
    .map_err(|e| e.0)
}

fn rows(c: &mut SqliteConnection, id: Option<&str>) -> Result<Vec<AnimalRow>> {
    const LATEST_STAY: &str = "stays.id = (
        SELECT s.id FROM stays s WHERE s.animal_id = animals.id
        ORDER BY (s.ended_on IS NULL) DESC, s.admitted_on DESC, s.recorded_at DESC, s.id DESC
        LIMIT 1)";
    let mut query = animals::table
        .inner_join(stays::table)
        .left_join(photos::table)
        .filter(diesel::dsl::sql::<Bool>(LATEST_STAY))
        .select((
            animals::id,
            animals::species,
            animals::species_name,
            animals::name,
            animals::registry_number,
            animals::chip,
            stays::id,
            stays::ended_on,
            photos::animal_id.nullable(),
            crate::stay_exit::recorded_death(),
            crate::foster::in_foster_care(),
        ))
        .order((
            stays::admitted_on.desc(),
            stays::recorded_at.desc(),
            animals::id,
        ))
        .into_boxed();
    if let Some(id) = id {
        query = query.filter(animals::id.eq(id));
    }
    #[derive(Queryable)]
    struct ListedAnimal {
        animal_id: String,
        species: String,
        custom_name: Option<String>,
        name: Option<String>,
        registry_number: Option<String>,
        chip: Option<String>,
        stay_id: String,
        ended_on: Option<String>,
        photo_owner: Option<String>,
        recorded_death: bool,
        in_foster_care: bool,
    }
    let records = query
        .load::<ListedAnimal>(c)
        .map_err(|_| "Nie udało się odczytać kartoteki.")?;
    Ok(records
        .into_iter()
        .map(|row| {
            let species_label = match row.species.as_str() {
                "dog" => "Pies".into(),
                "cat" => "Kot".into(),
                _ => row.custom_name.unwrap_or_default(),
            };
            let missing_photo = row.photo_owner.is_none().then(|| Reminder {
                label: "Dodaj zdjęcie",
                source: crate::gaps::admission_source(&row.species, "pkt 7"),
                animal_id: row.animal_id.clone(),
                stay_id: row.stay_id.clone(),
            });
            AnimalRow {
                animal_id: row.animal_id,
                species: row.species,
                species_label,
                name: row.name,
                registry_number: row.registry_number,
                chip: row.chip,
                current_stay_id: row.ended_on.is_none().then_some(row.stay_id),
                recorded_death: row.recorded_death,
                in_foster_care: row.in_foster_care,
                missing_photo,
            }
        })
        .collect())
}

pub fn list(c: &mut SqliteConnection, query: &str) -> Result<Vec<AnimalRow>> {
    let needle = query.trim().to_lowercase();
    Ok(rows(c, None)?
        .into_iter()
        .filter(|r| {
            needle.is_empty()
                || [
                    r.registry_number.as_deref(),
                    r.chip.as_deref(),
                    r.name.as_deref(),
                    Some(&r.species_label),
                ]
                .into_iter()
                .flatten()
                .any(|v| v.to_lowercase().contains(&needle))
        })
        .collect())
}
pub fn card(c: &mut SqliteConnection, id: &str) -> Result<AnimalCard> {
    use base64::Engine;
    let animal = rows(c, Some(id))?
        .pop()
        .ok_or("Nie znaleziono zwierzęcia.")?;
    let visits = stays::table
        .filter(stays::animal_id.eq(id))
        .order((
            stays::admitted_on.desc(),
            stays::ended_on.is_null().desc(),
            stays::recorded_at.desc(),
            diesel::dsl::sql::<diesel::sql_types::BigInt>("stays.rowid").desc(),
        ))
        .select(Stay::as_select())
        .load(c)
        .map_err(|_| "Nie udało się odczytać pobytów.")?;
    let preview = photos::table
        .find(id)
        .select(photos::preview)
        .first::<Vec<u8>>(c)
        .optional()
        .map_err(|_| "Nie udało się odczytać zdjęcia.")?;
    let description = crate::description::read(c, id)?;
    let birth = description
        .as_ref()
        .and_then(|r| r.description.born_on.as_deref());
    let vaccinations = crate::vaccination::for_card(
        c,
        id,
        &animal.species,
        birth,
        animal.current_stay_id.is_some(),
    )?;
    Ok(AnimalCard {
        animal,
        vaccinations,
        stays: visits,
        duties: crate::care_duties::for_card(c, id)?,
        exits: crate::stay_exit::for_card(c, id)?,
        foster_placements: crate::foster::for_card(c, id)?,
        health: crate::health::for_card(c, id)?,
        clinical: crate::clinical::for_card(c, id)?,
        description,
        photo_preview: preview.map(|p| {
            format!(
                "data:image/jpeg;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(p)
            )
        }),
    })
}
