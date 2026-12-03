mod common;
use diesel::SqliteConnection;
use ewidencja::{
    admission::{admit, Receipt},
    care, db, worklist,
};

fn intake(c: &mut SqliteConnection, species: &str, number: &str) -> Receipt {
    let mut animal = common::intake(species, number);
    animal.admitted_on = "2024-06-30".into();
    admit(c, animal).unwrap()
}
fn tasks(c: &mut SqliteConnection, target: &str, day: &str) -> Vec<worklist::Item> {
    worklist::list(c, day.parse().unwrap())
        .unwrap()
        .into_iter()
        .filter(|item| item.target == target)
        .collect()
}
#[test]
fn implanted_chip_requires_external_confirmation_in_its_original_stay() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let visit = intake(c, "cat", "K-1");
    let mut facts = care::read(c, &visit.stay_id).unwrap().input;
    facts.chip_status = Some("missing".into());
    facts.marked_on = Some("2024-07-18".into());
    facts.marked_number = Some("123".into());
    care::save(c, &visit.stay_id, facts).unwrap();
    let pending = tasks(c, "chipSubmission", "2024-07-19");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].stay_id, visit.stay_id);
    assert!(pending[0].due_on.is_none());
}

#[test]
fn unknown_reproductive_status_requests_assessment_without_a_deadline() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let visit = intake(c, "dog", "P-1");
    let pending = tasks(c, "reproduction", "2025-03-31");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].stay_id, visit.stay_id);
    assert_eq!(pending[0].kind, "gap");
    assert!(pending[0].due_on.is_none());
}

use ewidencja::{
    care_duties::{self as duty, Assessment, ReproductionState as Status, Submission},
    clinical, description, gaps, stay_exit,
};
use serde_json::json;

fn assess(
    c: &mut SqliteConnection,
    id: &str,
    day: &str,
    maturity: &str,
    status: &str,
    revision: i32,
) -> Result<(), String> {
    let reviewed = if status == "cleared" {
        duty::read(c, id)?.contraindication_key
    } else {
        None
    };
    duty::record_assessment(
        c,
        id,
        Assessment {
            revision,
            assessed_on: day.into(),
            reviewed_contraindication: reviewed,
            maturity: maturity.into(),
            status: status.into(),
        },
    )
}
fn exit(c: &mut SqliteConnection, stay: &str, day: &str, revision: i32) -> Result<(), String> {
    stay_exit::save(
        c,
        stay,
        serde_json::from_value(json!({"reason":"release","endedOn":day})).unwrap(),
        revision,
    )
}
fn sex(c: &mut SqliteConnection, r: &Receipt, sex: &str) {
    description::save(
        c,
        &r.animal_id,
        serde_json::from_value(json!({"sex":sex})).unwrap(),
        0,
    )
    .unwrap();
}
fn returning(c: &mut SqliteConnection, r: &Receipt, species: &str, day: &str) -> Receipt {
    let mut visit = common::intake(species, "");
    visit.animal_id = Some(r.animal_id.clone());
    visit.admitted_on = day.into();
    admit(c, visit).unwrap()
}
fn entry(kind: &str, day: &str, external: bool) -> clinical::Input {
    serde_json::from_value(
        json!({"id":uuid::Uuid::new_v4().to_string(), "revision":0,"kind":kind,
    "on":day,"note":"Dokumentacja lekarza","external":external}),
    )
    .unwrap()
}

