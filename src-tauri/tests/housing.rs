mod common;
use diesel::{connection::SimpleConnection, prelude::*};
use ewidencja::{
    admission, db, gaps,
    housing::{self, HousingEntry},
    outings, stay_exit,
};
use tempfile::tempdir;

fn movement(day: &str, place: &str) -> HousingEntry {
    HousingEntry {
        id: uuid::Uuid::new_v4().to_string(),
        revision: 0,
        kind: "move".into(),
        day: day.into(),
        end: None,
        approved_until: None,
        place: Some(place.into()),
        reason: None,
        vet_approved: false,
        voided: false,
    }
}
fn exit(day: &str) -> stay_exit::ExitInput {
    serde_json::from_value(serde_json::json!({"reason":"missing", "endedOn":day})).unwrap()
}
#[test]
fn backdated_moves_corrections_and_returns_preserve_the_correct_places() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let saved = admission::admit(&mut c, common::intake("dog", "P1")).unwrap();
    let id = &saved.stay_id;
    let first = movement("2024-12-04", "K-1");
    let second = movement("2024-12-04", "K-2");
    for input in [&first, &second, &movement("2024-12-01", "A")] {
        housing::save(&mut c, id, input.clone()).unwrap();
    }
    assert!(!gaps::items(&mut c)
        .unwrap()
        .iter()
        .any(|g| g.target == "housing"));
    let mut corrected = first.clone();
    corrected.revision = 1;
    corrected.place = Some("A1".into());
    housing::save(&mut c, id, corrected.clone()).unwrap();
    assert_eq!(
        housing::read(&mut c, id).unwrap().current.as_deref(),
        Some("K-2")
    );
    assert_eq!(
        admission::card(&mut c, &saved.animal_id).unwrap().stays[0]
            .housing
            .as_deref(),
        Some("K-2")
    );
    assert_eq!(
        outings::candidates(&mut c, "2024-12-02").unwrap()[0]
            .housing
            .as_deref(),
        Some("A")
    );
    assert!(housing::save(
        &mut c,
        id,
        HousingEntry {
            place: Some("stale".into()),
            ..corrected.clone()
        }
    )
    .is_err());
    let mut cancelled = second;
    cancelled.revision = 1;
    cancelled.voided = true;
    housing::save(&mut c, id, cancelled).unwrap();
    assert_eq!(
        housing::read(&mut c, id).unwrap().current.as_deref(),
        Some("A1")
    );
    assert!(gaps::save_detail(&mut c, id, "admittedOn", "2024-12-02").is_err());
    assert!(stay_exit::save(&mut c, id, exit("2024-12-02"), 0).is_err());
    stay_exit::save(&mut c, id, exit("2024-12-04"), 0).unwrap();
    let mut returned = common::intake("dog", "");
    returned.animal_id = Some(saved.animal_id);
    returned.admitted_on = "2024-12-04".into();
    returned.housing = Some("Powrót".into());
    let again = admission::admit(&mut c, returned).unwrap();
    let other = housing::read(&mut c, &again.stay_id).unwrap();
    assert_eq!(other.baseline.as_deref(), Some("Powrót"));
    assert!(other.entries.is_empty());
    assert!(other.revisions.is_empty());
    assert_eq!(housing::read(&mut c, id).unwrap().revisions.len(), 3);
    assert!(housing::save(&mut c, &again.stay_id, corrected).is_err());
    assert!(housing::save(&mut c, id, movement("2024-12-05", "K")).is_err());
}
#[test]
fn veterinary_exception_requires_consent_reason_and_the_actual_period() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let mut data = common::intake("cat", "K");
    data.housing = Some("A".into());
    let id = admission::admit(&mut c, data).unwrap().stay_id;
    let mut entry = HousingEntry {
        kind: "exception".into(),
        approved_until: Some("2099-12-01".into()),
        reason: Some("Rekonwalescencja po zabiegu".into()),
        ..movement("2024-12-02", "Izolatka")
    };
    assert!(housing::save(&mut c, &id, entry.clone()).is_err());
    entry.vet_approved = true;
    assert!(housing::save(
        &mut c,
        &id,
        HousingEntry {
            reason: Some("  ".into()),
            ..entry.clone()
        }
    )
    .is_err());
    entry.approved_until = None;
    housing::save(&mut c, &id, entry.clone()).unwrap();
    assert!(gaps::items(&mut c)
        .unwrap()
        .iter()
        .any(|item| item.field.as_deref() == Some(entry.id.as_str())
            && item.label.contains("okres zgody")));
    entry.revision = 1;
    entry.approved_until = Some("2024-12-03".into());
    housing::save(&mut c, &id, entry.clone()).unwrap();
    let pending = |c: &mut SqliteConnection, day: &str| {
        ewidencja::worklist::list(c, day.parse().unwrap())
            .unwrap()
            .into_iter()
            .filter(|item| item.target == "housingException")
            .collect::<Vec<_>>()
    };
    assert!(pending(&mut c, "2024-12-03").is_empty());
    let expired = pending(&mut c, "2024-12-04");
    assert_eq!(expired.len(), 1);
    assert!(expired[0].label.contains("przedłużenie"));
    entry.revision = 2;
    entry.approved_until = Some("2099-12-01".into());
    housing::save(&mut c, &id, entry.clone()).unwrap();
    assert!(pending(&mut c, "2024-12-04").is_empty());
    assert_eq!(
        housing::read(&mut c, &id).unwrap().current.as_deref(),
        Some("A")
    );
    assert!(gaps::save_detail(&mut c, &id, "admittedOn", "2024-12-03").is_err());
    stay_exit::save(&mut c, &id, exit("2024-12-04"), 0).unwrap();
    let gap = gaps::items(&mut c)
        .unwrap()
        .into_iter()
        .find(|item| item.target == "housingException")
        .unwrap();
    assert_eq!(gap.field.as_deref(), Some(entry.id.as_str()));
    assert!(gap.label.contains("faktyczny koniec"));
    let at_exit = housing::read(&mut c, &id).unwrap();
    assert!(at_exit.entries[0].end.is_none());
    assert_eq!(
        at_exit.entries[0].approved_until.as_deref(),
        Some("2099-12-01")
    );
    entry.revision = 3;
    entry.end = Some("2024-12-03".into());
    housing::save(&mut c, &id, entry.clone()).unwrap();
    assert!(!gaps::items(&mut c)
        .unwrap()
        .iter()
        .any(|item| item.target == "housingException"));
    assert!(stay_exit::save(&mut c, &id, exit("2024-12-02"), 1).is_err());
    stay_exit::save(&mut c, &id, exit("2024-12-03"), 1).unwrap();
    entry.revision = 4;
    entry.end = Some("2024-12-04".into());
    assert!(housing::save(&mut c, &id, entry).is_err());
    let other = admission::admit(&mut c, common::intake("other", "X")).unwrap();
    let entry = HousingEntry {
        kind: "exception".into(),
        vet_approved: true,
        reason: Some("Leczenie".into()),
        ..movement("2024-12-02", "Izolatka")
    };
    assert!(housing::save(&mut c, &other.stay_id, entry).is_err());
}
#[test]
fn upgrade_preserves_housing_edit_times_without_creating_fictitious_moves() {
    let dir = tempdir().unwrap();
    let mut c =
        SqliteConnection::establish(dir.path().join(db::FILENAME).to_str().unwrap()).unwrap();
    c.batch_execute("CREATE TABLE __diesel_schema_migrations(version VARCHAR(50) PRIMARY KEY NOT NULL,run_on TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP)").unwrap();
    let migrations = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    let mut paths = std::fs::read_dir(migrations)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect::<Vec<_>>();
    paths.sort();
    for path in paths {
        let name = path.file_name().unwrap().to_str().unwrap();
        if name >= "0020" {
            break;
        }
        c.batch_execute(&std::fs::read_to_string(path.join("up.sql")).unwrap())
            .unwrap();
        c.batch_execute(&format!(
            "INSERT INTO __diesel_schema_migrations(version) VALUES('{}')",
            &name[..4]
        ))
        .unwrap();
    }
    c.batch_execute("INSERT INTO animals(id,species) VALUES('a','dog'); INSERT INTO stays(id,animal_id,admitted_on,request_id,housing) VALUES('s','a','2024-01-01','r','K1'); UPDATE stays SET condition='OK' WHERE id='s'; UPDATE stays SET housing='K2' WHERE id='s'; UPDATE stays SET municipality='Hel' WHERE id='s';").unwrap();
    drop(c);
    let mut c = db::open(dir.path()).unwrap();
    let data = housing::read(&mut c, "s").unwrap();
    assert!(data.legacy_baseline);
    assert!(data.entries.is_empty());
    assert_eq!(data.current.as_deref(), Some("K2"));
    assert_eq!(data.legacy.len(), 1);
    assert_eq!(data.legacy[0].previous.as_deref(), Some("K1"));
    assert_eq!(data.legacy[0].replacement.as_deref(), Some("K2"));
    assert!(outings::candidates(&mut c, "2024-02-01").unwrap()[0]
        .housing
        .is_none());
    gaps::save_detail(&mut c, "s", "housing", "K3").unwrap();
    let after = housing::read(&mut c, "s").unwrap();
    assert_eq!(after.legacy[0].replacement.as_deref(), Some("K2"));
    assert_eq!(after.corrections.len(), 1);
}
