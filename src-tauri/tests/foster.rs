mod common;
use diesel::SqliteConnection;
use ewidencja::{
    admission::{admit, card, list, Receipt},
    care, db, foster, gaps, stay_exit, vaccination, worklist,
};
use serde_json::{json, Value};

fn placement(start: &str, returned: Option<&str>) -> foster::Input {
    serde_json::from_value(json!({
        "id": uuid::Uuid::new_v4().to_string(), "revision": 0,
        "startedOn": start, "returnedOn": returned,
        "caregiverName": " Maria ", "caregiverSurname": "Nowak", "caregiverAddress": "Poznań, ul. Krótka 2"
    })).unwrap()
}

fn tasks(c: &mut SqliteConnection, day: &str) -> Value {
    serde_json::to_value(worklist::list(c, day.parse().unwrap()).unwrap()).unwrap()
}

fn close(c: &mut SqliteConnection, stay: &str, day: &str, revision: i32) -> db::Result<()> {
    let exit = serde_json::from_value(json!({"endedOn":day, "reason":"missing"})).unwrap();
    stay_exit::save(c, stay, exit, revision)
}

fn check_care(
    c: &mut SqliteConnection,
    dog: &Receipt,
    before: &Value,
    before_tasks: &Value,
    away: bool,
) {
    let visit = card(c, &dog.animal_id).unwrap();
    assert_eq!(visit.stays.len(), 1);
    assert_eq!(visit.stays[0].id, dog.stay_id);
    assert!(visit.stays[0].ended_on.is_none());
    assert_eq!(visit.animal.current_stay_id.as_ref(), Some(&dog.stay_id));
    assert_eq!(list(c, "P-1").unwrap()[0].in_foster_care, away);
    assert_eq!(visit.animal.in_foster_care, away);
    assert_eq!(
        serde_json::to_value(care::read(c, &dog.stay_id).unwrap()).unwrap(),
        *before
    );
    assert_eq!(tasks(c, "2026-05-13"), *before_tasks);
    assert!(visit.exits.is_empty());
}

#[test]
fn placement_and_return_keep_twelve_elapsed_days_of_quarantine_and_upcoming_vaccination() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let mut intake = common::intake("dog", "P-1");
    intake.admitted_on = "2026-05-01".into();
    let dog = admit(&mut c, intake).unwrap();
    let mut care = care::read(&mut c, &dog.stay_id).unwrap().input;
    care.chip_status = Some("missing".into());
    care.observations.push(care::Observation {
        on: "2026-05-12".into(),
        note: "Pije i je.".into(),
    });
    care::save(&mut c, &dog.stay_id, care).unwrap();
    let plan = serde_json::from_value(json!({
        "id": uuid::Uuid::new_v4().to_string(), "revision":0, "kind":"plan",
        "on":"2026-05-12", "diseases":["distemper"], "dueOn":"2026-05-20","stayId":dog.stay_id
    }))
    .unwrap();
    vaccination::save(&mut c, &dog.animal_id, plan).unwrap();
    let before = serde_json::to_value(care::read(&mut c, &dog.stay_id).unwrap()).unwrap();
    assert_eq!(before["input"]["startedOn"], "2026-05-01");
    assert_eq!(before["input"]["endedOn"], "2026-05-16");
    let before_tasks = tasks(&mut c, "2026-05-13");
    assert!(before_tasks
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["stayId"] == dog.stay_id
            && i["target"] == "vaccination"
            && i["kind"] == "upcoming"
            && i["dueOn"] == "2026-05-20"));
    let overdue = tasks(&mut c, "2026-05-21");
    assert!(overdue
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["target"] == "vaccination"
            && i["dueOn"] == "2026-05-20"
            && i["kind"] == "overdue"));
    let initial = card(&mut c, &dog.animal_id).unwrap();
    assert!(initial.foster_placements.is_empty());
    assert!(!initial.animal.in_foster_care);

    let mut note = placement("2026-05-13", None);
    assert_eq!(foster::save(&mut c, &dog.stay_id, note.clone()).unwrap(), 1);
    assert_eq!(foster::save(&mut c, &dog.stay_id, note.clone()).unwrap(), 1);
    drop(c);
    let mut c = db::open(dir.path()).unwrap();
    check_care(&mut c, &dog, &before, &before_tasks, true);
    let entry = card(&mut c, &dog.animal_id)
        .unwrap()
        .foster_placements
        .pop()
        .unwrap();
    assert_eq!(entry.stay_id, dog.stay_id);
    assert_eq!(entry.input.caregiver_name.as_deref(), Some("Maria"));

    assert_eq!(tasks(&mut c, "2026-05-21"), overdue);
    note.revision = 1;
    note.returned_on = Some("2026-05-22".into());
    assert_eq!(foster::save(&mut c, &dog.stay_id, note.clone()).unwrap(), 2);
    assert_eq!(foster::save(&mut c, &dog.stay_id, note.clone()).unwrap(), 2);
    check_care(&mut c, &dog, &before, &before_tasks, false);
    assert_eq!(
        card(&mut c, &dog.animal_id)
            .unwrap()
            .foster_placements
            .len(),
        1
    );
}

