use crate::{care, db::Result, gaps};
use chrono::NaiveDate;
use diesel::SqliteConnection;
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub animal_id: String,
    pub stay_id: String,
    pub admitted_on: String,
    pub target: String,
    pub field: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
    pub label: String,
    pub source: String,
    pub kind: String,
    pub due_on: Option<String>,
}

pub fn list(c: &mut SqliteConnection, today: NaiveDate) -> Result<Vec<Item>> {
    let mut items = gaps::items_on(c, today)?;
    items.extend(care::items(c, today)?);
    items.extend(crate::care_duties::items(c, today)?);
    items.extend(crate::description::items(c, today)?);
    items.extend(crate::health::items(c, today)?);
    items.extend(crate::clinical::items(c, today)?);
    items.extend(crate::vaccination::items(c, today)?);
    items.extend(crate::stay_exit::items(c)?);
    items.extend(crate::discharge::items(c)?);
    items.sort_by(|a, b| {
        (
            &a.due_on,
            &a.admitted_on,
            &a.animal_id,
            &a.stay_id,
            &a.target,
            &a.label,
        )
            .cmp(&(
                &b.due_on,
                &b.admitted_on,
                &b.animal_id,
                &b.stay_id,
                &b.target,
                &b.label,
            ))
    });
    Ok(items)
}
