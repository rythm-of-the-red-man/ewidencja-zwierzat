mod common;
use chrono::NaiveDate;
use diesel::SqliteConnection;
use ewidencja::{
    admission::{admit, card},
    db,
    vaccination::{self, Input},
    worklist,
};
use serde_json::json;
use tempfile::tempdir;
fn day(s: &str) -> NaiveDate {
    s.parse().unwrap()
}
fn entry(kind: &str, on: &str, diseases: &[&str], due: Option<&str>) -> Input {
    serde_json::from_value(
        json!({"id": uuid::Uuid::new_v4().to_string(), "revision":0,"kind":kind,
    "on":on,"diseases":diseases,"dueOn":due,"stayId":null,"note":null}),
    )
    .unwrap()
}
fn tasks(c: &mut SqliteConnection, on: &str) -> Vec<worklist::Item> {
    worklist::list(c, day(on))
        .unwrap()
        .into_iter()
        .filter(|x| x.target == "vaccination")
        .collect()
}
#[test]
fn unknown_history_is_a_gap_and_prior_rabies_survives_readmission() {
    use diesel::prelude::*;
    let d = tempdir().unwrap();
    let c = &mut db::open(d.path()).unwrap();
    let r = admit(c, common::intake("dog", "D")).unwrap();
    assert!(tasks(c, "2026-03-19")
        .iter()
        .any(|t| t.field.as_deref() == Some("rabies") && t.kind == "gap" && t.due_on.is_none()));
    let mut shot = entry("given", "2025-03-26", &["rabies"], None);
    vaccination::save(c, &r.animal_id, shot.clone()).unwrap();
    vaccination::save(c, &r.animal_id, shot.clone()).unwrap();
    assert_eq!(card(c, &r.animal_id).unwrap().vaccinations.entries.len(), 1);
    use ewidencja::schema::stays;
    diesel::update(stays::table.find(&r.stay_id))
        .set(stays::ended_on.eq("2026-03-18"))
        .execute(c)
        .unwrap();
    assert!(tasks(c, "2026-03-19").is_empty());
    let mut ret = common::intake("dog", "");
    ret.animal_id = Some(r.animal_id.clone());
    ret.admitted_on = "2026-03-19".into();
    let r2 = admit(c, ret).unwrap();
    assert!(tasks(c, "2026-03-19")
        .iter()
        .any(|i| i.stay_id == r2.stay_id
            && i.kind == "upcoming"
            && i.due_on.as_deref() == Some("2026-03-26")));
    assert!(tasks(c, "2026-03-27").iter().any(|i| i.kind == "overdue"));
    shot.revision = 1;
    shot.on = "2025-03-28".into();
    vaccination::save(c, &r.animal_id, shot.clone()).unwrap();
    shot.revision = 0;
    shot.on = "2025-03-27".into();
    assert!(vaccination::save(c, &r.animal_id, shot).is_err());
}
#[test]
fn dog_first_dose_requires_confirmed_history_and_exact_birth() {
    let d = tempdir().unwrap();
    let c = &mut db::open(d.path()).unwrap();
    let mut input = common::intake("dog", "D");
    input.admitted_on = "2026-03-20".into();
    input.description = serde_json::from_value(json!({"bornOn":"2026-01-31"})).unwrap();
    let r = admit(c, input).unwrap();
    assert!(!tasks(c, "2026-05-30").iter().any(|t| t.due_on.is_some()));
    vaccination::save(
        c,
        &r.animal_id,
        entry("first", "2026-03-20", &["rabies"], None),
    )
    .unwrap();
    let rows = tasks(c, "2026-05-30");
    assert!(rows
        .iter()
        .any(|t| t.kind == "upcoming" && t.due_on.as_deref() == Some("2026-05-30")));
}
#[test]
fn cat_has_no_deadline_from_intake_and_combined_dose_supersedes_plan() {
    let d = tempdir().unwrap();
    let c = &mut db::open(d.path()).unwrap();
    let r = admit(c, common::intake("cat", "K")).unwrap();
    vaccination::save(
        c,
        &r.animal_id,
        entry("first", "2026-03-19", &["rabies"], None),
    )
    .unwrap();
    assert!(tasks(c, "2026-03-20").iter().all(|t| t.due_on.is_none()));
    let diseases = ["calicivirus", "panleukopenia", "herpesvirus"];
    vaccination::save(
        c,
        &r.animal_id,
        entry("plan", "2026-03-20", &diseases, Some("2026-03-25")),
    )
    .unwrap();
    assert!(tasks(c, "2026-03-21")
        .iter()
        .any(|t| t.due_on.as_deref() == Some("2026-03-25")));
    vaccination::save(
        c,
        &r.animal_id,
        entry("given", "2026-03-25", &diseases, Some("2027-01-07")),
    )
    .unwrap();
    assert!(!tasks(c, "2026-03-26").iter().any(|t| t.due_on.is_some()));
    assert!(tasks(c, "2027-01-02")
        .iter()
        .any(|t| t.due_on.as_deref() == Some("2027-01-07")));
    assert!(vaccination::save(
        c,
        &r.animal_id,
        entry("given", "2026-03-25", &["distemper"], None)
    )
    .is_err());
}
#[test]
fn historical_dose_is_independent_of_stay_and_in_stay_events_constrain_dates() {
    use ewidencja::{description, gaps, stay_exit};
    let d = tempdir().unwrap();
    let c = &mut db::open(d.path()).unwrap();
    let mut intake = common::intake("cat", "K");
    intake.admitted_on = "2026-03-19".into();
    let r = admit(c, intake).unwrap();
    let id = &r.animal_id;
    let previous = entry("given", "2025-03-26", &["rabies"], None);
    vaccination::save(c, id, previous).unwrap();
    assert!(tasks(c, "2026-03-20")
        .iter()
        .any(|t| t.due_on.as_deref() == Some("2026-03-26")));
    let mut visit = entry("given", "2026-03-21", &["rabies"], Some("2027-03-21"));
    visit.stay_id = Some(r.stay_id.clone());
    vaccination::save(c, id, visit).unwrap();
    let rows = tasks(c, "2027-03-20");
    assert_eq!(
        rows.iter()
            .filter(|t| t.due_on.as_deref() == Some("2027-03-21"))
            .count(),
        1
    );
    assert!(gaps::save_detail(c, &r.stay_id, "admittedOn", "2026-03-22").is_err());
    let exit = serde_json::from_value(json!({"reason":"release","endedOn":"2026-03-20"})).unwrap();
    assert!(stay_exit::save(c, &r.stay_id, exit, 0).is_err());
    let born = serde_json::from_value(json!({"bornOn":"2026-03-18"})).unwrap();
    assert!(description::save(c, id, born, 0).is_err());
    assert!(vaccination::save(c, id, entry("first", "2026-03-23", &["rabies"], None)).is_err());
}
#[test]
fn optional_species_and_leap_dates() {
    let d = tempdir().unwrap();
    let c = &mut db::open(d.path()).unwrap();
    let r = admit(c, common::intake("other", "P")).unwrap();
    let mut shot = entry("given", "2026-03-20", &["custom"], None);
    shot.note = Some("Wpis z dokumentu ptaka".into());
    vaccination::save(c, &r.animal_id, shot).unwrap();
    assert!(card(c, &r.animal_id)
        .unwrap()
        .vaccinations
        .schedule
        .is_empty());
    assert!(tasks(c, "2026-03-20").is_empty());
    let r = admit(c, common::intake("cat", "C")).unwrap();
    vaccination::save(
        c,
        &r.animal_id,
        entry("given", "2024-02-29", &["rabies"], None),
    )
    .unwrap();
    assert!(tasks(c, "2026-03-20")
        .iter()
        .any(|t| t.due_on.as_deref() == Some("2025-02-28")));
}
#[test]
fn unknown_or_estimated_age_never_creates_a_first_rabies_date() {
    let d = tempdir().unwrap();
    let c = &mut db::open(d.path()).unwrap();
    let mut dog = common::intake("dog", "P");
    dog.description = serde_json::from_value(json!({"estimatedAge":"około 4 miesięcy"})).unwrap();
    let r = admit(c, dog).unwrap();
    vaccination::save(
        c,
        &r.animal_id,
        entry("first", "2026-03-19", &["rabies"], None),
    )
    .unwrap();
    assert!(tasks(c, "2026-04-04").iter().all(|t| t.due_on.is_none()));
    vaccination::save(
        c,
        &r.animal_id,
        entry("unknown", "2026-03-21", &["rabies"], None),
    )
    .unwrap();
    vaccination::save(
        c,
        &r.animal_id,
        entry("plan", "2026-03-22", &["rabies"], Some("2026-04-05")),
    )
    .unwrap();
    assert!(tasks(c, "2026-04-04")
        .iter()
        .any(|t| t.due_on.as_deref() == Some("2026-04-05") && t.source.contains("lekarza")));
}
#[test]
fn corrections_and_backfilled_same_day_orders_do_not_reopen_completed_plan() {
    let d = tempdir().unwrap();
    let c = &mut db::open(d.path()).unwrap();
    let r = admit(c, common::intake("cat", "C")).unwrap();
    let disease = ["calicivirus"];
    let id = &r.animal_id;
    vaccination::save(c, id, entry("given", "2026-03-25", &disease, None)).unwrap();
    vaccination::save(
        c,
        id,
        entry("plan", "2026-03-25", &disease, Some("2026-03-25")),
    )
    .unwrap();
    assert!(!tasks(c, "2026-03-26").iter().any(|t| t.due_on.is_some()));
    vaccination::save(
        c,
        id,
        entry("plan", "2026-03-25", &disease, Some("2026-04-03")),
    )
    .unwrap();
    assert!(tasks(c, "2026-03-27")
        .iter()
        .any(|t| t.due_on.as_deref() == Some("2026-04-03")));
}
#[test]
fn upgrade_from_060_preserves_profile_and_leaves_vaccination_history_unknown() {
    use diesel::{connection::SimpleConnection, prelude::*};
    use diesel_migrations::{embed_migrations, EmbeddedMigrations, MigrationHarness};
    const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");
    let d = tempdir().unwrap();
    let path = d.path().join(db::FILENAME);
    let mut old = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
    for _ in 0..12 {
        old.run_next_migration(MIGRATIONS).unwrap();
    }
    old.batch_execute("INSERT INTO animals(id,species,name) VALUES ('f','cat','Figa');
       INSERT INTO stays(id,animal_id,admitted_on,request_id) VALUES('s','f','2026-03-19','r');
       INSERT INTO animal_descriptions(animal_id,revision,estimated_age) VALUES('f',1,'około roku');").unwrap();
    drop(old);
    let c = &mut db::open(d.path()).unwrap();
    let card = card(c, "f").unwrap();
    assert_eq!(
        card.description
            .unwrap()
            .description
            .estimated_age
            .as_deref(),
        Some("około roku")
    );
    assert!(card.vaccinations.entries.is_empty());
    assert!(tasks(c, "2026-03-21")
        .iter()
        .all(|t| t.kind == "gap" && t.due_on.is_none()));
}
#[test]
fn dose_before_three_months_is_kept_for_review_and_different_vet_date_cannot_extend_statutory_date()
{
    let dir = tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let mut intake = common::intake("dog", "T");
    intake.admitted_on = "2026-03-19".into();
    intake.description = serde_json::from_value(json!({"bornOn":"2026-01-01"})).unwrap();
    let dog = admit(c, intake).unwrap();
    vaccination::save(
        c,
        &dog.animal_id,
        entry("given", "2026-03-15", &["rabies"], None),
    )
    .unwrap();
    let card = card(c, &dog.animal_id).unwrap();
    assert_eq!(card.vaccinations.entries.len(), 1);
    assert!(card
        .vaccinations
        .schedule
        .iter()
        .any(|r| r.diseases == ["rabies"] && r.due_on.is_none()));
    vaccination::save(
        c,
        &dog.animal_id,
        entry("given", "2026-04-04", &["rabies"], Some("2027-05-04")),
    )
    .unwrap();
    assert!(tasks(c, "2027-04-05")
        .iter()
        .any(|t| t.kind == "overdue" && t.due_on.as_deref() == Some("2027-04-04")));
    assert!(tasks(c, "2027-05-01")
        .iter()
        .any(|t| t.kind == "upcoming" && t.due_on.as_deref() == Some("2027-05-04")));
}