#[test]
fn chip_confirmation_is_manual_specific_correctable_and_withdrawable_after_release_and_return() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let r = intake(c, "cat", "K");
    let id = &r.stay_id;
    let mut facts = care::read(c, id).unwrap().input;
    facts.chip_status = Some("missing".into());
    facts.marked_on = Some("2024-07-18".into());
    facts.marked_number = Some("123".into());
    care::save(c, id, facts.clone()).unwrap();
    exit(c, id, "2024-08-01", 0).unwrap();
    let next = returning(c, &r, "cat", "2024-08-01");
    assert_eq!(tasks(c, "chipSubmission", "2024-08-20")[0].stay_id, *id);
    let send = |c: &mut SqliteConnection,
                stay: &str,
                number: &str,
                date: &str,
                name: &str,
                revision: i32| {
        duty::record_submission(
            c,
            stay,
            "2024-07-18",
            number,
            Submission {
                revision,
                submitted_on: date.into(),
                database_name: name.into(),
            },
        )
    };
    for (stay, number, date, name) in [
        (next.stay_id.as_str(), "123", "2024-08-15", "Baza"),
        (id, "456", "2024-08-15", "Baza"),
        (id, "123", "2024-07-17", "Baza"),
        (id, "123", "9999-12-31", "Baza"),
        (id, "123", "2024-02-31", "Baza"),
        (id, "123", "2024-08-15", " "),
    ] {
        assert!(send(c, stay, number, date, name, 0).is_err());
    }
    send(c, id, "123", "2024-08-15", "  Baza  ", 0).unwrap();
    send(c, id, "123", "2024-08-15", "Baza", 0).unwrap();
    assert!(tasks(c, "chipSubmission", "2024-08-20").is_empty());
    assert!(send(c, id, "123", "2024-08-16", "Baza", 0).is_err());
    send(c, id, "123", "2024-08-16", "Baza", 1).unwrap();
    assert!(duty::withdraw_submission(c, id, "2024-07-18", "123", 1).is_err());
    duty::withdraw_submission(c, id, "2024-07-18", "123", 2).unwrap();
    duty::withdraw_submission(c, id, "2024-07-18", "123", 2).unwrap();
    let row = duty::read(c, id).unwrap();
    assert!(row.chip_submission.is_none());
    assert_eq!(row.submission_revision, 3);
    assert_eq!(tasks(c, "chipSubmission", "2024-08-20").len(), 1);
    send(c, id, "123", "2024-08-18", "Inna", 3).unwrap();
    facts.marked_number = Some("456".into());
    care::save(c, id, facts).unwrap();
    let changed = duty::read(c, id).unwrap();
    assert!(changed.chip_submission.is_none());
    assert_eq!(changed.submission_revision, 0);
    assert!(duty::read(c, &next.stay_id)
        .unwrap()
        .chip_submission
        .is_none());
    assert_eq!(tasks(c, "chipSubmission", "2024-08-20").len(), 1);
}

#[test]
fn mature_dogs_and_female_cats_share_a_calendar_window_and_male_cats_use_release() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    for (species, gender, number) in [
        ("dog", "male", "A"),
        ("dog", "female", "B"),
        ("cat", "female", "C"),
        ("cat", "male", "D"),
    ] {
        let r = intake(c, species, number);
        let id = &r.stay_id;
        assess(c, id, "2024-07-01", "immature", "intact", 0).unwrap();
        assert_eq!(
            duty::read(c, id).unwrap().reproduction_state,
            Status::Immature
        );
        assess(c, id, "2024-07-08", "mature", "unknown", 1).unwrap();
        sex(c, &r, gender);
        assert!(duty::read(c, id).unwrap().due_on.is_none());
        assess(c, id, "2024-07-08", "mature", "intact", 2).unwrap();
        let data = duty::read(c, id).unwrap();
        if species == "cat" && gender == "male" {
            assert_eq!(data.reproduction_state, Status::BeforeRelease);
            assert!(data.due_on.is_none());
            exit(c, id, "2024-07-10", 0).unwrap();
            let missing = tasks(c, "reproduction", "2024-07-11")
                .into_iter()
                .find(|i| i.stay_id == *id)
                .unwrap();
            assert!(missing.label.contains("przed wydaniem"));
            assert!(missing.due_on.is_none());
            continue;
        }
        assert_eq!(data.window_start.as_deref(), Some("2024-07-15"));
        assert_eq!(data.due_on.as_deref(), Some("2025-02-28"));
        let near = tasks(c, "reproduction", "2025-02-21")
            .into_iter()
            .find(|i| i.stay_id == *id)
            .unwrap();
        assert_eq!(near.kind, "upcoming");
        let overdue = tasks(c, "reproduction", "2025-03-01")
            .into_iter()
            .find(|i| i.stay_id == *id)
            .unwrap();
        assert_eq!(overdue.kind, "overdue");
        assert!(tasks(c, "reproduction", "2024-07-14")
            .iter()
            .all(|i| i.stay_id != *id));
    }
}

