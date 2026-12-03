mod common;
use common::intake;
use diesel::connection::SimpleConnection;
use ewidencja::{admission::*, db};
use tempfile::tempdir;

#[test]
fn three_species_survive_restart_and_reminders_follow_scope() {
    let dir = tempdir().unwrap();
    let mut conn = db::open(dir.path()).unwrap();
    let mut ids = vec![];
    for (kind, number) in [("dog", "P/001"), ("cat", "K/001"), ("other", "Z/001")] {
        ids.push(admit(&mut conn, intake(kind, number)).unwrap());
    }
    drop(conn);
    let mut conn = db::open(dir.path()).unwrap();
    let rows = list(&mut conn, "").unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows.iter().filter(|r| r.missing_photo.is_some()).count(), 3);
    for (id, label) in ids.iter().zip(["Pies", "Kot", "królik"]) {
        let card = card(&mut conn, &id.animal_id).unwrap();
        assert_eq!(card.animal.species_label, label);
        assert_eq!(card.stays[0].id, id.stay_id);
        assert_eq!(card.stays[0].admitted_on, "2024-11-29");
        assert_eq!(card.stays[0].sender_name.as_deref(), Some("Straż miejska"));
        assert_eq!(card.stays[0].municipality.as_deref(), Some("Gmina A"));
    }
    assert_eq!(
        list(&mut conn, "K/001").unwrap()[0].animal_id,
        ids[1].animal_id
    );
}

#[test]
fn retry_and_return_preserve_identity_and_history() {
    let dir = tempdir().unwrap();
    let mut conn = db::open(dir.path()).unwrap();
    let mut first = intake("cat", "011");
    first.request_id = uuid::Uuid::new_v4().simple().to_string();
    first.chip = Some("012345678901234".into());
    let id = admit(&mut conn, first.clone()).unwrap();
    assert_eq!(admit(&mut conn, first.clone()).unwrap(), id);
    first.request_id = uuid::Uuid::new_v4().to_string();
    first.animal_id = Some(id.animal_id.clone());
    assert!(admit(&mut conn, first.clone()).is_err());
    conn.batch_execute("UPDATE stays SET ended_on='2024-11-29'")
        .unwrap();
    first.admitted_on = "2024-11-30".into();
    let next = admit(&mut conn, first).unwrap();
    assert_eq!(next.animal_id, id.animal_id);
    assert_ne!(next.stay_id, id.stay_id);
    assert_eq!(card(&mut conn, &id.animal_id).unwrap().stays.len(), 2);
    assert_eq!(list(&mut conn, "012345678901234").unwrap().len(), 1);
}

#[test]
fn invalid_names_dates_and_duplicate_identifiers_do_not_create_records() {
    let dir = tempdir().unwrap();
    let mut conn = db::open(dir.path()).unwrap();
    let mut item = intake("other", "");
    item.species_name = Some("  ".into());
    assert!(admit(&mut conn, item).is_err());
    let mut item = intake("dog", "A");
    item.admitted_on = "2024-02-31".into();
    assert!(admit(&mut conn, item).is_err());
    admit(&mut conn, intake("dog", "A")).unwrap();
    assert!(admit(&mut conn, intake("cat", "A")).is_err());
    assert_eq!(list(&mut conn, "").unwrap().len(), 1);
}

#[test]
fn search_status_follows_the_latest_revision_of_a_recorded_death() {
    use ewidencja::stay_exit::save;
    use serde_json::{from_value, json, to_value};
    let dir = tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let animal = admit(c, intake("cat", "K-22")).unwrap();
    let found = |c: &mut diesel::SqliteConnection| to_value(list(c, "K-22").unwrap()).unwrap();
    assert_eq!(found(c)[0]["recordedDeath"], false);
    for (revision, reason) in [(0, "death"), (1, "missing")] {
        let exit = from_value(json!({"endedOn": "2024-12-01", "reason": reason})).unwrap();
        save(c, &animal.stay_id, exit, revision).unwrap();
        assert_eq!(found(c)[0]["recordedDeath"], reason == "death");
        assert!(found(c)[0]["currentStayId"].is_null());
    }
}

#[test]
fn generated_numbers_skip_manual_collisions_and_only_advance_on_save() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    assert_eq!(suggest_number(&mut c).unwrap(), "EW-000001");
    admit(&mut c, intake("dog", "ew-000001")).unwrap();
    assert_eq!(suggest_number(&mut c).unwrap(), "EW-000002");
    let mut a = intake("cat", "EW-000001");
    a.generate_number = true;
    let receipt = admit(&mut c, a.clone()).unwrap();
    assert_eq!(admit(&mut c, a).unwrap(), receipt);
    assert_eq!(
        card(&mut c, &receipt.animal_id)
            .unwrap()
            .animal
            .registry_number
            .as_deref(),
        Some("EW-000002")
    );
    drop(c);
    assert_eq!(
        suggest_number(&mut db::open(dir.path()).unwrap()).unwrap(),
        "EW-000003"
    );
}
#[test]
fn sender_can_be_completed_without_overwriting_legacy_capture_data() {
    use ewidencja::handover::{save_handover, Handover, SenderKind};
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let mut a = intake("dog", "A");
    a.handover.sender_kind = Some(SenderKind::Unknown);
    a.handover.arrival_note = Some("Interwencja w parku".into());
    let receipt = admit(&mut c, a).unwrap();
    use diesel::prelude::*;
    use ewidencja::schema::stays;
    diesel::update(stays::table.find(&receipt.stay_id))
        .set(stays::capture_confirmed.eq(true))
        .execute(&mut c)
        .unwrap();
    let initial = card(&mut c, &receipt.animal_id).unwrap().stays.remove(0);
    assert!(serde_json::to_value(&initial)
        .unwrap()
        .get("captureConfirmed")
        .is_none());
    assert_eq!(initial.sender_kind.as_deref(), Some("unknown"));
    assert!(initial.sender_name.is_none());
    assert_eq!(initial.municipality.as_deref(), Some("Gmina A"));
    let details:Handover=serde_json::from_value(serde_json::json!({"senderKind":"person","senderName":"Jan Nowak","senderLocation":"nie dotyczy","arrivalNote":"Interwencja w parku"})).unwrap();
    save_handover(&mut c, &receipt.stay_id, details).unwrap();
    assert!(stays::table
        .find(&receipt.stay_id)
        .select(stays::capture_confirmed)
        .first::<bool>(&mut c)
        .unwrap());
    drop(c);
    let visit = card(&mut db::open(dir.path()).unwrap(), &receipt.animal_id)
        .unwrap()
        .stays
        .remove(0);
    assert_eq!(visit.sender_kind.as_deref(), Some("person"));
    assert_eq!(visit.sender_name.as_deref(), Some("Jan Nowak"));
    assert!(visit.sender_location.is_none());

    assert_eq!(visit.arrival_note.as_deref(), Some("Interwencja w parku"));
}

