mod common;
use base64::{engine::general_purpose::STANDARD, Engine};
use chrono::Local;
use diesel::{
    connection::SimpleConnection,
    prelude::*,
    sql_types::{BigInt, Text},
};
use ewidencja::{
    admission::{admit, card},
    db, discharge, paper_discharge as paper,
    retention::{self, Category},
    stay_exit, worklist,
};

#[derive(QueryableByName)]
struct Number {
    #[diesel(sql_type = BigInt)]
    n: i64,
}
fn count(c: &mut SqliteConnection, select: &str, stay: &str) -> i64 {
    diesel::sql_query(select)
        .bind::<Text, _>(stay)
        .get_result::<Number>(c)
        .unwrap()
        .n
}
fn exit(
    c: &mut SqliteConnection,
    stay: &str,
    day: &str,
    name: &str,
    revision: i32,
) -> db::Result<()> {
    let input = serde_json::from_value(serde_json::json!({
        "reason":"release", "party":"establishment", "name":name, "location":"Wieś",
        "address":"Rynek 2", "destinationNumber":"PL-123", "endedOn":day,
    }))
    .unwrap();
    stay_exit::save(c, stay, input, revision)
}
fn archived(c: &mut SqliteConnection) -> (String, String) {
    let mut intake = common::intake("dog", "A-1");
    intake.admitted_on = "2018-01-02".into();
    let receipt = admit(c, intake).unwrap();
    exit(c, &receipt.stay_id, "2018-02-02", "Pierwszy", 0).unwrap();
    exit(c, &receipt.stay_id, "2018-02-03", "Drugi", 1).unwrap();
    (receipt.animal_id, receipt.stay_id)
}
#[test]
fn paper_copies_remain_immutable_without_a_document_decision() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let (_, stay) = archived(c);
    paper::record(
        c,
        &stay,
        &uuid::Uuid::new_v4().to_string(),
        None,
        Some("Notatka"),
        &[],
    )
    .unwrap();
    assert!(c.batch_execute("DELETE FROM paper_discharges").is_err());
    assert_eq!(
        count(
            c,
            "SELECT COUNT(*) AS n FROM retention_decisions WHERE stay_id=?",
            &stay
        ),
        0
    );
}