#[test]
fn same_day_handoffs_allow_corrections_and_prevent_overlapping_or_stale_records() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let dog = admit(c, common::intake("dog", "P")).unwrap();
    let stay = &dog.stay_id;
    let mut first = placement("2024-12-01", None);
    foster::save(c, stay, first.clone()).unwrap();
    let second = placement("2024-12-03", None);
    assert!(foster::save(c, stay, second.clone()).is_err());
    first.revision = 1;
    first.returned_on = Some("2024-12-03".into());
    foster::save(c, stay, first.clone()).unwrap();
    foster::save(c, stay, second.clone()).unwrap();
    first.revision = 2;
    first.returned_on = Some("2024-12-04".into());
    assert!(foster::save(c, stay, first.clone()).is_err());
    first.returned_on = Some("2024-12-02".into());
    first.caregiver_surname = Some("Kowalska".into());
    foster::save(c, stay, first.clone()).unwrap();
    first.caregiver_surname = Some("Inna".into());
    assert!(foster::save(c, stay, first.clone()).is_err());
    assert!(gaps::save_detail(c, stay, "admittedOn", "2024-12-02").is_err());
    assert!(close(c, stay, "2024-12-02", 0).is_err());
    close(c, stay, "2024-12-06", 0).unwrap();
    assert!(close(c, stay, "2024-12-02", 1).is_err());
    let mut change = second.clone();
    change.revision = 1;
    change.returned_on = Some("2024-12-07".into());
    assert!(foster::save(c, stay, change.clone()).is_err());
    let archived = card(c, &dog.animal_id).unwrap();
    assert!(!archived.animal.in_foster_care);
    assert_eq!(archived.foster_placements.len(), 2);
    assert_eq!(archived.foster_placements[0].input.id, second.id);
    assert!(archived.foster_placements[0].input.returned_on.is_none());

    let mut intake = common::intake("dog", "");
    intake.animal_id = Some(dog.animal_id.clone());
    intake.admitted_on = "2024-12-07".into();
    let new = admit(c, intake).unwrap();
    change.returned_on = Some("2024-12-05".into());
    foster::save(c, stay, change.clone()).unwrap();
    assert!(close(c, stay, "2024-12-04", 1).is_err());
    assert!(foster::save(c, &new.stay_id, change).is_err());
    let later = card(c, &dog.animal_id).unwrap();
    assert!(!later.animal.in_foster_care);
    assert!(later.foster_placements.iter().all(|p| p.stay_id == *stay));
}

