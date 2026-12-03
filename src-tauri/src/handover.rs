use crate::{db::Result, schema::stays};
use diesel::prelude::*;
use serde::Deserialize;

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum SenderKind {
    Person,
    Organization,
    Shelter,
    Unknown,
}
impl SenderKind {
    fn code(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Organization => "organization",
            Self::Shelter => "shelter",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Handover {
    pub sender_kind: Option<SenderKind>,
    pub sender_name: Option<String>,
    pub sender_location: Option<String>,
    pub sender_address: Option<String>,
    pub arrival_note: Option<String>,
    pub origin_establishment: Option<bool>,
    pub origin_place: Option<String>,
    pub origin_number: Option<String>,
}

#[derive(AsChangeset)]
#[diesel(table_name=stays, treat_none_as_null=true)]
pub(crate) struct HandoverValues<'a> {
    pub sender_kind: Option<&'a str>,
    pub sender_name: Option<&'a str>,
    pub sender_location: Option<&'a str>,
    pub sender_address: Option<&'a str>,
    pub arrival_note: Option<&'a str>,
}

#[derive(AsChangeset, Insertable)]
#[diesel(table_name=stays, treat_none_as_null=true, treat_none_as_default_value=false)]
pub(crate) struct OriginValues<'a> {
    origin_establishment: bool,
    origin_place: Option<&'a str>,
    origin_number: Option<&'a str>,
}

fn text(s: &Option<String>) -> Option<&str> {
    s.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

impl Handover {
    pub(crate) fn origin(&self) -> OriginValues<'_> {
        let declared = self.origin_establishment.unwrap_or_default();
        OriginValues {
            origin_establishment: declared,
            origin_place: if declared {
                text(&self.origin_place)
            } else {
                None
            },
            origin_number: if declared {
                text(&self.origin_number)
            } else {
                None
            },
        }
    }

    pub(crate) fn values(&self) -> HandoverValues<'_> {
        let unknown = self.sender_kind == Some(SenderKind::Unknown);
        let person = self.sender_kind == Some(SenderKind::Person);
        HandoverValues {
            sender_kind: self.sender_kind.map(SenderKind::code),
            sender_name: if unknown {
                None
            } else {
                text(&self.sender_name)
            },
            sender_location: if unknown || person {
                None
            } else {
                text(&self.sender_location)
            },
            sender_address: if unknown {
                None
            } else {
                text(&self.sender_address)
            },
            arrival_note: text(&self.arrival_note),
        }
    }
}
pub fn save_handover(c: &mut SqliteConnection, stay_id: &str, data: Handover) -> Result<()> {
    // Older callers edit the sender without supplying an origin declaration.
    let origin = data.origin_establishment.map(|_| data.origin());
    let values = data.values();
    if values.sender_name.is_some()
        || values.sender_location.is_some()
        || values.sender_address.is_some()
        || values.arrival_note.is_some()
    {
        crate::retention::ensure_active(c, stay_id, crate::retention::Category::Sender)?;
    }
    let changed = diesel::update(stays::table.find(stay_id))
        .set((values, origin))
        .execute(c)
        .map_err(|_| "Nie udało się zapisać danych przekazania.")?;
    if changed == 0 {
        return Err("Nie znaleziono pobytu.".into());
    }
    Ok(())
}
