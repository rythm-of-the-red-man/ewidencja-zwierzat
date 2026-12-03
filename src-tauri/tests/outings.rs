mod common;
use diesel::{connection::SimpleConnection, prelude::*};
use diesel_migrations::{embed_migrations, EmbeddedMigrations, MigrationHarness};
use ewidencja::db;

#[test]
fn upgrade_preserves_stays_and_initializes_an_empty_register() {
    const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(db::FILENAME);
    let mut previous = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
    for _ in 0..17 {
        previous.run_next_migration(MIGRATIONS).unwrap();
    }
    previous.batch_execute("INSERT INTO animals(id,species) VALUES('dog','dog');
        INSERT INTO stays(id,animal_id,request_id,admitted_on) VALUES('old','dog','old-request','2024-01-01');").unwrap();
    drop(previous);
    let mut c = db::open(dir.path()).unwrap();
    #[derive(QueryableByName)]
    struct Count {
        #[diesel(sql_type=diesel::sql_types::BigInt)]
        n: i64,
    }
    let count = |c: &mut SqliteConnection, query| {
        diesel::sql_query(query).get_result::<Count>(c).unwrap().n
    };
    assert_eq!(
        count(&mut c, "SELECT COUNT(*) AS n FROM stays WHERE id='old'"),
        1
    );
    assert_eq!(
        count(&mut c, "SELECT COUNT(*) AS n FROM current_outings"),
        0
    );
    c.batch_execute("DROP VIEW current_outings").unwrap();
    drop(c);
    assert!(db::open(dir.path()).is_err());
}

use ewidencja::{
    admission::{admit, fill_identity},
    gaps, outings, stay_exit,
};

fn request() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn finish(c: &mut SqliteConnection, stay: &str, day: &str, revision: i32) -> db::Result<()> {
    let exit =
        serde_json::from_value(serde_json::json!({"reason":"release", "endedOn":day})).unwrap();
    stay_exit::save(c, stay, exit, revision)
}

#[test]
fn retry_matches_the_original_group_even_after_corrections_and_reopening() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let dog = admit(&mut c, common::intake("dog", "")).unwrap();
    let other = admit(&mut c, common::intake("dog", "P-2")).unwrap();
    let batch = request();
    let mut group = vec![dog.stay_id.clone(), other.stay_id.clone()];
    outings::save(&mut c, &batch, "2024-12-02", "walk", &group).unwrap();
    let entry = outings::for_stay(&mut c, &dog.stay_id)
        .unwrap()
        .pop()
        .unwrap();
    assert_eq!(entry.animal_id, dog.animal_id);
    assert_eq!(entry.registry_number, None);
    assert_eq!(entry.revision, 1);
    fill_identity(&mut c, &dog.animal_id, Some("Figa"), Some("P-1"), false).unwrap();
    finish(&mut c, &dog.stay_id, "2024-12-05", 0).unwrap();
    outings::correct(&mut c, &entry.id, 1, "2024-12-05", "run", false).unwrap();
    // A conflicting change from an old form cannot override revision 2.
    assert!(outings::correct(&mut c, &entry.id, 1, "2024-12-03", "walk", false).is_err());
    drop(c);
    let mut c = db::open(dir.path()).unwrap();
    group.reverse();
    outings::save(&mut c, &batch, "2024-12-02", "walk", &group).unwrap();
    assert!(outings::save(&mut c, &batch, "2024-12-05", "walk", &group).is_err());
    assert!(outings::save(&mut c, &batch, "2024-12-02", "run", &group).is_err());
    assert!(outings::save(&mut c, &batch, "2024-12-02", "walk", &group[..1]).is_err());
    let corrected = outings::list(&mut c, "2024-12-05", "2024-12-05").unwrap();
    assert_eq!(corrected.len(), 1);
    assert_eq!(
        serde_json::to_value(&corrected[0]).unwrap(),
        serde_json::json!({
            "id": entry.id, "animalId": dog.animal_id, "stayId": dog.stay_id,
            "registryNumber":"P-1","name":"Figa","day":"2024-12-05","kind":"run","revision":2
        })
    );
    assert!(outings::correct(&mut c, &entry.id, 2, "2024-12-06", "run", false).is_err());
    outings::correct(&mut c, &entry.id, 2, "2024-12-05", "run", true).unwrap();
    outings::save(&mut c, &batch, "2024-12-02", "walk", &group).unwrap();
    assert!(outings::for_stay(&mut c, &dog.stay_id).unwrap().is_empty());
    assert_eq!(
        outings::list(&mut c, "2024-12-02", "2024-12-05")
            .unwrap()
            .len(),
        1
    );
    use ewidencja::schema::outing_revisions as versions;
    assert_eq!(
        versions::table
            .filter(versions::id.eq(entry.id))
            .order(versions::revision)
            .select((versions::day, versions::voided))
            .load::<(String, bool)>(&mut c)
            .unwrap(),
        vec![
            ("2024-12-02".into(), false),
            ("2024-12-05".into(), false),
            ("2024-12-05".into(), true)
        ]
    );
}

