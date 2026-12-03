mod common;
use diesel::{connection::SimpleConnection, prelude::*};
use diesel_migrations::{embed_migrations, EmbeddedMigrations, MigrationHarness};
use ewidencja::{
    admission::{admit, card, Receipt},
    clinical::{self, Input},
    db, description, gaps, stay_exit, worklist,
};
use serde_json::json;
use tempfile::tempdir;

#[test]
fn upgrade_preserves_vaccination_and_starts_with_an_empty_clinical_history() {
    const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");
    let dir = tempdir().unwrap();
    let path = dir.path().join(db::FILENAME);
    let mut previous = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
    for _ in 0..13 {
        previous.run_next_migration(MIGRATIONS).unwrap();
    }
    previous.batch_execute("INSERT INTO animals(id,species,name) VALUES ('a','cat','Figa');
        INSERT INTO stays(id,animal_id,admitted_on,request_id) VALUES('s','a','2025-03-19','r');
        INSERT INTO vaccination_entries(id,revision,animal_id,stay_id,kind,occurred_on,disease_codes)
            VALUES('old-vaccination',1,'a','s','given','2025-03-21','rabies');").unwrap();
    drop(previous);
    let mut c = db::open(dir.path()).unwrap();
    let animal = serde_json::to_value(card(&mut c, "a").unwrap()).unwrap();
    assert_eq!(
        animal["vaccinations"]["entries"][0]["id"],
        "old-vaccination"
    );
    assert_eq!(animal.get("clinical"), Some(&json!([])));
}

fn animal(c: &mut SqliteConnection, species: &str, number: &str) -> Receipt {
    let mut intake = common::intake(species, number);
    intake.admitted_on = "2025-03-19".into();
    admit(c, intake).unwrap()
}

fn entry(kind: &str, on: &str) -> Input {
    serde_json::from_value(
        json!({"id":uuid::Uuid::new_v4().to_string(), "revision":0, "kind":kind,
        "on":on, "note":"Zapis lekarza", "external":false, "dueOn":null, "followUpOf":null}),
    )
    .unwrap()
}

fn checkup(parent: &Input, on: &str) -> Input {
    let mut visit = entry("checkup", on);
    visit.follow_up_of = Some(parent.id.clone());
    visit
}

fn tasks(c: &mut SqliteConnection, day: &str) -> Vec<worklist::Item> {
    worklist::list(c, day.parse().unwrap())
        .unwrap()
        .into_iter()
        .filter(|t| t.target == "clinical")
        .collect()
}

fn close(c: &mut SqliteConnection, stay: &str, day: &str, revision: i32) -> Result<(), String> {
    let exit = serde_json::from_value(json!({"reason":"release", "endedOn":day})).unwrap();
    stay_exit::save(c, stay, exit, revision)
}

#[test]
fn stores_each_kind_with_a_stay_and_retries_and_corrects_without_losing_the_original() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let r = animal(&mut c, "other", "K-1");
    let other = animal(&mut c, "cat", "K-2");
    let mut treatment = entry("treatment", "2025-03-21");
    let first = treatment.clone();
    for kind in [
        "exam",
        "deworming",
        "externalParasites",
        "prevention",
        "contraindication",
        "checkup",
        "sterilization",
    ] {
        let mut i = entry(kind, "2025-03-19");
        if kind == "sterilization" {
            i.note.clear();
        }
        clinical::save(&mut c, &r.stay_id, i).unwrap();
    }
    clinical::save(&mut c, &r.stay_id, first.clone()).unwrap();
    clinical::save(&mut c, &r.stay_id, first.clone()).unwrap();
    assert!(clinical::save(&mut c, &other.stay_id, first.clone()).is_err());
    treatment.revision = 1;
    treatment.note = "  Opis po korekcie  ".into();
    treatment.due_on = Some("2025-04-04".into());
    clinical::save(&mut c, &r.stay_id, treatment.clone()).unwrap();
    clinical::save(&mut c, &r.stay_id, treatment.clone()).unwrap();
    assert!(clinical::save(&mut c, &r.stay_id, first).is_err());
    drop(c);
    let mut c = db::open(dir.path()).unwrap();
    let animal = serde_json::to_value(card(&mut c, &r.animal_id).unwrap()).unwrap();
    let rows = animal["clinical"].as_array().unwrap();
    assert_eq!(rows.len(), 8);
    assert_eq!(
        rows[0],
        json!({"id":treatment.id, "revision":2, "stayId":r.stay_id,
        "kind":"treatment", "on":"2025-03-21", "note":"Opis po korekcie", "external":false,
        "dueOn":"2025-04-04", "followUpOf":null, "voided":false})
    );
    use ewidencja::schema::clinical_revisions as revisions;
    let original = revisions::table
        .find((&treatment.id, 1))
        .select(revisions::note)
        .first::<String>(&mut c)
        .unwrap();
    assert_eq!(original, "Zapis lekarza");
    assert!(card(&mut c, &other.animal_id).unwrap().clinical.is_empty());
}