#[test]
fn missing_identity_can_be_assigned_later_without_renumbering_an_existing_card() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let animal = admit(&mut c, intake("cat", "")).unwrap();
    fill_identity(&mut c, &animal.animal_id, Some("Pestka"), None, true).unwrap();
    fill_identity(&mut c, &animal.animal_id, Some("Inne"), None, true).unwrap();
    let existing = card(&mut c, &animal.animal_id).unwrap().animal;
    assert_eq!(existing.name.as_deref(), Some("Pestka"));
    assert_eq!(existing.registry_number.as_deref(), Some("EW-000001"));
    assert_eq!(suggest_number(&mut c).unwrap(), "EW-000002");
}

#[test]
fn failed_intake_does_not_consume_a_number() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let mut a = intake("dog", "X/10");
    a.chip = Some("01234".into());
    admit(&mut c, a).unwrap();
    let mut b = intake("dog", "");
    b.generate_number = true;
    b.chip = Some("01234".into());
    assert!(admit(&mut c, b).is_err());
    assert_eq!(suggest_number(&mut c).unwrap(), "EW-000001");
}

#[test]
fn origin_is_declared_per_stay_separately_from_the_carrier_and_can_be_corrected() {
    use ewidencja::{gaps, handover::save_handover};
    use serde_json::{from_value, json, to_value};
    let dir = tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let first = admit(c, intake("other", "Z/12")).unwrap();
    common::archived_release(c, &first.stay_id, "2024-12-01");
    let mut again = intake("other", "");
    again.animal_id = Some(first.animal_id.clone());
    again.admitted_on = "2024-12-02".into();
    let mut details = json!({
        "senderKind": "organization", "senderName": "Przewoźnik testowy",
        "senderLocation": "Miasto", "senderAddress": "Rynek 1",
        "originEstablishment": true, "originPlace": " Zakład w Pucku ", "originNumber": " "
    });
    again.handover = from_value(details.clone()).unwrap();
    let second = admit(c, again).unwrap();
    let read = |c: &mut diesel::SqliteConnection| {
        to_value(card(c, &first.animal_id).unwrap().stays).unwrap()
    };
    let visits = read(c);
    assert_eq!(visits[0]["originPlace"], "Zakład w Pucku");
    assert_eq!(visits[0]["senderName"], "Przewoźnik testowy");
    assert_eq!(visits[0]["originEstablishment"], true);
    assert!(visits[0]["originNumber"].is_null());
    assert_eq!(visits[1]["originEstablishment"], false);
    let origin_gaps = |c: &mut diesel::SqliteConnection| {
        gaps::items(c)
            .unwrap()
            .into_iter()
            .filter(|item| matches!(item.field.as_deref(), Some("originPlace" | "originNumber")))
            .collect::<Vec<_>>()
    };
    let missing = origin_gaps(c);
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].stay_id, second.stay_id);
    assert_eq!(missing[0].target, "handover");
    assert_eq!(missing[0].field.as_deref(), Some("originNumber"));
    assert!(missing[0].source.contains("art. 22 lit. b"));
    details["originNumber"] = json!(" PL-X/12 ");
    save_handover(c, &second.stay_id, from_value(details.clone()).unwrap()).unwrap();
    assert_eq!(read(c)[0]["originNumber"], "PL-X/12");
    assert!(origin_gaps(c).is_empty());
    details["originPlace"] = json!("");
    save_handover(c, &second.stay_id, from_value(details.clone()).unwrap()).unwrap();
    assert_eq!(origin_gaps(c)[0].field.as_deref(), Some("originPlace"));
    details["originEstablishment"] = json!(false);
    save_handover(c, &second.stay_id, from_value(details).unwrap()).unwrap();
    let visit = &read(c)[0];
    assert!(visit["originNumber"].is_null());
    assert_eq!(visit["senderName"], "Przewoźnik testowy");
    assert!(origin_gaps(c).is_empty());
    use diesel::prelude::*;
    use ewidencja::schema::stay_sender_history as history;
    let replaced = history::table
        .filter(history::stay_id.eq(&second.stay_id))
        .order(history::id)
        .select((
            history::origin_establishment,
            history::origin_place,
            history::origin_number,
        ))
        .load::<(bool, Option<String>, Option<String>)>(c)
        .unwrap();
    assert_eq!(
        replaced,
        vec![
            (true, Some("Zakład w Pucku".into()), None),
            (true, Some("Zakład w Pucku".into()), Some("PL-X/12".into())),
            (true, None, Some("PL-X/12".into())),
        ]
    );
}
