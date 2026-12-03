use crate::{db::Result, desktop::Database, schema::discharge_issuer as issuer};
use diesel::prelude::*;
use serde::Serialize;

#[derive(Debug, Serialize, Selectable, Queryable)]
#[diesel(table_name = issuer)]
pub struct Issuer {
    pub name: String,
    pub details: String,
    pub revision: i32,
}

pub fn read(c: &mut SqliteConnection) -> Result<Issuer> {
    issuer::table
        .find(1)
        .select(Issuer::as_select())
        .first(c)
        .map_err(|_| "Nie udało się odczytać danych wydającego.".into())
}

pub fn save(
    c: &mut SqliteConnection,
    name: &str,
    details: &str,
    expected_revision: i32,
) -> Result<Issuer> {
    let name = name.trim();
    let details = details.trim();
    if name.is_empty() && !details.is_empty() {
        return Err("Podaj nazwę podmiotu wydającego.".into());
    }
    if name.chars().count() > 250 || details.chars().count() > 2000 {
        return Err("Nazwa może mieć do 250 znaków, a pozostałe dane do 2000 znaków.".into());
    }
    let affected = diesel::update(
        issuer::table.filter(issuer::id.eq(1).and(issuer::revision.eq(expected_revision))),
    )
    .set((
        issuer::name.eq(name),
        issuer::details.eq(details),
        issuer::revision.eq(issuer::revision + 1),
    ))
    .execute(c)
    .map_err(|_| "Nie udało się zapisać danych wydającego.")?;
    let current = read(c)?;
    if affected == 0 && (current.name != name || current.details != details) {
        return Err("Dane zmieniły się podczas edycji. Otwórz ponownie ustawienia.".into());
    }
    Ok(current)
}

#[tauri::command]
pub(crate) fn get_discharge_issuer(database: tauri::State<Database>) -> Result<Issuer> {
    database.with(read)
}

#[tauri::command]
pub(crate) fn save_discharge_issuer(
    database: tauri::State<Database>,
    name: String,
    details: String,
    expected_revision: i32,
) -> Result<Issuer> {
    database.with(|c| save(c, &name, &details, expected_revision))
}