#[test]
fn rejects_inconsistent_event_dates_notes_and_identifiers_and_allows_archival_evidence() {
    let dir = tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let r = animal(c, "other", "K");
    let stay = &r.stay_id;
    description::save(
        c,
        &r.animal_id,
        serde_json::from_value(json!({"bornOn":"2025-01-10"})).unwrap(),
        0,
    )
    .unwrap();
    for (on, external) in [
        ("2025-03-18", false),
        ("2025-03-20", true),
        ("2025-01-09", true),
        ("9999-12-31", false),
        ("2025-02-29", true),
        ("2025-3-19", false),
    ] {
        let mut i = entry("exam", on);
        i.external = external;
        assert!(
            clinical::save(c, stay, i).is_err(),
            "{on}, external={external}"
        );
    }
    for kind in [
        "exam",
        "treatment",
        "deworming",
        "externalParasites",
        "prevention",
        "contraindication",
        "checkup",
        "invented",
    ] {
        let mut i = entry(kind, "2025-03-19");
        i.note = "  ".into();
        assert!(clinical::save(c, stay, i).is_err(), "{kind}");
    }
    assert!(clinical::save(c, stay, entry("wrong", "2025-03-19")).is_err());
    let mut i = entry("sterilization", "2025-03-19");
    i.note.clear();
    for due in ["2025-03-19", "2025-03-18", "2025-13-05"] {
        i.due_on = Some(due.into());
        assert!(clinical::save(c, stay, i.clone()).is_err());
    }
    let mut bad = entry("exam", "2025-03-19");
    bad.revision = -1;
    assert!(clinical::save(c, stay, bad.clone()).is_err());
    bad.revision = 0;
    bad.id = "invalid".into();
    assert!(clinical::save(c, stay, bad).is_err());
    assert!(clinical::save(c, "missing-stay", entry("exam", "2025-03-19")).is_err());
    let mut outside = entry("sterilization", "2025-01-10");
    outside.external = true;
    outside.note.clear();
    clinical::save(c, stay, outside.clone()).unwrap();
    outside.id = uuid::Uuid::new_v4().to_string();
    outside.on = "2025-03-19".into();
    clinical::save(c, stay, outside).unwrap();
    close(c, stay, "2025-04-01", 0).unwrap();
    clinical::save(c, stay, entry("exam", "2025-04-01")).unwrap();
    assert!(clinical::save(c, stay, entry("exam", "2025-04-02")).is_err());
    assert!(tasks(c, "2025-03-31").is_empty());
}

#[test]
fn worklist_uses_only_recorded_followups_inside_seven_days_and_chains_the_next_control() {
    let dir = tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let r = animal(c, "other", "K");
    let mut parent = entry("contraindication", "2025-03-01");
    parent.external = true;
    parent.due_on = Some("2025-03-28".into());
    clinical::save(c, &r.stay_id, parent.clone()).unwrap();
    clinical::save(c, &r.stay_id, entry("checkup", "2025-03-27")).unwrap();
    assert!(tasks(c, "2025-03-20").is_empty());
    let list = tasks(c, "2025-03-21");
    assert_eq!(list.len(), 1);
    let item = &list[0];
    assert_eq!((&item.stay_id, &item.animal_id), (&r.stay_id, &r.animal_id));
    assert_eq!(item.field.as_ref(), Some(&parent.id));
    assert_eq!(item.kind, "upcoming");
    assert_eq!(item.due_on.as_deref(), Some("2025-03-28"));
    assert_eq!(tasks(c, "2025-03-28")[0].kind, "upcoming");
    assert_eq!(tasks(c, "2025-03-29")[0].kind, "overdue");
    let mut child = checkup(&parent, "2025-03-30");
    child.due_on = Some("2025-04-06".into());
    clinical::save(c, &r.stay_id, child.clone()).unwrap();
    clinical::save(c, &r.stay_id, child.clone()).unwrap();
    assert_eq!(tasks(c, "2025-03-29")[0].field.as_ref(), Some(&parent.id));
    let next = tasks(c, "2025-03-30");
    assert_eq!(next.len(), 1);
    assert_eq!(next[0].field.as_ref(), Some(&child.id));
    let grandchild = checkup(&child, "2025-04-01");
    clinical::save(c, &r.stay_id, grandchild).unwrap();
    assert!(tasks(c, "2025-04-01").is_empty());
}

