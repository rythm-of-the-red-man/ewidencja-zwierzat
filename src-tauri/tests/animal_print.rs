mod common;
use ewidencja::{admission, animal_print, db, housing, issuer, photo, stay_exit};
use serde_json::{json, to_value};
use tempfile::tempdir;

#[test]
fn snapshot_keeps_same_day_stays_in_order_and_links_records_to_their_visit() {
    let dir = tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    issuer::save(c, "Schronisko testowe", "", 0).unwrap();
    let mut intake = common::intake("cat", "K-29");
    intake.housing = Some("Kociarnia A".into());
    let first = admission::admit(c, intake).unwrap();
    let day = "2024-11-29";
    let movement = json!({"id":uuid::Uuid::new_v4().to_string(),"revision":0,"kind":"move","day":day,"place":"Izolatka","vetApproved":false,"voided":false});
    housing::save(c, &first.stay_id, serde_json::from_value(movement).unwrap()).unwrap();
    let exit = serde_json::from_value(json!({"reason":"missing","endedOn":day})).unwrap();
    stay_exit::save(c, &first.stay_id, exit, 0).unwrap();
    let mut returned = common::intake("cat", "");
    returned.animal_id = Some(first.animal_id.clone());
    returned.housing = Some("Kociarnia B".into());
    let second = admission::admit(c, returned).unwrap();
    photo::attach(c, &first.animal_id, include_bytes!("../icons/128x128.png")).unwrap();
    let snapshot = to_value(animal_print::read(c, &first.animal_id).unwrap()).unwrap();
    assert_eq!(snapshot["issuer"]["name"], "Schronisko testowe");
    assert!(snapshot["card"]["photoPreview"]
        .as_str()
        .unwrap()
        .starts_with("data:image/"));
    let visits = snapshot["visits"].as_array().unwrap();
    assert_eq!(visits.len(), 2);
    assert_eq!(visits[0]["stayId"], first.stay_id);
    assert_eq!(visits[0]["housing"]["baseline"], "Kociarnia A");
    assert_eq!(visits[0]["housing"]["current"], "Izolatka");
    assert_eq!(visits[1]["stayId"], second.stay_id);
    assert_eq!(visits[1]["housing"]["current"], "Kociarnia B");
    assert_eq!(snapshot["card"]["exits"][0]["stayId"], first.stay_id);
    assert_eq!(snapshot["card"]["duties"].as_array().unwrap().len(), 2);
}