#[test]
fn candidates_and_weekly_counts_follow_the_dog_across_stays_but_each_entry_keeps_its_stay() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let mut intake = common::intake("dog", "P-1");
    intake.housing = Some("Boks B".into());
    let old = admit(c, intake).unwrap();
    let cat = admit(c, common::intake("cat", "K-1")).unwrap();
    let old_only = std::slice::from_ref(&old.stay_id);
    finish(c, &old.stay_id, "2024-12-04", 0).unwrap();
    let mut intake = common::intake("dog", "");
    intake.animal_id = Some(old.animal_id.clone());
    intake.admitted_on = "2024-12-04".into();
    let back = admit(c, intake).unwrap();
    assert!(outings::save(
        c,
        &request(),
        "2024-12-04",
        "walk",
        &[old.stay_id.clone(), back.stay_id.clone()]
    )
    .is_err());
    assert!(outings::for_stay(c, &old.stay_id).unwrap().is_empty());
    let pending = request();
    for invalid in [
        vec![old.stay_id.clone(), cat.stay_id],
        vec![old.stay_id.clone(), old.stay_id.clone()],
        vec![old.stay_id.clone(), "unknown".into()],
        vec![],
    ] {
        assert!(outings::save(c, &pending, "2024-12-02", "walk", &invalid).is_err());
    }
    assert!(outings::list(c, "2024-11-29", "2024-12-09")
        .unwrap()
        .is_empty());
    outings::save(c, &pending, "2024-12-01", "walk", old_only).unwrap(); // Previous Sunday
    outings::save(c, &request(), "2024-12-02", "walk", old_only).unwrap();
    outings::save(c, &request(), "2024-12-02", "walk", old_only).unwrap();
    outings::save(
        c,
        &request(),
        "2024-12-08",
        "run",
        std::slice::from_ref(&back.stay_id),
    )
    .unwrap();
    outings::save(
        c,
        &request(),
        "2024-12-09",
        "walk",
        std::slice::from_ref(&back.stay_id),
    )
    .unwrap();
    let both = outings::candidates(c, "2024-12-04").unwrap();
    assert_eq!(both.len(), 2);
    assert!(both
        .iter()
        .all(|d| d.animal_id == old.animal_id && d.weekly_count == 3 && d.in_quarantine));
    let before = outings::candidates(c, "2024-12-03").unwrap();
    assert_eq!(before.len(), 1);
    assert_eq!(before[0].stay_id, old.stay_id);
    assert_eq!(before[0].housing.as_deref(), Some("Boks B"));
    assert_eq!(before[0].ended_on.as_deref(), Some("2024-12-04"));
    let later = outings::candidates(c, "2024-12-20").unwrap();
    assert_eq!(later.len(), 1);
    assert_eq!(later[0].stay_id, back.stay_id);
    assert!(!later[0].in_quarantine);
    assert_eq!(later[0].weekly_count, 0);
    assert_eq!(outings::for_stay(c, &old.stay_id).unwrap().len(), 3);
    assert_eq!(outings::for_stay(c, &back.stay_id).unwrap().len(), 2);
}

#[test]
fn only_actual_valid_dates_inside_the_stay_can_be_recorded_or_kept_after_edits() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let dog = admit(c, common::intake("dog", "D")).unwrap();
    let group = std::slice::from_ref(&dog.stay_id);
    for invalid in ["2024-11-28", "2024-11-31", "9999-12-30", "2024-2-2"] {
        assert!(outings::save(c, &request(), invalid, "walk", group).is_err());
    }
    assert!(outings::save(c, "foo", "2024-11-29", "walk", group).is_err());
    assert!(outings::save(c, &request(), "2024-11-29", "unknown", group).is_err());
    assert!(outings::list(c, "2024-12-01", "2024-11-29").is_err());
    assert!(outings::list(c, "2024-11-31", "2024-12-01").is_err());
    outings::save(c, &request(), "2024-12-02", "walk", group).unwrap();
    assert!(finish(c, &dog.stay_id, "2024-12-01", 0).is_err());
    assert!(gaps::save_detail(c, &dog.stay_id, "admittedOn", "2024-12-03").is_err());
    finish(c, &dog.stay_id, "2024-12-04", 0).unwrap();
    assert!(outings::save(c, &request(), "2024-12-05", "run", group).is_err());
    let e = &outings::for_stay(c, &dog.stay_id).unwrap()[0];
    outings::correct(c, &e.id, 1, "2024-12-04", "run", false).unwrap();
    gaps::save_detail(c, &dog.stay_id, "admittedOn", "2024-12-03").unwrap();
    assert!(finish(c, &dog.stay_id, "2024-12-03", 1).is_err());
    outings::correct(c, &e.id, 2, "2024-12-04", "run", true).unwrap();
    finish(c, &dog.stay_id, "2024-12-03", 1).unwrap();
    assert_eq!(
        outings::candidates(c, "2024-12-03").unwrap()[0].weekly_count,
        0
    );
}