#[test]
fn rejects_broken_completion_links_and_rolls_back_rejected_corrections() {
    let dir = tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let r = animal(c, "dog", "P");
    let other = animal(c, "dog", "R");
    let stay = &r.stay_id;
    let mut parent = entry("exam", "2025-04-05");
    clinical::save(c, stay, parent.clone()).unwrap();
    assert!(clinical::save(c, stay, checkup(&parent, "2025-04-06")).is_err());
    parent.revision = 1;
    parent.due_on = Some("2025-04-11".into());
    clinical::save(c, stay, parent.clone()).unwrap();
    let mut child = checkup(&parent, "2025-04-06");
    assert!(clinical::save(c, &other.stay_id, child.clone()).is_err());
    let mut before = child.clone();
    before.on = "2025-04-04".into();
    assert!(clinical::save(c, stay, before).is_err());
    let mut wrong = child.clone();
    wrong.kind = "exam".into();
    assert!(clinical::save(c, stay, wrong).is_err());
    let mut outside = child.clone();
    outside.on = "2025-03-19".into();
    outside.external = true;
    assert!(clinical::save(c, stay, outside).is_err());
    let mut unknown = child.clone();
    unknown.follow_up_of = Some(uuid::Uuid::new_v4().to_string());
    assert!(clinical::save(c, stay, unknown).is_err());
    let mut cycle = child.clone();
    cycle.follow_up_of = Some(cycle.id.clone());
    assert!(clinical::save(c, stay, cycle).is_err());
    clinical::save(c, stay, child.clone()).unwrap();
    assert!(clinical::save(c, stay, checkup(&parent, "2025-04-07")).is_err());
    child.revision = 1;
    child.follow_up_of = None;
    assert!(clinical::save(c, stay, child).is_err());
    parent.revision = 2;
    let mut later = parent.clone();
    later.on = "2025-04-07".into();
    assert!(clinical::save(c, stay, later).is_err());
    let mut removed = parent.clone();
    removed.due_on = None;
    assert!(clinical::save(c, stay, removed).is_err());
    parent.note = "Korekta opisu".into();
    clinical::save(c, stay, parent).unwrap();
    assert!(tasks(c, "2025-04-07").is_empty());
}

#[test]
fn admission_birth_and_exit_corrections_respect_only_current_clinical_dates() {
    let dir = tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let r = animal(c, "cat", "K");
    let stay = &r.stay_id;
    let mut outside = entry("sterilization", "2025-03-10");
    outside.external = true;
    let mut inside = entry("exam", "2025-04-01");
    clinical::save(c, stay, outside.clone()).unwrap();
    clinical::save(c, stay, inside.clone()).unwrap();
    assert!(gaps::save_detail(c, stay, "admittedOn", "2025-03-09").is_err());
    assert!(gaps::save_detail(c, stay, "admittedOn", "2025-04-02").is_err());
    let birth = || serde_json::from_value(json!({"bornOn":"2025-03-11"})).unwrap();
    assert!(description::save(c, &r.animal_id, birth(), 0).is_err());
    outside.revision = 1;
    outside.on = "2025-03-11".into();
    clinical::save(c, stay, outside).unwrap();
    description::save(c, &r.animal_id, birth(), 0).unwrap();
    close(c, stay, "2025-04-03", 0).unwrap();
    assert!(close(c, stay, "2025-03-31", 1).is_err());
    inside.revision = 1;
    inside.on = "2025-03-31".into();
    clinical::save(c, stay, inside).unwrap();
    close(c, stay, "2025-03-31", 1).unwrap();
}