#[test]
fn dated_assessment_and_documented_veterinary_evidence_follow_the_correct_stay() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let r = intake(c, "cat", "P");
    let id = &r.stay_id;
    assert!(assess(c, id, "2024-06-29", "mature", "intact", 0).is_err());
    assert!(assess(c, id, "9999-12-31", "mature", "intact", 0).is_err());
    assess(c, id, "2024-07-10", "mature", "intact", 0).unwrap();
    assess(c, id, "2024-07-10", "mature", "intact", 0).unwrap();
    assert!(assess(c, id, "2024-07-10", "immature", "intact", 0).is_err());
    assert_eq!(
        duty::read(c, id).unwrap().reproduction_state,
        Status::SexNeeded
    );
    assert!(duty::read(c, id).unwrap().due_on.is_none());
    assert!(gaps::save_detail(c, id, "admittedOn", "2024-07-11").is_err());
    assert!(exit(c, id, "2024-07-09", 0).is_err());
    sex(c, &r, "female");
    let mut contraindication = entry("contraindication", "2024-07-12", false);
    contraindication.due_on = Some("2024-07-25".into());
    clinical::save(c, id, contraindication).unwrap();
    assert!(tasks(c, "reproduction", "2024-07-20").is_empty());
    assert!(tasks(c, "reproduction", "2024-07-25")
        .iter()
        .any(|i| i.label.contains("aktualność")));
    exit(c, id, "2024-07-22", 0).unwrap();
    assert_eq!(
        duty::read(c, id).unwrap().reproduction_state,
        Status::Contraindicated
    );
    let next = returning(c, &r, "cat", "2024-07-22");
    let next_id = &next.stay_id;
    assert_eq!(
        duty::read(c, next_id).unwrap().reproduction_state,
        Status::ContraindicationReview
    );
    assess(c, next_id, "2024-07-22", "mature", "cleared", 0).unwrap();
    assert_eq!(
        duty::read(c, next_id).unwrap().reproduction_state,
        Status::Window
    );
    let mut op = entry("sterilization", "2024-07-22", false);
    clinical::save(c, next_id, op.clone()).unwrap();
    assert_eq!(
        duty::read(c, id).unwrap().reproduction_state,
        Status::Contraindicated
    );
    assert_eq!(
        duty::read(c, next_id).unwrap().reproduction_state,
        Status::Completed
    );
    op.kind = "exam".into();
    op.revision = 1;
    clinical::save(c, next_id, op).unwrap();
    assert_eq!(
        duty::read(c, next_id).unwrap().reproduction_state,
        Status::Window
    );
    clinical::save(c, id, entry("sterilization", "2024-01-03", true)).unwrap();
    let data = duty::read(c, next_id).unwrap();
    assert_eq!(data.reproduction_state, Status::Completed);
    assert_eq!(data.evidence_on.as_deref(), Some("2024-01-03"));
    assert!(data.due_on.is_none());
}

#[test]
fn a_documented_clearance_survives_the_next_return_without_discarding_new_contraindications() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let r = intake(c, "cat", "R");
    sex(c, &r, "female");
    clinical::save(
        c,
        &r.stay_id,
        entry("contraindication", "2024-07-01", false),
    )
    .unwrap();
    assess(c, &r.stay_id, "2024-07-05", "mature", "cleared", 0).unwrap();
    exit(c, &r.stay_id, "2024-07-06", 0).unwrap();
    let next = returning(c, &r, "cat", "2024-07-06");
    assert_eq!(
        duty::read(c, &next.stay_id).unwrap().reproduction_state,
        Status::AssessmentNeeded
    );
    clinical::save(
        c,
        &next.stay_id,
        entry("contraindication", "2024-07-06", false),
    )
    .unwrap();
    assert_eq!(
        duty::read(c, &next.stay_id).unwrap().reproduction_state,
        Status::Contraindicated
    );
}

