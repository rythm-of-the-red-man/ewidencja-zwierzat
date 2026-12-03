mod common;
use diesel::connection::SimpleConnection;
use ewidencja::{
    admission::{admit, card},
    care, db,
    stay_exit::{save, ExitInput},
    worklist,
};
use serde_json::json;

fn input(day: &str, reason: &str, party: Option<&str>) -> ExitInput {
    serde_json::from_value(json!({"endedOn":day,"reason":reason,"party":party})).unwrap()
}

#[test]
fn release_return_and_late_address_belong_to_two_distinct_stays() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let old = admit(&mut c, common::intake("dog", "EW-1")).unwrap();
    let day = "2024-12-24".parse().unwrap();
    let mut clinical = care::read(&mut c, &old.stay_id).unwrap().input;
    clinical.chip_status = Some("missing".into());
    care::save(&mut c, &old.stay_id, clinical).unwrap();
    assert!(worklist::list(&mut c, day)
        .unwrap()
        .iter()
        .any(|i| i.kind != "gap"));
    let mut release = input("2024-12-24", "release", Some("person"));
    release.name = Some(" Anna ".into());
    release.surname = Some("Kowalska".into());
    release.location = Some("Hel".into());
    save(&mut c, &old.stay_id, release.clone(), 0).unwrap();
    save(&mut c, &old.stay_id, release.clone(), 0).unwrap();
    let visit = card(&mut c, &old.animal_id).unwrap();
    assert!(visit.animal.current_stay_id.is_none());
    assert_eq!(visit.exits[0].revision, 1);
    let list = worklist::list(&mut c, day).unwrap();
    assert!(list.iter().all(|i| i.kind == "gap"));
    assert!(list.iter().any(|i| i.target == "exit"
        && i.field.as_deref() == Some("address")
        && i.stay_id == old.stay_id));
    let mut back = common::intake("dog", "unused");
    back.animal_id = Some(old.animal_id.clone());
    back.admitted_on = "2024-12-24".into();
    back.municipality = Some("Gmina B".into());
    let new = admit(&mut c, back).unwrap();
    release.address = Some("Długa 2".into());
    save(&mut c, &old.stay_id, release.clone(), 1).unwrap();
    release.address = None;
    assert!(save(&mut c, &old.stay_id, release, 1).is_err());
    assert!(save(
        &mut c,
        &old.stay_id,
        input("2024-12-25", "missing", None),
        2
    )
    .is_err());
    assert!(save(&mut c, &old.stay_id, input("2024-12-24", "death", None), 2).is_err());
    drop(c);
    let mut c = db::open(dir.path()).unwrap();
    let stored = card(&mut c, &old.animal_id).unwrap();
    assert_eq!(stored.stays.len(), 2);
    for (id, municipality) in [(&new.stay_id, "Gmina B"), (&old.stay_id, "Gmina A")] {
        assert_eq!(
            stored
                .stays
                .iter()
                .find(|s| &s.id == id)
                .unwrap()
                .municipality
                .as_deref(),
            Some(municipality)
        );
    }
    assert_eq!(stored.animal.current_stay_id, Some(new.stay_id));
    assert_eq!(stored.exits.len(), 1);
    assert_eq!(stored.exits[0].input.address.as_deref(), Some("Długa 2"));
    assert_eq!(stored.exits[0].revision, 2);
    assert!(worklist::list(&mut c, day)
        .unwrap()
        .iter()
        .all(|i| i.target != "exit"));
}