#[test]
fn readmission_keeps_old_work_closed_and_routes_new_entries_to_their_own_stays() {
    let dir = tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let r = animal(c, "other", "K");
    let mut prior = entry("deworming", "2025-03-19");
    prior.due_on = Some("2025-03-26".into());
    clinical::save(c, &r.stay_id, prior.clone()).unwrap();
    close(c, &r.stay_id, "2025-03-20", 0).unwrap();
    let mut returning = common::intake("other", "K");
    returning.animal_id = Some(r.animal_id.clone());
    returning.admitted_on = "2025-03-23".into();
    let active = admit(c, returning).unwrap();
    assert!(tasks(c, "2025-03-24").is_empty());
    assert!(clinical::save(c, &active.stay_id, checkup(&prior, "2025-03-24")).is_err());
    let mut current = entry("exam", "2025-03-23");
    current.due_on = Some("2025-03-26".into());
    clinical::save(c, &active.stay_id, current.clone()).unwrap();
    let list = tasks(c, "2025-03-24");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].stay_id, active.stay_id);
    assert_eq!(list[0].field.as_ref(), Some(&current.id));
    let rows = card(c, &active.animal_id).unwrap().clinical;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].stay_id, active.stay_id);
    assert_eq!(rows[1].stay_id, r.stay_id);
}

#[test]
fn schema_enforces_record_ownership_and_rejects_an_altered_clinical_view() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    c.batch_execute("INSERT INTO animals(id,species) VALUES('a','dog'),('b','cat');
        INSERT INTO stays(id,animal_id,admitted_on,request_id) VALUES('s1','a','2025-03-19','r1'),('s2','b','2025-03-19','r2');
        INSERT INTO clinical_records(id,stay_id) VALUES('parent','s1');").unwrap();
    for invalid in [
        "INSERT INTO clinical_records(id,stay_id) VALUES('orphan','missing')",
        "INSERT INTO clinical_records(id,stay_id,follow_up_of) VALUES('other','s2','parent')",
        "INSERT INTO clinical_records(id,stay_id,follow_up_of) VALUES('orphan','s1','missing')",
        "INSERT INTO clinical_revisions(id,revision,kind,occurred_on,note,external) VALUES('missing',1,'exam','2025-03-19','Opis',0)",
    ] {
        assert!(c.batch_execute(invalid).is_err());
    }
    c.batch_execute(
        "DROP VIEW current_clinical_entries; CREATE VIEW current_clinical_entries AS SELECT 1;",
    )
    .unwrap();
    drop(c);
    assert!(db::open(dir.path()).is_err());
}

#[test]
fn failed_revision_insert_rolls_back_the_new_identity_and_allows_retry() {
    let dir = tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let r = animal(c, "other", "K");
    let visit = entry("exam", "2025-03-19");
    c.batch_execute(
        "CREATE TEMP TRIGGER fail_revision BEFORE INSERT ON clinical_revisions
                     BEGIN SELECT RAISE(FAIL, 'test write failure'); END;",
    )
    .unwrap();
    assert!(clinical::save(c, &r.stay_id, visit.clone()).is_err());
    c.batch_execute("DROP TRIGGER fail_revision").unwrap();
    clinical::save(c, &r.stay_id, visit).unwrap();
    assert_eq!(card(c, &r.animal_id).unwrap().clinical.len(), 1);
}

#[test]
fn simultaneous_completion_from_two_connections_records_one_checkup() {
    use std::{sync::Barrier, thread};
    let dir = tempdir().unwrap();
    let mut first = db::open(dir.path()).unwrap();
    let mut second = db::open(dir.path()).unwrap();
    let r = animal(&mut first, "other", "K");
    let mut parent = entry("exam", "2025-03-19");
    parent.due_on = Some("2025-03-27".into());
    clinical::save(&mut first, &r.stay_id, parent.clone()).unwrap();
    let start = Barrier::new(2);
    let complete = |c: &mut SqliteConnection| {
        let control = checkup(&parent, "2025-03-27");
        start.wait();
        clinical::save(c, &r.stay_id, control)
    };
    thread::scope(|s| {
        let one = s.spawn(|| complete(&mut first));
        let two = complete(&mut second);
        assert_ne!(one.join().unwrap().is_ok(), two.is_ok());
    });
    let rows = card(&mut first, &r.animal_id).unwrap().clinical;
    assert_eq!(rows.len(), 2);
    assert!(tasks(&mut first, "2025-03-27").is_empty());
}