#[test]
fn quarantine_planned_after_the_legal_maximum_is_flagged_even_before_it_ends() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let r = intake(c, "dog", "W");
    sex(c, &r, "male");
    assess(c, &r.stay_id, "2024-07-01", "mature", "intact", 0).unwrap();
    let mut care = care::read(c, &r.stay_id).unwrap().input;
    care.ended_on = Some("2025-03-15".into());
    care::save(c, &r.stay_id, care).unwrap();
    assert!(tasks(c, "quarantine", "2025-03-01")
        .iter()
        .any(
            |i| i.field.as_deref() == Some("endedOn") && i.due_on.as_deref() == Some("2025-02-28")
        ));
}

#[test]
fn a_backfilled_assessment_updates_the_new_discharge_and_preserves_the_issued_copy() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use ewidencja::discharge;
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let r = intake(c, "cat", "S");
    exit(c, &r.stay_id, "2024-07-12", 0).unwrap();
    let original = discharge::preview(c, &r.stay_id).unwrap();
    let pdf = b"%PDF-1.7\n% original\n%%EOF\n";
    discharge::issue(c, &r.stay_id, 0, &original, &STANDARD.encode(pdf)).unwrap();
    assess(c, &r.stay_id, "2024-07-11", "mature", "intact", 0).unwrap();
    let updated = discharge::preview(c, &r.stay_id).unwrap();
    let field = updated
        .sections
        .iter()
        .flat_map(|s| &s.rows)
        .find(|r| r.label == "Kastracja lub sterylizacja")
        .unwrap();
    assert!(field.value.contains("nie wykonano"));
    assert!(field.value.contains("11.07.2024"));
    assert_eq!(
        discharge::list(c, &r.stay_id).unwrap()[0].document,
        original
    );
    assert_eq!(discharge::pdf(c, &r.stay_id, 1).unwrap(), pdf);
}

#[test]
fn unknown_sex_preserves_the_shared_deadline_for_a_dog_but_needs_clarification_for_a_cat() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    for (species, expected) in [("dog", Some("2025-02-28")), ("cat", None)] {
        let r = intake(c, species, species);
        assess(c, &r.stay_id, "2024-07-01", "mature", "intact", 0).unwrap();
        assert_eq!(
            duty::read(c, &r.stay_id).unwrap().due_on.as_deref(),
            expected
        );
    }
}

#[test]
fn same_day_clinical_correction_requires_a_fresh_clearance_of_that_version() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let r = intake(c, "cat", "C");
    let id = &r.stay_id;
    sex(c, &r, "female");
    let mut contra = entry("contraindication", "2024-07-12", false);
    clinical::save(c, id, contra.clone()).unwrap();
    let first = duty::read(c, id).unwrap().contraindication_key;
    assess(c, id, "2024-07-12", "mature", "cleared", 0).unwrap();
    assert_eq!(
        duty::read(c, id).unwrap().reproduction_state,
        Status::Window
    );
    contra.note = "Lekarz potwierdził dalsze przeciwwskazania".into();
    contra.revision = 1;
    clinical::save(c, id, contra).unwrap();
    assert_eq!(
        duty::read(c, id).unwrap().reproduction_state,
        Status::Contraindicated
    );
    assert!(duty::record_assessment(
        c,
        id,
        Assessment {
            revision: 1,
            assessed_on: "2024-07-12".into(),
            status: "cleared".into(),
            maturity: "mature".into(),
            reviewed_contraindication: first
        }
    )
    .is_err());
    assess(c, id, "2024-07-12", "mature", "cleared", 1).unwrap();
    assert_eq!(
        duty::read(c, id).unwrap().reproduction_state,
        Status::Window
    );
}
