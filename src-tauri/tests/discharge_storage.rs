mod common;
use chrono::Local;
use diesel::SqliteConnection;
use ewidencja::{admission::admit, db, stay_exit, worklist};

fn close(c: &mut SqliteConnection, stay: &str, day: &str, reason: &str, revision: i32) {
    let exit = serde_json::from_value(serde_json::json!({"reason":reason, "endedOn":day})).unwrap();
    stay_exit::save(c, stay, exit, revision).unwrap();
}

fn tasks(c: &mut SqliteConnection) -> Vec<worklist::Item> {
    worklist::list(c, Local::now().date_naive())
        .unwrap()
        .into_iter()
        .filter(|item| item.target == "discharge")
        .collect()
}

#[test]
fn released_dog_needs_a_discharge_version_with_a_source_applicable_on_the_release_day() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let stay = admit(c, common::intake("dog", "D-1")).unwrap();
    assert!(tasks(c).is_empty());
    close(c, &stay.stay_id, "2026-03-17", "release", 0);
    let outstanding = tasks(c);
    assert_eq!(outstanding.len(), 1);
    assert_eq!(outstanding[0].stay_id, stay.stay_id);
    assert_eq!(outstanding[0].animal_id, stay.animal_id);
    assert_eq!(outstanding[0].source, "Dokumentacja archiwalna wydania");
    close(c, &stay.stay_id, "2026-03-18", "release", 1);
    assert!(tasks(c)[0].source.contains("§ 12"));
}

use base64::{engine::general_purpose::STANDARD, Engine};
use diesel::{connection::SimpleConnection, prelude::*};
use diesel_migrations::{embed_migrations, EmbeddedMigrations, MigrationHarness};
use ewidencja::{clinical, discharge};

const ORIGINAL: &[u8] = b"%PDF-1.7\n% edition one\n%%EOF\n";
const CORRECTION: &[u8] = b"%PDF-1.7\n% edition two\n%%EOF\n";

fn late_entry(c: &mut SqliteConnection, stay: &str) {
    let entry = serde_json::from_value(serde_json::json!({
        "id": uuid::Uuid::new_v4().to_string(), "revision": 0, "kind": "exam",
        "on": "2024-12-01", "note": "Na badaniu widoczna blizna", "external": false
    }))
    .unwrap();
    clinical::save(c, stay, entry).unwrap();
}

#[test]
fn retry_and_deliberate_correction_retain_distinct_pdfs_on_the_original_stay() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let receipt = admit(&mut c, common::intake("cat", "K-1")).unwrap();
    let stay = &receipt.stay_id;
    let open_preview = discharge::preview(&mut c, stay).unwrap();
    assert!(discharge::issue(&mut c, stay, 0, &open_preview, &STANDARD.encode(ORIGINAL)).is_err());
    assert!(discharge::list(&mut c, stay).unwrap().is_empty());
    assert!(ewidencja::admission::card(&mut c, &receipt.animal_id)
        .unwrap()
        .animal
        .current_stay_id
        .is_some());

    close(&mut c, stay, "2024-12-10", "release", 0);
    let mut later = common::intake("cat", "unused");
    later.animal_id = Some(receipt.animal_id.clone());
    later.admitted_on = "2024-12-14".into();
    let second_stay = admit(&mut c, later).unwrap().stay_id;
    let snapshot = discharge::preview(&mut c, stay).unwrap();
    let today = Local::now().date_naive().to_string();
    let first = discharge::issue(&mut c, stay, 0, &snapshot, &STANDARD.encode(ORIGINAL)).unwrap();
    assert_eq!(first.version, 1);
    assert_eq!(first.created_on, today);
    assert!(first.handed_on.is_none());
    assert_eq!(tasks(&mut c).len(), 1);
    assert!(tasks(&mut c)[0].label.contains("wersja 1"));

    let retry = discharge::issue(&mut c, stay, 0, &snapshot, &STANDARD.encode(CORRECTION)).unwrap();
    assert_eq!(retry.version, 1);
    assert_eq!(discharge::pdf(&mut c, stay, 1).unwrap(), ORIGINAL);
    assert!(discharge::issue(&mut c, stay, 1, &snapshot, &STANDARD.encode(ORIGINAL)).is_err());

    for invalid in ["2024-12-10", "9999-12-31", "2024-02-30", "2024-1-01", ""] {
        assert!(
            discharge::confirm(&mut c, stay, 1, invalid).is_err(),
            "{invalid}"
        );
    }
    assert!(discharge::confirm(&mut c, &second_stay, 1, &today).is_err());
    assert!(discharge::confirm(&mut c, stay, 2, &today).is_err());
    discharge::confirm(&mut c, stay, 1, &today).unwrap();
    discharge::confirm(&mut c, stay, 1, &today).unwrap();
    assert!(tasks(&mut c).is_empty());

    late_entry(&mut c, stay);
    assert!(discharge::issue(&mut c, stay, 1, &snapshot, &STANDARD.encode(ORIGINAL)).is_err());
    let corrected = discharge::preview(&mut c, stay).unwrap();
    assert_ne!(corrected, snapshot);
    assert!(discharge::issue(&mut c, stay, 0, &corrected, &STANDARD.encode(CORRECTION)).is_err());
    assert_eq!(
        discharge::issue(&mut c, stay, 1, &corrected, &STANDARD.encode(CORRECTION))
            .unwrap()
            .version,
        2
    );
    assert_eq!(tasks(&mut c)[0].stay_id, *stay);
    assert!(tasks(&mut c)[0].label.contains("wersja 2"));

    drop(c);
    let c = &mut db::open(dir.path()).unwrap();
    let versions = discharge::list(c, stay).unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[0].version, 2);
    assert_eq!(versions[0].document, corrected);
    assert!(versions[0].handed_on.is_none());
    assert_eq!(versions[1].version, 1);
    assert_eq!(versions[1].document, snapshot);
    assert_eq!(versions[1].handed_on.as_ref(), Some(&today));
    assert_eq!(discharge::pdf(c, stay, 1).unwrap(), ORIGINAL);
    assert_eq!(discharge::pdf(c, stay, 2).unwrap(), CORRECTION);
    assert!(discharge::list(c, &second_stay).unwrap().is_empty());
    assert!(discharge::pdf(c, &second_stay, 1).is_err());
    discharge::confirm(c, stay, 2, &today).unwrap();
    assert!(tasks(c).is_empty());
}