fn confirm(c: &mut SqliteConnection, stay: &str, category: Category) -> db::Result<()> {
    let v = retention::preview(c, stay, category)?;
    retention::apply(c, stay, category, &v.token, true)
}
#[test]
fn sender_and_recipient_clear_only_the_selected_stay_and_category_in_all_revisions() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let (animal, stay) = archived(c);
    let mut again = common::intake("dog", "unused");
    again.animal_id = Some(animal.clone());
    let other = admit(c, again).unwrap().stay_id;
    diesel::sql_query(
        "UPDATE stays SET sender_kind='organization',sender_name='Nazwa',arrival_note='Przekazała Anna',
         origin_establishment=1,origin_place='Hala A',origin_number='Z-12' WHERE id=?",
    ).bind::<Text,_>(&stay).execute(c).unwrap();
    let before = retention::preview(c, &stay, Category::Sender).unwrap();
    assert_eq!(before.affected_rows, 2);
    assert!(retention::apply(c, &stay, Category::Sender, &before.token, false).is_err());
    diesel::sql_query("UPDATE stays SET arrival_note='Przekazał Adam' WHERE id=?")
        .bind::<Text, _>(&stay)
        .execute(c)
        .unwrap();
    assert!(retention::apply(c, &stay, Category::Sender, &before.token, true).is_err());
    confirm(c, &stay, Category::Sender).unwrap();
    assert_eq!(
        count(
            c,
            "SELECT COUNT(*) AS n FROM stay_sender_history WHERE stay_id=? AND
        (sender_name IS NOT NULL OR sender_address IS NOT NULL OR arrival_note IS NOT NULL)",
            &stay
        ),
        0
    );
    let data = card(c, &animal).unwrap();
    let closed = data.stays.iter().find(|row| row.id == stay).unwrap();
    assert!(
        closed.sender_name.is_none()
            && closed.sender_location.is_none()
            && closed.sender_address.is_none()
            && closed.arrival_note.is_none()
    );
    assert_eq!(closed.sender_kind.as_deref(), Some("organization"));
    assert!(closed.retention.sender && !closed.retention.recipient);
    assert_eq!(closed.origin_place.as_deref(), Some("Hala A"));
    assert_eq!(closed.origin_number.as_deref(), Some("Z-12"));
    assert!(
        count(
            c,
            "SELECT count(*) AS n FROM stay_sender_history
         WHERE stay_id=? AND origin_place='Hala A' AND origin_number='Z-12'",
            &stay
        ) > 0
    );
    let stale_sender = serde_json::from_value(serde_json::json!({
        "senderKind": "person", "senderName": "Ponowienie"
    }))
    .unwrap();
    assert!(ewidencja::handover::save_handover(c, &stay, stale_sender).is_err());
    let corrected_origin = serde_json::from_value(serde_json::json!({
        "senderKind":"organization", "originEstablishment":true, "originPlace":"Hala B", "originNumber":"Z-12"
    })).unwrap();
    ewidencja::handover::save_handover(c, &stay, corrected_origin).unwrap();
    assert!(data
        .stays
        .iter()
        .find(|row| row.id == other)
        .unwrap()
        .sender_name
        .is_some());
    assert_eq!(data.exits[0].input.name.as_deref(), Some("Drugi"));
    assert!(retention::preview(c, &other, Category::Sender).is_err());
    confirm(c, &stay, Category::Recipient).unwrap();
    let data = card(c, &animal).unwrap();
    assert_eq!(
        data.exits[0].input.destination_number.as_deref(),
        Some("PL-123")
    );
    assert_eq!(data.exits[0].revision, 2);
    assert_eq!(
        count(
            c,
            "SELECT COUNT(*) AS n FROM stay_exits WHERE stay_id=? AND
        (name IS NOT NULL OR location IS NOT NULL OR address IS NOT NULL)",
            &stay
        ),
        0
    );
    assert!(exit(c, &stay, "2018-02-03", "Ponowienie", 2).is_err());
    let mut correction = data.exits[0].input.clone();
    correction.destination_number = Some("PL-456".into());
    stay_exit::save(c, &stay, correction, 2).unwrap();
    assert!(worklist::list(c, Local::now().date_naive())
        .unwrap()
        .iter()
        .all(|i| i.stay_id != stay || !matches!(i.target.as_str(), "handover" | "exit")));
}
#[test]
fn copies_scans_and_notes_retire_together_but_handoff_dates_survive() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let (_, stay) = archived(c);
    let doc = discharge::preview(c, &stay).unwrap();
    let pdf = STANDARD.encode(b"%PDF-1.7\nSynthetic\n%%EOF");
    discharge::issue(c, &stay, 0, &doc, &pdf).unwrap();
    let id = uuid::Uuid::new_v4().to_string();
    paper::record(
        c,
        &stay,
        &id,
        Some("2018-02-03"),
        Some("Wpis z nazwiskiem"),
        &[paper::ScanFile {
            name: "imię.png".into(),
            format: "png".into(),
            bytes: vec![4, 5],
        }],
    )
    .unwrap();
    let initial = retention::preview(c, &stay, Category::Documents).unwrap();
    assert_eq!(
        (initial.digital_copies, initial.paper_copies, initial.scans),
        (1, 1, 1)
    );
    discharge::confirm(c, &stay, 1, &Local::now().date_naive().to_string()).unwrap();
    assert!(retention::apply(c, &stay, Category::Documents, &initial.token, true).is_err());
    c.batch_execute("CREATE TEMP TRIGGER simulate_failure BEFORE DELETE ON paper_discharges BEGIN SELECT RAISE(ABORT,'write failure'); END;").unwrap();
    assert!(confirm(c, &stay, Category::Documents).is_err());
    assert_eq!(paper::file(c, &stay, &id, "1").unwrap().bytes, vec![4, 5]);
    assert!(discharge::pdf(c, &stay, 1).is_ok());
    assert!(retention::preview(c, &stay, Category::Documents)
        .unwrap()
        .decided_on
        .is_none());
    c.batch_execute("DROP TRIGGER simulate_failure").unwrap();
    confirm(c, &stay, Category::Documents).unwrap();
    assert!(
        discharge::list(c, &stay).unwrap().is_empty() && paper::list(c, &stay).unwrap().is_empty()
    );
    assert_eq!(count(c,
        "SELECT count(*) AS n FROM retention_document_metadata WHERE stay_id=? AND handed_on IS NOT NULL",
        &stay), 2);
    assert_eq!(
        count(
            c,
            "SELECT count(*) AS n FROM paper_discharge_scans WHERE ? IS NOT NULL",
            &stay
        ),
        0
    );
    assert!(discharge::issue(c, &stay, 0, &doc, &pdf).is_err());
    assert!(paper::record(c, &stay, &id, None, None, &[]).is_err());
    assert!(exit(c, &stay, "2018-03-01", "Pierwszy", 2).is_err());
    assert!(worklist::list(c, Local::now().date_naive())
        .unwrap()
        .iter()
        .all(|i| !matches!(i.target.as_str(), "discharge" | "paperDischarge")));
}
#[test]
fn a_new_release_cannot_be_cleared_even_after_operator_confirmation() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let (_, stay) = archived(c);
    let today = Local::now().date_naive();
    exit(c, &stay, &today.to_string(), "Bieżący", 2).unwrap();
    let preview = retention::preview(c, &stay, Category::Recipient).unwrap();
    assert!(preview.blocked_reason.is_some() && preview.earliest_on.unwrap() > today.to_string());
    assert!(retention::apply(c, &stay, Category::Recipient, &preview.token, true).is_err());
}