#[test]
fn death_records_disposal_later_but_prevents_readmission() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let stay = admit(&mut c, common::intake("cat", "K")).unwrap();
    let mut death = input("2024-12-01", "death", None);
    save(&mut c, &stay.stay_id, death.clone(), 0).unwrap();
    assert!(worklist::list(&mut c, "2024-12-01".parse().unwrap())
        .unwrap()
        .iter()
        .any(|i| i.target == "exit" && i.label.contains("zakładu")));
    let mut back = common::intake("cat", "unused");
    back.admitted_on = "2024-12-01".into();
    back.animal_id = Some(stay.animal_id.clone());
    assert!(admit(&mut c, back.clone()).is_err());
    death.name = Some("Zakład".into());
    death.location = Some("Puck".into());
    death.address = Some("Rynek 2".into());
    save(&mut c, &stay.stay_id, death, 1).unwrap();
    assert!(worklist::list(&mut c, "2024-12-01".parse().unwrap())
        .unwrap()
        .iter()
        .all(|i| i.target != "exit"));
    save(
        &mut c,
        &stay.stay_id,
        input("2024-12-01", "missing", None),
        2,
    )
    .unwrap();
    assert!(admit(&mut c, back).is_ok());
}

#[test]
fn impossible_dates_and_actual_observations_protect_the_open_stay() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let stay = admit(&mut c, common::intake("dog", "D")).unwrap();
    let mut clinical = care::read(&mut c, &stay.stay_id).unwrap().input;
    clinical.observations =
        serde_json::from_value(json!([{"on":"2024-12-03","note":"Spokojny"}])).unwrap();
    care::save(&mut c, &stay.stay_id, clinical).unwrap();
    for date in ["2024-11-28", "2024-11-31", "2100-12-01", "2024-12-02"] {
        assert!(save(&mut c, &stay.stay_id, input(date, "missing", None), 0).is_err());
    }
    assert!(card(&mut c, &stay.animal_id)
        .unwrap()
        .animal
        .current_stay_id
        .is_some());
    save(
        &mut c,
        &stay.stay_id,
        input("2024-12-03", "missing", None),
        0,
    )
    .unwrap();
}
#[test]
fn historical_exit_keeps_its_date_until_reason_is_known() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let stay = admit(&mut c, common::intake("other", "P")).unwrap();
    c.batch_execute("UPDATE stays SET ended_on='2024-12-01'")
        .unwrap();
    let day = "2024-12-02".parse().unwrap();
    assert!(worklist::list(&mut c, day)
        .unwrap()
        .iter()
        .any(|i| i.field.as_deref() == Some("reason")));
    save(
        &mut c,
        &stay.stay_id,
        input("2024-12-01", "missing", None),
        0,
    )
    .unwrap();
    assert!(worklist::list(&mut c, day)
        .unwrap()
        .iter()
        .all(|i| i.target != "exit"));
}

#[test]
fn destination_establishment_and_owner_have_different_documentation() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let stay = admit(&mut c, common::intake("dog", "D")).unwrap();
    let mut exit = input("2024-12-24", "release", Some("establishment"));
    exit.name = Some("Drugie schronisko".into());
    exit.location = Some("Hel".into());
    exit.address = Some("Polna 1".into());
    let day = "2024-12-24".parse().unwrap();
    save(&mut c, &stay.stay_id, exit.clone(), 0).unwrap();
    assert!(worklist::list(&mut c, day)
        .unwrap()
        .iter()
        .any(|i| i.field.as_deref() == Some("destinationNumber")));
    exit.destination_number = Some("PL-123".into());
    save(&mut c, &stay.stay_id, exit, 1).unwrap();
    let mut owner = input("2024-12-24", "release", Some("owner"));
    owner.name = Some("Jan".into());
    owner.surname = Some("Lis".into());
    save(&mut c, &stay.stay_id, owner.clone(), 2).unwrap();
    assert!(worklist::list(&mut c, day)
        .unwrap()
        .iter()
        .all(|i| i.target != "exit"));
    let record = card(&mut c, &stay.animal_id).unwrap().exits.pop().unwrap();
    assert!(record.input.destination_number.is_none());
    owner.location = Some("Puck".into());
    owner.address = Some("Polna 8, 84-100".into());
    save(&mut c, &stay.stay_id, owner, 3).unwrap();
    let updated = card(&mut c, &stay.animal_id).unwrap().exits.pop().unwrap();
    assert_eq!(updated.input.location.as_deref(), Some("Puck"));
    assert_eq!(updated.input.address.as_deref(), Some("Polna 8, 84-100"));
}
