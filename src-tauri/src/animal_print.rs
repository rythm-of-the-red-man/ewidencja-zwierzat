use crate::{admission, care, db::Result, desktop::Database, housing, issuer};
use diesel::{Connection, SqliteConnection};
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Visit {
    pub stay_id: String,
    pub care: care::Care,
    pub housing: housing::HousingTimeline,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrintData {
    pub card: admission::AnimalCard,
    pub issuer: issuer::Issuer,
    pub printed_on: String,
    pub visits: Vec<Visit>,
}

pub fn read(c: &mut SqliteConnection, id: &str) -> Result<PrintData> {
    c.transaction::<_, diesel::result::Error, _>(|c| Ok(snapshot(c, id)))
        .map_err(|_| "Nie udało się odczytać spójnej wersji dokumentacji.")?
}

fn snapshot(c: &mut SqliteConnection, id: &str) -> Result<PrintData> {
    let card = admission::card(c, id)?;
    let mut visits = Vec::with_capacity(card.stays.len());
    for stay in card.stays.iter().rev() {
        visits.push(Visit {
            stay_id: stay.id.clone(),
            care: care::read(c, &stay.id)?,
            housing: housing::read(c, &stay.id)?,
        });
    }
    Ok(PrintData {
        card,
        visits,
        issuer: issuer::read(c)?,
        printed_on: chrono::Local::now().date_naive().to_string(),
    })
}

#[tauri::command]
pub(crate) fn get_animal_print_data(
    database: tauri::State<Database>,
    animal_id: String,
) -> Result<PrintData> {
    database.with(|c| read(c, &animal_id))
}
