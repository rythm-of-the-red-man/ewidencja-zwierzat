use diesel::{connection::SimpleConnection, prelude::*};
use diesel_migrations::{embed_migrations, MigrationHarness};
use ewidencja::db;
use std::fs;
use tempfile::tempdir;

fn foster_v25(dir: &std::path::Path, legacy: bool) -> SqliteConnection {
    let path = dir.join(db::FILENAME);
    let mut c = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
    const MIGRATIONS: diesel_migrations::EmbeddedMigrations = embed_migrations!("migrations");
    for _ in 0..24 {
        c.run_next_migration(MIGRATIONS).unwrap();
    }
    if legacy {
        c.batch_execute(include_str!("../compat/0025_foster_without_voided.sql"))
            .unwrap();
        c.batch_execute("INSERT INTO __diesel_schema_migrations(version) VALUES('0025')")
            .unwrap();
    } else {
        c.run_next_migration(MIGRATIONS).unwrap();
    }
    c.batch_execute(
        "INSERT INTO animals(id,species,name) VALUES('a','dog','Figa');
         INSERT INTO stays(id,animal_id,admitted_on,request_id) VALUES('s','a','2025-01-01','r');
         INSERT INTO foster_placements(id,revision,stay_id,started_on,returned_on,caregiver_name,
            caregiver_surname,caregiver_address,recorded_at) VALUES
            ('f',1,'s','2025-01-22',NULL,'Anna','Test','Testowa 1','2025-01-22T09:00:00Z'),
            ('f',2,'s','2025-01-22','2025-01-25','Maria','Test','Testowa 2','2025-01-25T11:00:00Z');",
    ).unwrap();
    c
}

#[test]
fn upgrades_legacy_foster_v25_without_losing_revisions() {
    use ewidencja::schema::foster_placements::dsl::*;
    let dir = tempdir().unwrap();
    drop(foster_v25(dir.path(), true));
    let mut c = db::open(dir.path()).unwrap();
    let rows = foster_placements
        .order(revision)
        .select((revision, caregiver_name, returned_on, recorded_at, voided))
        .load::<(i32, Option<String>, Option<String>, String, bool)>(&mut c)
        .unwrap();
    assert_eq!(
        rows,
        vec![
            (
                1,
                Some("Anna".into()),
                None,
                "2025-01-22T09:00:00Z".into(),
                false
            ),
            (
                2,
                Some("Maria".into()),
                Some("2025-01-25".into()),
                "2025-01-25T11:00:00Z".into(),
                false
            ),
        ]
    );
    drop(c);
    let mut reopened = db::open(dir.path()).unwrap();
    assert_eq!(
        ewidencja::admission::list(&mut reopened, "").unwrap().len(),
        1
    );
}

#[test]
fn released_foster_v25_preserves_withdrawals() {
    use ewidencja::schema::foster_placements::dsl::*;
    let dir = tempdir().unwrap();
    let mut c = foster_v25(dir.path(), false);
    c.batch_execute("UPDATE foster_placements SET voided=1 WHERE revision=2")
        .unwrap();
    drop(c);
    let mut c = db::open(dir.path()).unwrap();
    assert!(foster_placements
        .filter(revision.eq(2))
        .select(voided)
        .first::<bool>(&mut c)
        .unwrap());
}

#[test]
fn unknown_foster_v25_is_never_rebuilt() {
    let dir = tempdir().unwrap();
    let mut c = foster_v25(dir.path(), true);
    c.batch_execute("ALTER TABLE foster_placements ADD COLUMN unexpected TEXT")
        .unwrap();
    drop(c);
    let path = dir.path().join(db::FILENAME);
    let before = fs::read(&path).unwrap();
    assert!(db::open(dir.path()).is_err());
    assert_eq!(before, fs::read(&path).unwrap());
}

