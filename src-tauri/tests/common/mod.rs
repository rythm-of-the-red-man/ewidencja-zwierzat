#![allow(dead_code)]
use ewidencja::admission::Admission;

pub fn intake(kind: &str, number: &str) -> Admission {
    serde_json::from_value(serde_json::json!({
        "requestId": uuid::Uuid::new_v4().to_string(), "species": kind, "speciesName": if kind == "other" {Some(" królik ")} else {None},
        "registryNumber": number, "admittedOn": "2024-11-29", "municipality": "Gmina A",
        "senderName": "Straż miejska", "senderLocation": "Miasto", "senderAddress": "Rynek 1"
    })).unwrap()
}

// Seed the admission using columns available in older schema fixtures.
pub fn archived_cat(c: &mut diesel::SqliteConnection, number: &str) -> String {
    use diesel::{prelude::*, sql_types::Text};
    let animal = uuid::Uuid::new_v4().to_string();
    let stay = uuid::Uuid::new_v4().to_string();
    diesel::sql_query("INSERT INTO animals(id,species,registry_number) VALUES(?,'cat',?)")
        .bind::<Text, _>(&animal)
        .bind::<Text, _>(number)
        .execute(c)
        .unwrap();
    diesel::sql_query(
        "INSERT INTO stays(id,animal_id,request_id,admitted_on) VALUES(?,?,?,'2024-11-29')",
    )
    .bind::<Text, _>(&stay)
    .bind::<Text, _>(&animal)
    .bind::<Text, _>(uuid::Uuid::new_v4().to_string())
    .execute(c)
    .unwrap();
    stay
}

// Seed a release in the archived schema used by migration tests.
pub fn archived_release(c: &mut diesel::SqliteConnection, stay: &str, day: &str) {
    use diesel::{prelude::*, sql_types::Text};
    diesel::sql_query(
        "INSERT INTO stay_exits(stay_id, revision, ended_on, reason) VALUES(?, 1, ?, 'release')",
    )
    .bind::<Text, _>(stay)
    .bind::<Text, _>(day)
    .execute(c)
    .unwrap();
    diesel::sql_query("UPDATE stays SET ended_on=? WHERE id=?")
        .bind::<Text, _>(day)
        .bind::<Text, _>(stay)
        .execute(c)
        .unwrap();
}