#[test]
fn nonrelease_correction_keeps_copies_readable_and_disables_new_discharge_actions() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let receipt = admit(c, common::intake("dog", "D-2")).unwrap();
    let stay = receipt.stay_id;
    assert!(
        !ewidencja::admission::card(c, &receipt.animal_id)
            .unwrap()
            .stays[0]
            .has_stored_discharge
    );
    close(c, &stay, "2024-12-01", "release", 0);
    let doc = discharge::preview(c, &stay).unwrap();
    discharge::issue(c, &stay, 0, &doc, &STANDARD.encode(ORIGINAL)).unwrap();
    for (revision, reason) in [(1, "missing"), (2, "death")] {
        close(c, &stay, "2024-12-01", reason, revision);
        assert!(
            ewidencja::admission::card(c, &receipt.animal_id)
                .unwrap()
                .stays[0]
                .has_stored_discharge
        );
        assert!(discharge::preview(c, &stay).is_err());
        assert!(discharge::issue(c, &stay, 1, &doc, &STANDARD.encode(CORRECTION)).is_err());
        assert!(discharge::confirm(c, &stay, 1, &Local::now().date_naive().to_string()).is_err());
        assert!(tasks(c).is_empty());
        assert_eq!(discharge::list(c, &stay).unwrap()[0].document, doc);
        assert_eq!(discharge::pdf(c, &stay, 1).unwrap(), ORIGINAL);
    }
    let rabbit = admit(c, common::intake("other", "I-1")).unwrap().stay_id;
    assert!(discharge::preview(c, &rabbit).is_err());
    close(c, &rabbit, "2024-12-01", "release", 0);
    assert!(discharge::preview(c, &rabbit).is_err());
    assert!(discharge::issue(c, &rabbit, 0, &doc, &STANDARD.encode(ORIGINAL)).is_err());
    let archive = admit(c, common::intake("cat", "K-2")).unwrap().stay_id;
    diesel::update(ewidencja::schema::stays::table.find(&archive))
        .set(ewidencja::schema::stays::ended_on.eq("2024-12-01"))
        .execute(c)
        .unwrap();
    assert!(discharge::preview(c, &archive).is_err());
    assert!(discharge::issue(c, &archive, 0, &doc, &STANDARD.encode(ORIGINAL)).is_err());
    assert!(tasks(c).is_empty());
}

#[test]
fn migration_preserves_old_releases_without_implying_a_paper_handoff() {
    const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(db::FILENAME);
    let mut previous = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
    for _ in 0..14 {
        previous.run_next_migration(MIGRATIONS).unwrap();
    }
    let stay = common::archived_cat(&mut previous, "K-3");
    common::archived_release(&mut previous, &stay, "2024-12-01");
    late_entry(&mut previous, &stay);
    drop(previous);
    let c = &mut db::open(dir.path()).unwrap();
    assert!(discharge::list(c, &stay).unwrap().is_empty());
    assert_eq!(tasks(c)[0].stay_id, stay);
    assert!(
        serde_json::to_string(&discharge::preview(c, &stay).unwrap())
            .unwrap()
            .contains("Na badaniu widoczna blizna")
    );
}