fn old(dir: &std::path::Path) {
    let path = dir.join(db::FILENAME);
    let mut c = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
    c.batch_execute(include_str!("../migrations/0001_admissions/up.sql"))
        .unwrap();
    c.batch_execute("CREATE TABLE __diesel_schema_migrations(version VARCHAR(50) PRIMARY KEY NOT NULL,run_on TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP); INSERT INTO __diesel_schema_migrations(version) VALUES('0001'); INSERT INTO animals(id,species,species_name) VALUES('a','dog',NULL),('b','cat',NULL),('c','other','królik'); INSERT INTO stays(id,animal_id,request_id,admitted_on) VALUES('s1','a','r1','2024-11-29'),('s2','b','r2','2024-11-29'),('s3','c','r3','2024-11-29');").unwrap();
}
#[test]
fn migrates_a_real_older_file_and_discards_interrupted_work() {
    let dir = tempdir().unwrap();
    old(dir.path());
    fs::write(dir.path().join("migration.work"), b"interrupted").unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let items = ewidencja::admission::list(&mut c, "").unwrap();
    assert_eq!(items.len(), 3);
    let rabbit = ewidencja::admission::card(&mut c, "c").unwrap();
    assert_eq!(rabbit.animal.species_label, "królik");
    assert_eq!(rabbit.stays[0].id, "s3");
    assert_eq!(rabbit.stays[0].admitted_on, "2024-11-29");
    assert_eq!(
        items.iter().filter(|r| r.missing_photo.is_some()).count(),
        3
    );
}
#[test]
fn unknown_history_and_unsuccessful_migration_preserve_original_bytes() {
    for sql in [
        "INSERT INTO __diesel_schema_migrations(version) VALUES('0900')",
        "CREATE TABLE photos(x INT)",
        "PRAGMA application_id=0",
        "ALTER TABLE stays DROP COLUMN municipality",
    ] {
        let dir = tempdir().unwrap();
        old(dir.path());
        let path = dir.path().join(db::FILENAME);
        let mut c = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
        c.batch_execute(sql).unwrap();
        drop(c);
        let before = fs::read(&path).unwrap();
        assert!(db::open(dir.path()).is_err());
        assert_eq!(before, fs::read(&path).unwrap());
    }
}

#[test]
fn opens_after_a_crash_during_photo_write() {
    const CHILD: &str = "EWIDENCJA_TEST_CRASH_DB";
    if let Some(path) = std::env::var_os(CHILD) {
        let mut c = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
        c.batch_execute("PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL; PRAGMA cache_size=3; BEGIN IMMEDIATE; UPDATE animals SET name='unsaved'; INSERT INTO photos (animal_id,original,media_type,preview) VALUES('c',zeroblob(4194304),'image/png',X'00');").unwrap();
        std::process::exit(42);
    }
    let dir = tempdir().unwrap();
    old(dir.path());
    drop(db::open(dir.path()).unwrap());
    let db_path = dir.path().join(db::FILENAME);
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .arg("--exact")
        .arg("opens_after_a_crash_during_photo_write")
        .env(CHILD, &db_path)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(42));
    assert!(
        dir.path()
            .join(format!("{}-journal", db::FILENAME))
            .metadata()
            .unwrap()
            .len()
            > 512
    );
    let mut c = db::open(dir.path()).unwrap();
    let card = ewidencja::admission::card(&mut c, "c").unwrap();
    assert!(card.animal.name.is_none());
    assert!(card.photo_preview.is_none());
    assert_eq!(card.stays[0].id, "s3");
}

