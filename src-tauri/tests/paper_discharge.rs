mod common;
use base64::{engine::general_purpose::STANDARD, Engine};
use chrono::Local;
use diesel::{connection::SimpleConnection, prelude::*};
use diesel_migrations::{embed_migrations, EmbeddedMigrations, MigrationHarness};
use ewidencja::{admission::admit, db, discharge, stay_exit, worklist};

const PDF: &[u8] = include_bytes!("fixtures/wypis-0015.pdf");
const ORIGINAL: &str = "00000000-0000-4000-8000-000000000001";
const SECOND: &str = "00000000-0000-4000-8000-000000000002";

fn exit(
    c: &mut SqliteConnection,
    stay: &str,
    day: &str,
    reason: &str,
    revision: i32,
) -> db::Result<()> {
    let input =
        serde_json::from_value(serde_json::json!({"reason":reason, "endedOn":day})).unwrap();
    stay_exit::save(c, stay, input, revision)
}

fn tasks(c: &mut SqliteConnection, stay: &str) -> Vec<worklist::Item> {
    worklist::list(c, Local::now().date_naive())
        .unwrap()
        .into_iter()
        .filter(|item| {
            item.stay_id == stay && matches!(item.target.as_str(), "discharge" | "paperDischarge")
        })
        .collect()
}

#[test]
fn upgrade_preserves_generated_pdf_and_accepts_a_separate_paper_handoff() {
    const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(db::FILENAME);
    let mut previous = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
    for _ in 0..15 {
        previous.run_next_migration(MIGRATIONS).unwrap();
    }
    let stay = common::archived_cat(&mut previous, "ARCH-15");
    common::archived_release(&mut previous, &stay, "2024-12-01");
    // This v1 JSON was rendered by the 0.9 PDF generator to produce the fixture.
    let json = r#"{"formatVersion":1,"sections":[{"title":"Zwierzę","rows":[{"label":"Numer ewidencyjny","value":"ARCH-15"}]}],"missing":[]}"#;
    diesel::sql_query("INSERT INTO discharge_versions(stay_id,version,created_on,document,pdf) VALUES(?,1,'2024-12-01',?,?)")
        .bind::<diesel::sql_types::Text,_>(&stay)
        .bind::<diesel::sql_types::Text,_>(json)
        .bind::<diesel::sql_types::Binary,_>(PDF)
        .execute(&mut previous).unwrap();
    previous
        .batch_execute("UPDATE discharge_versions SET handed_on='2024-12-01'")
        .unwrap();
    drop(previous);
    let c = &mut db::open(dir.path()).unwrap();
    assert_eq!(discharge::pdf(c, &stay, 1).unwrap(), PDF);
    let versions = discharge::list(c, &stay).unwrap();
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].document, serde_json::from_str(json).unwrap());
    assert_eq!(versions[0].handed_on.as_deref(), Some("2024-12-01"));
    assert!(paper::list(c, &stay).unwrap().is_empty());
    assert!(tasks(c, &stay).is_empty());
    diesel::sql_query(
        "INSERT INTO paper_discharges(id,stay_id,handed_on) VALUES(?,?,'2024-12-01')",
    )
    .bind::<diesel::sql_types::Text, _>(ORIGINAL)
    .bind::<diesel::sql_types::Text, _>(&stay)
    .execute(c)
    .expect("upgraded file accepts a historical paper handoff");
    assert_eq!(tasks(c, &stay).len(), 1);
}

use ewidencja::paper_discharge::{self as paper, ScanFile};

fn scan(name: &str, format: &str, bytes: &[u8]) -> ScanFile {
    ScanFile {
        name: name.into(),
        format: format.into(),
        bytes: bytes.to_vec(),
    }
}