#[test]
fn invalid_or_truncated_pdf_and_an_unreviewed_snapshot_cannot_be_issued() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let stay = admit(c, common::intake("dog", "D-3")).unwrap().stay_id;
    close(c, &stay, "2024-12-01", "release", 0);
    let doc = discharge::preview(c, &stay).unwrap();
    for bytes in [
        "".into(),
        "!!!!".into(),
        STANDARD.encode(b"other document\n%%EOF"),
        STANDARD.encode(b"%PDF-1.7\ntruncated"),
    ] {
        assert!(discharge::issue(c, &stay, 0, &doc, &bytes).is_err());
    }
    let mut forged = doc.clone();
    forged.missing.push("Dopisek spoza ewidencji".into());
    assert!(discharge::issue(c, &stay, 0, &forged, &STANDARD.encode(ORIGINAL)).is_err());
    assert!(discharge::issue(c, &stay, -1, &doc, &STANDARD.encode(ORIGINAL)).is_err());
    assert!(discharge::list(c, &stay).unwrap().is_empty());
}

#[test]
fn database_protects_document_bytes_and_one_actual_handoff_even_after_years() {
    use ewidencja::schema::discharge_versions as copies;
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let mut intake = common::intake("dog", "D-4");
    intake.admitted_on = "2014-11-29".into();
    let stay = admit(c, intake).unwrap().stay_id;
    close(c, &stay, "2014-12-01", "release", 0);
    let doc = discharge::preview(c, &stay).unwrap();
    // Seed an archived original created when the dog was released.
    diesel::insert_into(copies::table)
        .values((
            copies::stay_id.eq(&stay),
            copies::version.eq(1),
            copies::created_on.eq("2014-12-01"),
            copies::document.eq(serde_json::to_string(&doc).unwrap()),
            copies::pdf.eq(ORIGINAL),
        ))
        .execute(c)
        .unwrap();
    close(c, &stay, "2014-12-05", "release", 1);
    assert!(discharge::confirm(c, &stay, 1, "2014-12-04").is_err());
    discharge::confirm(c, &stay, 1, "2014-12-05").unwrap();
    assert!(discharge::confirm(c, &stay, 1, "2014-12-06").is_err());
    for sql in [
        "UPDATE discharge_versions SET pdf=X'01'",
        "UPDATE discharge_versions SET document='{}'",
        "UPDATE discharge_versions SET handed_on=NULL",
        "UPDATE discharge_versions SET created_on='2014-12-06'",
        "DELETE FROM discharge_versions",
        "INSERT OR REPLACE INTO discharge_versions SELECT * FROM discharge_versions",
    ] {
        assert!(c.batch_execute(sql).is_err(), "{sql}");
    }
    assert_eq!(discharge::pdf(c, &stay, 1).unwrap(), ORIGINAL);
    assert_eq!(
        discharge::list(c, &stay).unwrap()[0].handed_on.as_deref(),
        Some("2014-12-05")
    );
}

#[test]
fn corrected_release_cannot_follow_the_first_confirmed_handoff_even_when_a_newer_version_exists() {
    use ewidencja::schema::discharge_versions as copies;
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let stay = admit(c, common::intake("dog", "D-5")).unwrap().stay_id;
    close(c, &stay, "2024-12-01", "release", 0);
    for (version, day) in [(1, "2024-12-03"), (2, "2024-12-08")] {
        let doc = discharge::preview(c, &stay).unwrap();
        diesel::insert_into(copies::table)
            .values((
                copies::stay_id.eq(&stay),
                copies::version.eq(version),
                copies::created_on.eq(day),
                copies::document.eq(serde_json::to_string(&doc).unwrap()),
                copies::pdf.eq(ORIGINAL),
            ))
            .execute(c)
            .unwrap();
        discharge::confirm(c, &stay, version, day).unwrap();
        if version == 1 {
            late_entry(c, &stay);
        }
    }
    let correction =
        serde_json::from_value(serde_json::json!({"reason":"release", "endedOn":"2024-12-05"}))
            .unwrap();
    let message = stay_exit::save(c, &stay, correction, 1).unwrap_err();
    assert!(message.contains("wypis"));
    close(c, &stay, "2024-12-03", "release", 1);
    close(c, &stay, "2024-12-10", "missing", 2);
    close(c, &stay, "2024-12-10", "death", 3);
    assert_eq!(discharge::list(c, &stay).unwrap().len(), 2);
}