#[test]
fn an_unclassified_recent_stay_requires_recording_its_outcome_before_retirement() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let receipt = admit(c, common::intake("dog", "Archiwum")).unwrap();
    let today = Local::now().date_naive().to_string();
    diesel::sql_query("UPDATE stays SET ended_on=? WHERE id=?")
        .bind::<Text, _>(&today)
        .bind::<Text, _>(&receipt.stay_id)
        .execute(c)
        .unwrap();
    let preview = retention::preview(c, &receipt.stay_id, Category::Sender).unwrap();
    assert!(preview
        .blocked_reason
        .as_deref()
        .is_some_and(|message| message.contains("sposób zakończenia pobytu")));
    assert!(retention::apply(c, &receipt.stay_id, Category::Sender, &preview.token, true).is_err());
    let corrected =
        serde_json::from_value(serde_json::json!({"reason":"missing","endedOn":today})).unwrap();
    stay_exit::save(c, &receipt.stay_id, corrected, 0).unwrap();
    confirm(c, &receipt.stay_id, Category::Sender).unwrap();
}

#[test]
fn foster_retirement_preserves_dates_clinical_data_and_other_categories() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let receipt = admit(c, common::intake("dog", "A-1")).unwrap();
    let stay = &receipt.stay_id;
    let category = Category::Foster;
    let add_revision = |c: &mut SqliteConnection, rev: i32, surname: &str| {
        diesel::sql_query("INSERT INTO foster_placements(id,revision,stay_id,started_on,returned_on,caregiver_name,caregiver_surname,caregiver_address)
            VALUES('p',?,?,'2024-12-01','2024-12-09','Osoba',?,'Adres testowy')")
            .bind::<diesel::sql_types::Integer,_>(rev).bind::<Text,_>(stay).bind::<Text,_>(surname).execute(c)
    };
    add_revision(c, 1, "Stare").unwrap();
    assert!(retention::preview(c, stay, category).is_err());
    // A recent release protects the recipient's data. Foster care uses its own manual decision.
    exit(
        c,
        stay,
        &Local::now().date_naive().to_string(),
        "Odbiorca",
        0,
    )
    .unwrap();
    diesel::sql_query(
        "INSERT INTO health_entries(id,revision,stay_id,kind,observed_on,grams)
        VALUES('weight',1,?,'weight','2024-12-02',1200)",
    )
    .bind::<Text, _>(stay)
    .execute(c)
    .unwrap();
    let view = retention::preview(c, stay, category).unwrap();
    assert!(view.earliest_on.is_none() && view.blocked_reason.is_none());
    assert_eq!(view.affected_rows, 1);
    assert!(retention::apply(c, stay, category, &view.token, false).is_err());
    add_revision(c, 2, "Poprawione").unwrap();
    assert!(retention::apply(c, stay, category, &view.token, true).is_err());
    let view = retention::preview(c, stay, category).unwrap();
    assert_eq!(view.affected_rows, 2);
    retention::apply(c, stay, category, &view.token, true).unwrap();
    assert_eq!(count(c, "SELECT count(*) AS n FROM foster_placements WHERE stay_id=? AND caregiver_name IS NULL
        AND caregiver_surname IS NULL AND caregiver_address IS NULL AND started_on='2024-12-01' AND returned_on='2024-12-09'", stay), 2);
    assert_eq!(
        count(
            c,
            "SELECT count(*) AS n FROM health_entries WHERE stay_id=? AND grams=1200",
            stay
        ),
        1
    );
    assert!(add_revision(c, 3, "Powrót").is_err());
    assert!(c.batch_execute("UPDATE foster_placements SET caregiver_name='O',caregiver_surname='X',caregiver_address='Y' WHERE revision=1").is_err());
    c.batch_execute(
        "INSERT INTO foster_placements(id,revision,stay_id,started_on,returned_on)
        SELECT id,3,stay_id,started_on,'2024-12-10' FROM foster_placements WHERE revision=2",
    )
    .unwrap();
    assert!(c
        .batch_execute(
            "INSERT INTO foster_placements(id,revision,stay_id,started_on,returned_on)
        SELECT 'new',1,stay_id,started_on,returned_on FROM foster_placements WHERE revision=2"
        )
        .is_err());
    let data = card(c, &receipt.animal_id).unwrap();
    assert!(data.stays[0].retention.foster);
    assert_eq!(data.exits[0].input.name.as_deref(), Some("Odbiorca"));
    assert_eq!(data.stays[0].sender_name.as_deref(), Some("Straż miejska"));
    assert!(retention::preview(c, stay, category)
        .unwrap()
        .decided_on
        .is_some());
}