#[test]
fn historical_original_and_later_copy_stay_distinct_and_retry_without_duplicate_pages() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let animal = admit(&mut c, common::intake("dog", "D-1")).unwrap();
    let stay = &animal.stay_id;
    exit(&mut c, stay, "2024-12-01", "release", 0).unwrap();
    let scans = [
        scan("strona 2.png", "png", &[3, 1]),
        scan("pierwsza.jpg", "jpeg", &[4, 0, 9]),
        scan("strona 4.png", "png", &[3, 1]),
    ];
    paper::record(&mut c, stay, ORIGINAL, Some("2024-12-01"), None, &scans).unwrap();
    paper::record(&mut c, stay, ORIGINAL, Some("2024-12-01"), None, &scans).unwrap();
    assert!(tasks(&mut c, stay).is_empty());

    paper::record(
        &mut c,
        stay,
        SECOND,
        None,
        Some("  Kopia u wolontariusza  "),
        &[],
    )
    .unwrap();
    let gaps = tasks(&mut c, stay);
    assert_eq!(gaps.len(), 2);
    assert!(gaps.iter().all(|i| i.label.contains("wpis 2")));
    assert!(gaps
        .iter()
        .all(|i| i.target == "paperDischarge" && i.field.as_deref() == Some(SECOND)));
    assert!(gaps.iter().any(|i| i.label.starts_with("Dołącz skan")));
    assert!(gaps.iter().any(|i| i.label.starts_with("Ustal datę")));
    assert!(gaps
        .iter()
        .all(|i| i.source == "Dokumentacja archiwalna wydania"));
    let more = [scan("wypis.pdf", "pdf", PDF)];
    paper::attach(&mut c, stay, SECOND, &more).unwrap();
    paper::attach(&mut c, stay, SECOND, &more).unwrap();
    assert_eq!(tasks(&mut c, stay).len(), 1);
    assert!(tasks(&mut c, stay)[0].label.starts_with("Ustal datę"));
    paper::date(&mut c, stay, SECOND, "2024-12-03").unwrap();
    paper::date(&mut c, stay, SECOND, "2024-12-03").unwrap();
    paper::record(
        &mut c,
        stay,
        SECOND,
        None,
        Some("Kopia u wolontariusza"),
        &[],
    )
    .unwrap();
    assert!(paper::date(&mut c, stay, SECOND, "2024-12-04").is_err());
    assert!(tasks(&mut c, stay).is_empty());
    let mut later = common::intake("dog", "unused");
    later.admitted_on = "2024-12-08".into();
    later.animal_id = Some(animal.animal_id.clone());
    let next = admit(&mut c, later).unwrap().stay_id;
    exit(&mut c, &next, "2024-12-09", "release", 0).unwrap();
    assert!(paper::list(&mut c, &next).unwrap().is_empty());
    assert!(paper::record(&mut c, &next, ORIGINAL, None, None, &[]).is_err());
    assert!(paper::date(&mut c, &next, SECOND, "2024-12-11").is_err());
    assert!(paper::attach(&mut c, &next, SECOND, &more).is_err());

    drop(c);
    let c = &mut db::open(dir.path()).unwrap();
    let records = paper::list(c, stay).unwrap();
    assert_eq!(records.len(), 2);
    let first = records.iter().find(|p| p.id == ORIGINAL).unwrap();
    assert_eq!(first.scans.len(), 3);
    assert_eq!(first.scans[2].name, "strona 4.png");
    assert_eq!(first.scans[0].name, "strona 2.png");
    assert_eq!(first.scans[1].format, "jpeg");
    assert_eq!(first.handed_on.as_deref(), Some("2024-12-01"));
    assert_eq!(first.recorded_on, Local::now().date_naive().to_string());
    let last = records.iter().find(|p| p.id == SECOND).unwrap();
    assert_eq!(last.handed_on.as_deref(), Some("2024-12-03"));
    assert_eq!(last.note.as_deref(), Some("Kopia u wolontariusza"));
    assert_eq!(last.scans.len(), 1);
    assert_eq!(
        paper::file(c, stay, ORIGINAL, &first.scans[1].id)
            .unwrap()
            .bytes,
        [4, 0, 9]
    );
    assert_eq!(
        paper::file(c, stay, SECOND, &last.scans[0].id)
            .unwrap()
            .bytes,
        PDF
    );
    assert!(paper::file(c, stay, SECOND, &first.scans[1].id).is_err());
    assert!(paper::file(c, &next, ORIGINAL, &first.scans[1].id).is_err());
    let snapshot = discharge::preview(c, stay).unwrap();
    discharge::issue(c, stay, 0, &snapshot, &STANDARD.encode(PDF)).unwrap();
    let gaps = tasks(c, stay);
    assert_eq!(gaps.len(), 1);
    assert!(gaps[0].label.contains("wersja 1"));
}

#[test]
fn corrected_exit_leaves_the_archive_readable_and_enforces_dates_and_eligibility() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let receipt = admit(c, common::intake("cat", "K-1")).unwrap();
    let stay = receipt.stay_id;
    assert!(
        !ewidencja::admission::card(c, &receipt.animal_id)
            .unwrap()
            .stays[0]
            .has_stored_discharge
    );
    assert!(paper::record(c, &stay, ORIGINAL, None, None, &[]).is_err());
    assert!(paper::record(c, "no such stay", ORIGINAL, None, None, &[]).is_err());
    exit(c, &stay, "2024-12-04", "release", 0).unwrap();
    for invalid in ["2024-12-03", "9999-12-31", "2024-12-50", "2024-12-5", ""] {
        assert!(paper::record(c, &stay, ORIGINAL, Some(invalid), None, &[]).is_err());
    }
    assert!(paper::record(c, &stay, "not a uuid", None, None, &[]).is_err());
    let scans = [scan("wypis.pdf", "pdf", PDF)];
    paper::record(c, &stay, ORIGINAL, None, None, &scans).unwrap();
    for invalid in ["2024-12-03", "9999-12-31", "2024-12-50"] {
        assert!(paper::date(c, &stay, ORIGINAL, invalid).is_err());
    }
    paper::date(c, &stay, ORIGINAL, "2024-12-05").unwrap();
    assert!(exit(c, &stay, "2024-12-06", "release", 1).is_err());
    exit(c, &stay, "2024-12-05", "release", 1).unwrap();
    for (revision, reason) in [(2, "missing"), (3, "death")] {
        exit(c, &stay, "2024-12-08", reason, revision).unwrap();
        assert!(
            ewidencja::admission::card(c, &receipt.animal_id)
                .unwrap()
                .stays[0]
                .has_stored_discharge
        );
        assert!(paper::record(c, &stay, SECOND, None, None, &scans).is_err());
        assert!(paper::attach(c, &stay, ORIGINAL, &scans).is_err());
        assert!(paper::date(c, &stay, ORIGINAL, "2024-12-05").is_err());
        let archive = paper::list(c, &stay).unwrap();
        assert_eq!(archive.len(), 1);
        assert_eq!(
            paper::file(c, &stay, ORIGINAL, &archive[0].scans[0].id)
                .unwrap()
                .bytes,
            PDF
        );
        assert!(tasks(c, &stay).is_empty());
    }
    let rabbit = admit(c, common::intake("other", "I-1")).unwrap().stay_id;
    exit(c, &rabbit, "2024-12-08", "release", 0).unwrap();
    assert!(paper::record(c, &rabbit, SECOND, None, None, &scans).is_err());
}