#[test]
fn invalid_person_or_dates_cannot_be_recorded() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let cat = admit(c, common::intake("cat", "K")).unwrap();
    for (start, end) in [
        ("2024-11-28", None),
        ("2024-11-31", None),
        ("2100-01-01", None),
        ("2024-12-02", Some("2024-12-01")),
        ("2024-12-02", Some("2100-01-01")),
    ] {
        assert!(foster::save(c, &cat.stay_id, placement(start, end)).is_err());
    }
    for field in ["caregiverName", "caregiverSurname", "caregiverAddress"] {
        let mut bad = serde_json::to_value(placement("2024-12-01", None)).unwrap();
        bad[field] = json!(" \t ");
        assert!(foster::save(c, &cat.stay_id, serde_json::from_value(bad).unwrap()).is_err());
    }
    assert!(card(c, &cat.animal_id)
        .unwrap()
        .foster_placements
        .is_empty());
}

#[test]
fn withdrawal_clears_the_mistaken_location_and_cannot_reactivate_an_old_form() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let cat = admit(c, common::intake("cat", "K")).unwrap();
    let mut entry = placement("2024-12-01", None);
    assert_eq!(foster::save(c, &cat.stay_id, entry.clone()).unwrap(), 1);
    entry.voided = true;
    assert!(foster::save(c, &cat.stay_id, entry.clone()).is_err());
    entry.revision = 1;
    assert_eq!(foster::save(c, &cat.stay_id, entry.clone()).unwrap(), 2);
    assert_eq!(foster::save(c, &cat.stay_id, entry.clone()).unwrap(), 2);
    let after = card(c, &cat.animal_id).unwrap();
    assert!(after.foster_placements.is_empty());
    assert!(!after.animal.in_foster_care);
    entry.voided = false;
    entry.revision = 2;
    assert!(foster::save(c, &cat.stay_id, entry).is_err());
    close(c, &cat.stay_id, "2024-11-30", 0).unwrap();
}

#[test]
fn concurrent_departures_create_only_one_open_placement() {
    use std::{sync::Barrier, thread};
    let temp = tempfile::tempdir().unwrap();
    let mut first = db::open(temp.path()).unwrap();
    let mut second = db::open(temp.path()).unwrap();
    let cat = admit(&mut first, common::intake("cat", "K")).unwrap();
    let barrier = Barrier::new(2);
    let save = |connection: &mut SqliteConnection| {
        barrier.wait();
        foster::save(connection, &cat.stay_id, placement("2024-12-01", None))
    };
    let writes = thread::scope(|scope| {
        let other_writer = scope.spawn(|| save(&mut second));
        [save(&mut first), other_writer.join().unwrap()]
    });
    assert_eq!(writes.iter().filter(|r| r.is_ok()).count(), 1);
    let status = card(&mut first, &cat.animal_id).unwrap();
    assert!(status.animal.in_foster_care);
    assert_eq!(status.foster_placements.len(), 1);
}

#[test]
fn outing_candidates_show_the_foster_location_on_the_selected_day() {
    use ewidencja::outings;
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let mut intake = common::intake("dog", "S");
    intake.housing = Some("Boks 4".into());
    let dog = admit(c, intake).unwrap();
    let mut note = placement("2024-12-02", Some("2024-12-04"));
    foster::save(c, &dog.stay_id, note.clone()).unwrap();
    let location = |c: &mut SqliteConnection, day: &str| {
        let options = outings::candidates(c, day).unwrap();
        assert_eq!(options.len(), 1);
        assert_eq!(options[0].stay_id, dog.stay_id);
        serde_json::to_value(&options[0]).unwrap()["inFosterCare"].clone()
    };
    assert_eq!(location(c, "2024-12-01"), false);
    assert_eq!(location(c, "2024-12-02"), true);
    assert_eq!(location(c, "2024-12-03"), true);
    assert_eq!(location(c, "2024-12-04"), false);
    note.revision = 1;
    note.returned_on = None;
    foster::save(c, &dog.stay_id, note.clone()).unwrap();
    close(c, &dog.stay_id, "2024-12-05", 0).unwrap();
    assert_eq!(location(c, "2024-12-04"), true);
    assert_eq!(location(c, "2024-12-05"), true);
    assert!(outings::candidates(c, "2024-12-06").unwrap().is_empty());
    note.revision = 2;
    note.voided = true;
    foster::save(c, &dog.stay_id, note).unwrap();
    assert_eq!(location(c, "2024-12-03"), false);
}