#[test]
fn version_010_keeps_legacy_sender_and_photo_without_guessing_source() {
    let dir = tempdir().unwrap();
    old(dir.path());
    let path = dir.path().join(db::FILENAME);
    let mut old = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
    old.batch_execute(include_str!("../migrations/0002_photos/up.sql"))
        .unwrap();
    old.batch_execute("INSERT INTO __diesel_schema_migrations(version) VALUES('0002');
        UPDATE animals SET registry_number='EW-000001' WHERE id='a';
        UPDATE stays SET housing='K-12', sender_name='Straż Miejska', sender_address='Rynek 1', municipality='Gmina A' WHERE id='s1';
        INSERT INTO photos(animal_id,original,media_type,preview) VALUES('a',X'CAFE','image/png',X'BA');").unwrap();
    drop(old);
    let mut upgraded = db::open(dir.path()).unwrap();
    let card = ewidencja::admission::card(&mut upgraded, "a").unwrap();
    assert_eq!(card.animal.registry_number.as_deref(), Some("EW-000001"));
    let visit = &card.stays[0];
    assert_eq!(visit.housing.as_deref(), Some("K-12"));
    assert_eq!(visit.sender_name.as_deref(), Some("Straż Miejska"));
    assert_eq!(visit.sender_address.as_deref(), Some("Rynek 1"));
    assert_eq!(visit.municipality.as_deref(), Some("Gmina A"));
    assert!(visit.sender_kind.is_none() && visit.arrival_note.is_none());
    use ewidencja::schema::photos;
    assert_eq!(
        photos::table
            .find("a")
            .select(photos::original)
            .first::<Vec<u8>>(&mut upgraded)
            .unwrap(),
        [0xCA, 0xFE]
    );
    assert_eq!(
        ewidencja::admission::suggest_number(&mut upgraded).unwrap(),
        "EW-000002"
    );
}

#[test]
fn upgrades_012_and_resolves_a_returning_animals_work_in_the_right_stay() {
    use chrono::NaiveDate;
    use ewidencja::{admission, care, gaps, worklist};
    let dir = tempdir().unwrap();
    old(dir.path());
    let path = dir.path().join(db::FILENAME);
    let mut previous = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
    previous
        .batch_execute(include_str!("../migrations/0002_photos/up.sql"))
        .unwrap();
    previous
        .batch_execute(include_str!(
            "../migrations/0003_handover_and_number/up.sql"
        ))
        .unwrap();
    previous.batch_execute("INSERT INTO __diesel_schema_migrations(version) VALUES('0002'), ('0003');
        UPDATE stays SET ended_on='2024-12-30',housing='D-5' WHERE id='s1';
        UPDATE animals SET chip='stary-numer' WHERE id='b';
        INSERT INTO stays(id,animal_id,request_id,admitted_on) VALUES('return','a','r4','2025-01-01');").unwrap();
    drop(previous);
    let mut connection = db::open(dir.path()).unwrap();
    let date = |m, d| NaiveDate::from_ymd_opt(2025, m, d).unwrap();
    let issues = |c: &mut SqliteConnection, day| worklist::list(c, day).unwrap();
    let first = issues(&mut connection, date(1, 2));
    assert!(first
        .iter()
        .any(|i| i.stay_id == "return" && i.target == "housing"));
    assert!(first
        .iter()
        .any(|i| i.animal_id == "c" && i.target == "housing"));
    assert!(first.iter().all(|i| i.due_on.is_none()));
    let migrated = care::read(&mut connection, "s2").unwrap();
    assert_eq!(
        migrated.input.admission_chip.as_deref(),
        Some("stary-numer")
    );
    assert!(migrated.input.chip_status.is_none() && migrated.due_on.is_none());
    gaps::save_detail(&mut connection, "return", "housing", "K-19").unwrap();
    let mut facts = care::read(&mut connection, "return").unwrap().input;
    facts.started_on = Some("2025-01-01".into());
    facts.ended_on = Some("2025-01-21".into());
    facts.chip_status = Some("missing".into());
    care::save(&mut connection, "return", facts).unwrap();
    let next = issues(&mut connection, date(1, 25));
    assert!(!next
        .iter()
        .any(|i| i.stay_id == "return" && i.target == "housing"));
    assert!(next.iter().any(|i| i.stay_id == "return"
        && i.kind == "upcoming"
        && i.due_on.as_deref() == Some("2025-01-28")));
    let mut marked = care::read(&mut connection, "return").unwrap().input;
    marked.marked_on = Some("2025-01-27".into());
    marked.marked_number = Some("616000000000001".into());
    care::save(&mut connection, "return", marked).unwrap();
    drop(connection);
    let mut reopened = db::open(dir.path()).unwrap();
    assert_eq!(
        care::read(&mut reopened, "return")
            .unwrap()
            .due_on
            .as_deref(),
        Some("2025-01-28")
    );
    assert!(!issues(&mut reopened, date(1, 30))
        .iter()
        .any(|i| i.stay_id == "return" && i.target == "chip"));
    let animal = admission::list(&mut reopened, "616000000000001").unwrap();
    assert_eq!(animal.len(), 1);
    let card = admission::card(&mut reopened, &animal[0].animal_id).unwrap();
    assert_eq!(
        card.stays
            .iter()
            .find(|s| s.id == "s1")
            .unwrap()
            .housing
            .as_deref(),
        Some("D-5")
    );
    assert_eq!(
        card.stays
            .iter()
            .find(|s| s.id == "return")
            .unwrap()
            .housing
            .as_deref(),
        Some("K-19")
    );
}

#[test]
fn version_021_keeps_vet_instructions_and_completed_marking_when_adding_appointments() {
    use ewidencja::care;
    let dir = tempdir().unwrap();
    old(dir.path());
    let path = dir.path().join(db::FILENAME);
    let mut previous = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
    for migration in [
        include_str!("../migrations/0002_photos/up.sql"),
        include_str!("../migrations/0003_handover_and_number/up.sql"),
        include_str!("../migrations/0004_care/up.sql"),
        include_str!("../migrations/0005_stay_detail_history/up.sql"),
    ] {
        previous.batch_execute(migration).unwrap();
    }
    previous.batch_execute("INSERT INTO __diesel_schema_migrations(version) VALUES('0002'), ('0003'), ('0004'), ('0005');
        UPDATE stay_care SET chip_status='missing', started_on='2024-11-29', ended_on='2024-12-17', vet_note='Po kontroli', vet_due_on='2025-01-02' WHERE stay_id='s1';
        UPDATE stay_care SET chip_status='noncompliant', marked_on='2024-12-15', marked_number='616000000000001' WHERE stay_id='s2';
        INSERT INTO animals(id,species,name) VALUES('d','dog','Azor');
        INSERT INTO stays(id,animal_id,request_id,admitted_on) VALUES('s4','d','r4','2024-12-01');
        UPDATE stay_care SET chip_status='missing', started_on='2024-12-01', ended_on='2024-12-18' WHERE stay_id='s4';").unwrap();
    drop(previous);

    let mut conn = db::open(dir.path()).unwrap();
    let dog = care::read(&mut conn, "s1").unwrap();
    assert_eq!(dog.input.vet_note.as_deref(), Some("Po kontroli"));
    assert_eq!(dog.due_on.as_deref(), Some("2025-01-02"));
    assert_eq!(dog.planned_on.as_deref(), Some("2025-01-02"));
    assert_eq!(dog.standard_due_on.as_deref(), Some("2024-12-24"));
    assert!(
        dog.input.booked_on.is_none() && !dog.input.awaiting_vet && dog.input.marked_on.is_none()
    );
    let unmarked = care::read(&mut conn, "s4").unwrap();
    assert_eq!(unmarked.planned_on.as_deref(), Some("2024-12-25"));
    assert!(
        unmarked.input.booked_on.is_none()
            && unmarked.input.marked_on.is_none()
            && unmarked.input.marked_number.is_none()
    );
    let cat = care::read(&mut conn, "s2").unwrap();
    assert_eq!(cat.input.marked_on.as_deref(), Some("2024-12-15"));
    assert_eq!(cat.input.marked_number.as_deref(), Some("616000000000001"));
    assert!(cat.input.booked_on.is_none() && !cat.input.awaiting_vet);
}

#[test]
fn upgrading_022_fills_only_missing_quarantine_dates_for_open_dog_and_cat_stays() {
    use ewidencja::care;
    let dir = tempdir().unwrap();
    old(dir.path());
    let path = dir.path().join(db::FILENAME);
    let mut previous = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
    for migration in [
        include_str!("../migrations/0002_photos/up.sql"),
        include_str!("../migrations/0003_handover_and_number/up.sql"),
        include_str!("../migrations/0004_care/up.sql"),
        include_str!("../migrations/0005_stay_detail_history/up.sql"),
        include_str!("../migrations/0006_chip_appointments/up.sql"),
    ] {
        previous.batch_execute(migration).unwrap();
    }
    previous.batch_execute("
        INSERT INTO __diesel_schema_migrations(version) VALUES('0002'), ('0003'), ('0004'), ('0005'), ('0006');
        UPDATE stay_care SET chip_status='missing' WHERE stay_id='s1';
        UPDATE stay_care SET started_on='2024-12-02' WHERE stay_id='s2';
        INSERT INTO animals(id,species) VALUES('d','dog'),('e','cat'),('f','dog');
        INSERT INTO stays(id,animal_id,request_id,admitted_on,ended_on) VALUES
            ('closed','d','r4','2024-11-01','2024-11-08'),
            ('long','e','r5','2024-11-01',NULL),
            ('edited','f','r6','2024-11-01',NULL);
        UPDATE stay_care SET started_on='2024-11-01' WHERE stay_id='long';
        INSERT INTO quarantine_observations(stay_id,observed_on,note) VALUES ('long','2024-11-20','Wciąż w kwarantannie');
        UPDATE stay_care SET started_on='2024-11-02',ended_on='2024-11-25',chip_status='missing',booked_on='2024-11-30' WHERE stay_id='edited';
    ").unwrap();
    drop(previous);
    let mut c = db::open(dir.path()).unwrap();
    let dog = care::read(&mut c, "s1").unwrap();
    assert_eq!(dog.input.started_on.as_deref(), Some("2024-11-29"));
    assert_eq!(dog.input.ended_on.as_deref(), Some("2024-12-14"));
    assert_eq!(dog.planned_on.as_deref(), Some("2024-12-21"));
    let cat = care::read(&mut c, "s2").unwrap().input;
    assert_eq!(cat.started_on.as_deref(), Some("2024-12-02"));
    assert_eq!(cat.ended_on.as_deref(), Some("2024-12-17"));
    for id in ["s3", "closed"] {
        let input = care::read(&mut c, id).unwrap().input;
        assert!(input.started_on.is_none() && input.ended_on.is_none());
    }
    let long = care::read(&mut c, "long").unwrap().input;
    assert_eq!(long.started_on.as_deref(), Some("2024-11-01"));
    assert!(long.ended_on.is_none());
    assert_eq!(long.observations[0].on, "2024-11-20");
    let edited = care::read(&mut c, "edited").unwrap();
    assert_eq!(edited.input.started_on.as_deref(), Some("2024-11-02"));
    assert_eq!(edited.input.ended_on.as_deref(), Some("2024-11-25"));
    assert_eq!(edited.planned_on.as_deref(), Some("2024-11-30"));
}

#[test]
fn version_024_keeps_existing_municipality_and_history_when_enabling_corrections() {
    use ewidencja::{
        gaps,
        schema::{stay_detail_history as history, stays},
    };
    let dir = tempdir().unwrap();
    old(dir.path());
    let path = dir.path().join(db::FILENAME);
    let mut previous = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
    for migration in [
        include_str!("../migrations/0002_photos/up.sql"),
        include_str!("../migrations/0003_handover_and_number/up.sql"),
        include_str!("../migrations/0004_care/up.sql"),
        include_str!("../migrations/0005_stay_detail_history/up.sql"),
        include_str!("../migrations/0006_chip_appointments/up.sql"),
        include_str!("../migrations/0007_quarantine_schedule/up.sql"),
    ] {
        previous.batch_execute(migration).unwrap();
    }
    previous.batch_execute("
        INSERT INTO __diesel_schema_migrations(version) VALUES('0002'),('0003'),('0004'),('0005'),('0006'),('0007');
        UPDATE stays SET municipality='Hel', capture_confirmed=1, housing='K-1' WHERE id='s1';
        UPDATE stays SET housing='K-2' WHERE id='s1';
    ").unwrap();
    drop(previous);
    let mut c = db::open(dir.path()).unwrap();
    let details = stays::table
        .find("s1")
        .select((stays::municipality, stays::capture_confirmed))
        .first::<(Option<String>, bool)>(&mut c)
        .unwrap();
    assert_eq!(details, (Some("Hel".into()), true));
    gaps::save_detail(&mut c, "s1", "municipality", "Puck").unwrap();
    let old_values = history::table
        .filter(history::stay_id.eq("s1"))
        .order(history::id)
        .select((history::housing, history::municipality))
        .load::<(Option<String>, Option<String>)>(&mut c)
        .unwrap();
    assert_eq!(
        old_values,
        [
            (None, None),
            (Some("K-1".into()), None),
            (Some("K-2".into()), Some("Hel".into()))
        ]
    );
}

#[test]
fn version_025_recognizes_each_quarantine_boundary_before_correcting_admission() {
    use ewidencja::{care, gaps, schema::stay_detail_history as history};
    let dir = tempdir().unwrap();
    old(dir.path());
    let path = dir.path().join(db::FILENAME);
    let mut previous = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
    for migration in [
        include_str!("../migrations/0002_photos/up.sql"),
        include_str!("../migrations/0003_handover_and_number/up.sql"),
        include_str!("../migrations/0004_care/up.sql"),
        include_str!("../migrations/0005_stay_detail_history/up.sql"),
        include_str!("../migrations/0006_chip_appointments/up.sql"),
        include_str!("../migrations/0007_quarantine_schedule/up.sql"),
        include_str!("../migrations/0008_municipality_history/up.sql"),
    ] {
        previous.batch_execute(migration).unwrap();
    }
    previous.batch_execute(r#"
        INSERT INTO __diesel_schema_migrations(version) VALUES ('0002'),('0003'),('0004'),('0005'),('0006'),('0007'),('0008');
        UPDATE stay_care SET chip_status='missing' WHERE stay_id IN ('s1','s2');
        INSERT INTO care_history(stay_id,previous_data) VALUES
            ('s1','{"startedOn":"2024-11-29","endedOn":"2024-12-14"}'),
            ('s2','{"startedOn":"2024-11-29","endedOn":"2024-12-21"}');
    "#).unwrap();
    drop(previous);
    let mut c = db::open(dir.path()).unwrap();
    for (id, expected_end, chip_due) in [
        ("s1", "2024-12-13", "2024-12-20"),
        ("s2", "2024-12-14", "2024-12-21"),
    ] {
        gaps::save_detail(&mut c, id, "admittedOn", "2024-11-28").unwrap();
        let result = care::read(&mut c, id).unwrap();
        assert_eq!(result.input.started_on.as_deref(), Some("2024-11-28"));
        assert_eq!(result.input.ended_on.as_deref(), Some(expected_end));
        assert_eq!(result.planned_on.as_deref(), Some(chip_due));
        assert_eq!(
            history::table
                .filter(history::stay_id.eq(id))
                .select(history::admitted_on)
                .load::<Option<String>>(&mut c)
                .unwrap(),
            [Some("2024-11-29".into())]
        );
    }
}

#[test]
fn version_040_preserves_intake_condition_without_inventing_a_health_assessment() {
    let dir = tempdir().unwrap();
    old(dir.path());
    let path = dir.path().join(db::FILENAME);
    let mut previous = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
    for migration in [
        include_str!("../migrations/0002_photos/up.sql"),
        include_str!("../migrations/0003_handover_and_number/up.sql"),
        include_str!("../migrations/0004_care/up.sql"),
        include_str!("../migrations/0005_stay_detail_history/up.sql"),
        include_str!("../migrations/0006_chip_appointments/up.sql"),
        include_str!("../migrations/0007_quarantine_schedule/up.sql"),
        include_str!("../migrations/0008_municipality_history/up.sql"),
        include_str!("../migrations/0009_admission_date/up.sql"),
        include_str!("../migrations/0010_stay_exits/up.sql"),
    ] {
        previous.batch_execute(migration).unwrap();
    }
    previous.batch_execute("INSERT INTO __diesel_schema_migrations(version) VALUES ('0002'),('0003'),('0004'),('0005'),('0006'),('0007'),('0008'),('0009'),('0010');
        UPDATE stays SET condition='Opis z dnia przyjęcia' WHERE id='s1';
        INSERT INTO quarantine_observations(stay_id,observed_on,note) VALUES('s1','2024-12-01','Przyjmuje pokarm');").unwrap();
    drop(previous);
    let mut db = db::open(dir.path()).unwrap();
    let card = ewidencja::admission::card(&mut db, "a").unwrap();
    assert!(card.health.is_empty());
    assert_eq!(
        card.stays[0].condition.as_deref(),
        Some("Opis z dnia przyjęcia")
    );
    assert_eq!(
        ewidencja::care::read(&mut db, "s1")
            .unwrap()
            .input
            .observations
            .len(),
        1
    );
}

#[test]
fn version_050_keeps_measurements_and_has_no_invented_description() {
    use diesel_migrations::{embed_migrations, EmbeddedMigrations, MigrationHarness};
    const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");
    let dir = tempdir().unwrap();
    let path = dir.path().join(db::FILENAME);
    let mut previous = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
    for _ in 0..11 {
        previous.run_next_migration(MIGRATIONS).unwrap();
    }
    previous.batch_execute("INSERT INTO animals(id,species,name) VALUES ('f','cat','Figa');
        INSERT INTO stays(id,animal_id,admitted_on,request_id) VALUES('s','f','2026-03-19','r');
        INSERT INTO health_entries(id,revision,stay_id,kind,observed_on,grams) VALUES('m',1,'s','weight','2026-03-20',4200);").unwrap();
    drop(previous);
    let mut connection = db::open(dir.path()).unwrap();
    let card = ewidencja::admission::card(&mut connection, "f").unwrap();
    assert!(card.description.is_none());
    assert_eq!(card.health[0].grams, Some(4200));
    let list = ewidencja::worklist::list(&mut connection, "2026-04-04".parse().unwrap()).unwrap();
    let gaps: Vec<_> = list
        .iter()
        .filter(|item| item.target == "description")
        .collect();
    assert_eq!(gaps.len(), 1);
    assert_eq!(gaps[0].field.as_deref(), Some("age"));
}