#[test]
fn voided_checkup_reopens_only_its_parent_and_preserves_audited_revisions() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let r = animal(&mut c, "dog", "P");
    let other = animal(&mut c, "cat", "K");
    let stay = &r.stay_id;
    let mut parent = entry("treatment", "2025-03-19");
    parent.due_on = Some("2025-03-25".into());
    clinical::save(&mut c, stay, parent.clone()).unwrap();
    let mut child = checkup(&parent, "2025-03-26");
    child.due_on = Some("2025-03-28".into());
    clinical::save(&mut c, stay, child.clone()).unwrap();
    child.revision = 1;
    child.note = "Opis po korekcie".into();
    clinical::save(&mut c, stay, child.clone()).unwrap();
    let grandchild = checkup(&child, "2025-03-28");
    clinical::save(&mut c, stay, grandchild.clone()).unwrap();
    assert!(clinical::void_followup(&mut c, stay, &parent.id, 1).is_err());
    assert!(clinical::void_followup(&mut c, stay, &child.id, 2).is_err());
    assert!(clinical::void_followup(&mut c, &other.stay_id, &grandchild.id, 1).is_err());
    assert!(tasks(&mut c, "2025-03-28").is_empty());
    clinical::void_followup(&mut c, stay, &grandchild.id, 1).unwrap();
    assert_eq!(
        tasks(&mut c, "2025-03-28")[0].field.as_ref(),
        Some(&child.id)
    );
    assert!(clinical::void_followup(&mut c, stay, &child.id, 1).is_err());
    clinical::void_followup(&mut c, stay, &child.id, 2).unwrap();
    clinical::void_followup(&mut c, stay, &child.id, 2).unwrap();
    assert!(clinical::void_followup(&mut c, stay, &child.id, 1).is_err());
    let open = tasks(&mut c, "2025-03-28");
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].field.as_ref(), Some(&parent.id));
    assert_eq!(open[0].kind, "overdue");
    assert!(clinical::save(&mut c, stay, checkup(&child, "2025-03-28")).is_err());
    child.revision = 3;
    assert!(clinical::save(&mut c, stay, child.clone()).is_err());
    let replacement = checkup(&parent, "2025-03-24");
    clinical::save(&mut c, stay, replacement.clone()).unwrap();
    clinical::void_followup(&mut c, stay, &child.id, 2).unwrap();
    assert!(tasks(&mut c, "2025-03-28").is_empty());
    close(&mut c, stay, "2025-03-24", 0).unwrap();
    drop(c);
    let mut c = db::open(dir.path()).unwrap();
    let rows = card(&mut c, &r.animal_id).unwrap().clinical;
    assert_eq!(rows.len(), 4);
    let voided = rows.iter().find(|r| r.input.id == child.id).unwrap();
    assert!(voided.voided);
    assert_eq!(voided.input.revision, 3);
    assert_eq!(voided.input.note, "Opis po korekcie");
    assert!(
        !rows
            .iter()
            .find(|r| r.input.id == replacement.id)
            .unwrap()
            .voided
    );
    use ewidencja::schema::clinical_revisions as v;
    let revisions = v::table
        .filter(v::id.eq(&child.id))
        .order(v::revision)
        .select((v::revision, v::note, v::voided))
        .load::<(i32, String, bool)>(&mut c)
        .unwrap();
    assert_eq!(
        revisions,
        [
            (1, "Zapis lekarza".into(), false),
            (2, "Opis po korekcie".into(), false),
            (3, "Opis po korekcie".into(), true)
        ]
    );
}

#[test]
fn simultaneous_void_requests_retry_the_same_single_revision() {
    use std::{sync::Barrier, thread};
    let dir = tempdir().unwrap();
    let mut first = db::open(dir.path()).unwrap();
    let mut second = db::open(dir.path()).unwrap();
    let r = animal(&mut first, "other", "K");
    let mut parent = entry("exam", "2025-03-19");
    parent.due_on = Some("2025-03-27".into());
    clinical::save(&mut first, &r.stay_id, parent.clone()).unwrap();
    let child = checkup(&parent, "2025-03-26");
    clinical::save(&mut first, &r.stay_id, child.clone()).unwrap();
    let barrier = Barrier::new(2);
    let undo = |c: &mut SqliteConnection| {
        barrier.wait();
        clinical::void_followup(c, &r.stay_id, &child.id, 1)
    };
    thread::scope(|s| {
        let one = s.spawn(|| undo(&mut first));
        undo(&mut second).unwrap();
        one.join().unwrap().unwrap();
    });
    let row = card(&mut first, &r.animal_id)
        .unwrap()
        .clinical
        .into_iter()
        .find(|r| r.input.id == child.id)
        .unwrap();
    assert!(row.voided);
    assert_eq!(row.input.revision, 2);
    assert_eq!(
        tasks(&mut first, "2025-03-27")[0].field.as_ref(),
        Some(&parent.id)
    );
}