#[test]
fn invalid_page_rolls_back_whole_batch_and_database_preserves_archived_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let stay = admit(c, common::intake("dog", "D-2")).unwrap().stay_id;
    exit(c, &stay, "2024-12-04", "release", 0).unwrap();
    let bad_batch = [
        scan("strona.jpg", "jpeg", &[1, 2]),
        scan("pusty.png", "png", &[]),
    ];
    assert!(paper::record(c, &stay, ORIGINAL, None, None, &bad_batch).is_err());
    assert!(paper::list(c, &stay).unwrap().is_empty());
    paper::record(c, &stay, ORIGINAL, None, None, &[]).unwrap();
    assert!(paper::attach(c, &stay, ORIGINAL, &bad_batch).is_err());
    assert!(paper::list(c, &stay).unwrap()[0].scans.is_empty());
    paper::attach(c, &stay, ORIGINAL, &bad_batch[..1]).unwrap();
    for sql in [
        "UPDATE paper_discharge_scans SET bytes=X'FF'",
        "UPDATE paper_discharge_scans SET name='inna.jpg'",
        "DELETE FROM paper_discharge_scans",
        "INSERT OR REPLACE INTO paper_discharge_scans SELECT * FROM paper_discharge_scans",
        "UPDATE paper_discharges SET recorded_on='2024-12-04'",
        "DELETE FROM paper_discharges",
        "INSERT OR REPLACE INTO paper_discharges SELECT * FROM paper_discharges",
    ] {
        assert!(c.batch_execute(sql).is_err(), "{sql}");
    }
}

#[test]
fn unknown_handoff_had_already_happened_on_the_day_the_paper_was_recorded() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let stay = admit(c, common::intake("cat", "K-8")).unwrap().stay_id;
    exit(c, &stay, "2024-12-01", "release", 0).unwrap();
    // Simulate reopening an archive that had been recorded on 5 December.
    diesel::sql_query(
        "INSERT INTO paper_discharges(id,stay_id,recorded_on) VALUES(?,?,'2024-12-05')",
    )
    .bind::<diesel::sql_types::Text, _>(ORIGINAL)
    .bind::<diesel::sql_types::Text, _>(&stay)
    .execute(c)
    .unwrap();
    assert!(exit(c, &stay, "2024-12-06", "release", 1).is_err());
    assert!(paper::date(c, &stay, ORIGINAL, "2024-12-06").is_err());
    assert!(c
        .batch_execute("UPDATE paper_discharges SET handed_on='2024-12-06'")
        .is_err());
    paper::date(c, &stay, ORIGINAL, "2024-12-02").unwrap();
    assert!(exit(c, &stay, "2024-12-03", "release", 1).is_err());
}

#[test]
fn existing_database_must_still_enforce_scan_retention_when_reopened() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    c.batch_execute("DROP TRIGGER paper_scan_retain").unwrap();
    drop(c);
    assert!(db::open(dir.path()).is_err());
}

#[test]
fn concurrent_retries_on_two_connections_archive_one_original_and_one_page() {
    let dir = tempfile::tempdir().unwrap();
    let mut first = db::open(dir.path()).unwrap();
    let stay = admit(&mut first, common::intake("cat", "K-9"))
        .unwrap()
        .stay_id;
    exit(&mut first, &stay, "2024-12-01", "release", 0).unwrap();
    let second = db::open(dir.path()).unwrap();
    let start = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        for mut c in [first, second] {
            let start = &start;
            let stay = &stay;
            scope.spawn(move || {
                let pages = [scan("oryginał.pdf", "pdf", PDF)];
                start.wait();
                paper::record(&mut c, stay, ORIGINAL, Some("2024-12-01"), None, &pages).unwrap();
            });
        }
    });
    let c = &mut db::open(dir.path()).unwrap();
    let entries = paper::list(c, &stay).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].scans.len(), 1);
    assert_eq!(
        paper::file(c, &stay, ORIGINAL, &entries[0].scans[0].id)
            .unwrap()
            .bytes,
        PDF
    );
}
