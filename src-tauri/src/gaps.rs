use crate::{
    db::Result,
    schema::{animals, photos, stays},
    worklist::Item,
};
use diesel::prelude::*;

#[derive(Queryable)]
struct AdmissionRecord {
    animal_id: String,
    species: String,
    name: Option<String>,
    number: Option<String>,
    photo_owner: Option<String>,
    stay_id: String,
    admitted_on: String,
    condition: Option<String>,
    housing: Option<String>,
    sender_kind: Option<String>,
    sender_name: Option<String>,
    sender_location: Option<String>,
    sender_address: Option<String>,
    retired_sender: bool,
    origin_establishment: bool,
    origin_place: Option<String>,
    origin_number: Option<String>,
}

pub(crate) fn admission_source(species: &str, provision: &str) -> String {
    match species {
        "dog" | "cat" => format!(
            "Rozporządzenie MRiRW z 7 lutego 2026 r., § 11 {provision} (Dz.U. 2026 poz. 154)"
        ),
        _ => "Dane ewidencyjne schroniska".into(),
    }
}

fn missing(value: &Option<String>) -> bool {
    value.as_deref().is_none_or(|s| s.trim().is_empty())
}

impl AdmissionRecord {
    fn gap(&self, target: &str, label: &str, provision: &str) -> Item {
        self.item(target, label, admission_source(&self.species, provision))
    }

    fn item(&self, field: &str, label: &str, source: String) -> Item {
        Item {
            animal_id: self.animal_id.clone(),
            stay_id: self.stay_id.clone(),
            admitted_on: self.admitted_on.clone(),
            target: match field {
                "name" | "registryNumber" => "identity",
                "originPlace" | "originNumber" => "handover",
                section => section,
            }
            .into(),
            field: Some(field.into()),
            label: label.into(),
            source,
            kind: "gap".into(),
            year: None,
            due_on: None,
        }
    }

    fn handover_gap(&self) -> Option<&'static str> {
        if self.retired_sender {
            return None;
        }
        match self.sender_kind.as_deref() {
            None if !missing(&self.sender_name)
                || !missing(&self.sender_address)
                || !missing(&self.sender_location) =>
            {
                Some("Ustal rodzaj przekazującego ze starszej karty")
            }
            None | Some("unknown") => Some("Ustal dane przekazującego"),
            Some(_) if missing(&self.sender_name) => Some("Uzupełnij dane przekazującego"),
            Some("organization" | "shelter") if missing(&self.sender_location) => {
                Some("Uzupełnij siedzibę przekazującego")
            }
            Some(_) if missing(&self.sender_address) => Some("Uzupełnij adres przekazującego"),
            _ => None,
        }
    }
}

pub fn items(c: &mut SqliteConnection) -> Result<Vec<Item>> {
    items_on(c, chrono::Local::now().date_naive())
}

pub(crate) fn items_on(c: &mut SqliteConnection, today: chrono::NaiveDate) -> Result<Vec<Item>> {
    let records = animals::table
        .inner_join(stays::table)
        .left_join(photos::table)
        .select((
            animals::id,
            animals::species,
            animals::name,
            animals::registry_number,
            photos::animal_id.nullable(),
            stays::id,
            stays::admitted_on,
            stays::condition,
            crate::housing::current_place(),
            stays::sender_kind,
            stays::sender_name,
            stays::sender_location,
            stays::sender_address,
            crate::retention::sender_retired(),
            stays::origin_establishment,
            stays::origin_place,
            stays::origin_number,
        ))
        .order((
            animals::id,
            stays::ended_on.is_null().desc(),
            stays::admitted_on.desc(),
            stays::recorded_at.desc(),
            stays::id.desc(),
        ))
        .load::<AdmissionRecord>(c)
        .map_err(|_| "Nie udało się odczytać braków w dokumentacji przyjęć.")?;
    let mut result = Vec::new();
    let mut previous_animal = None;
    for record in &records {
        if previous_animal != Some(&record.animal_id) {
            if missing(&record.name) {
                result.push(record.gap("name", "Uzupełnij imię", "pkt 1 lit. b"));
            }
            if missing(&record.number) {
                result.push(record.gap(
                    "registryNumber",
                    "Uzupełnij numer ewidencyjny",
                    "pkt 1 lit. i",
                ));
            }
            if record.photo_owner.is_none() {
                result.push(record.gap("photo", "Dodaj zdjęcie", "pkt 7"));
            }
            previous_animal = Some(&record.animal_id);
        }
        if missing(&record.condition) {
            result.push(record.gap("condition", "Uzupełnij kondycję przy przyjęciu", "pkt 2"));
        }
        if missing(&record.housing) {
            result.push(record.gap("housing", "Uzupełnij miejsce pobytu", "pkt 8"));
        }
        if let Some(label) = record.handover_gap() {
            result.push(record.gap("handover", label, "pkt 3"));
        }
        if record.origin_establishment {
            if missing(&record.origin_place) {
                result.push(record.item(
                    "originPlace",
                    "Uzupełnij miejsce pochodzenia zwierzęcia z innego zakładu",
                    "Rozporządzenie (UE) 2016/429, art. 102 ust. 1 lit. b".into(),
                ));
            }
            if missing(&record.origin_number) {
                result.push(record.item(
                    "originNumber",
                    "Uzupełnij numer zakładu pochodzenia",
                    "Rozporządzenie (UE) 2019/2035, art. 22 lit. b".into(),
                ));
            }
        }
    }
    result.extend(crate::housing::missing_periods(c, today)?);
    Ok(result)
}

pub fn save_detail(
    c: &mut SqliteConnection,
    stay_id: &str,
    field: &str,
    value: &str,
) -> Result<()> {
    if field == "admittedOn" {
        return crate::care::correct_admission_date(c, stay_id, value);
    }
    let value = value.trim();
    if field != "municipality" && value.is_empty() {
        return Err("Wpisz wartość przed zapisaniem.".into());
    }
    let update = diesel::update(stays::table.find(stay_id));
    let changed = match field {
        "condition" => update.set(stays::condition.eq(value)).execute(c),
        "housing" => update.set(stays::housing.eq(value)).execute(c),
        "municipality" => update
            .set(stays::municipality.eq((!value.is_empty()).then_some(value)))
            .execute(c),
        _ => return Err("Nieznane pole pobytu.".into()),
    }
    .map_err(|_| "Nie udało się zapisać danych pobytu.")?;
    if changed == 0 {
        return Err("Nie znaleziono pobytu.".into());
    }
    Ok(())
}
