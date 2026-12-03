mod common;
use chrono::NaiveDate;
use ewidencja::{
    admission::{admit, card},
    db, gaps,
    health::{save, HealthInput},
    stay_exit, worklist,
};
use serde_json::json;

fn weight(day: &str, grams: i32) -> HealthInput {
    serde_json::from_value(json!({"id":uuid::Uuid::new_v4().to_string(), "revision":0, "on":day,"kind":"weight","grams":grams})).unwrap()
}
fn assessment(day: &str) -> HealthInput {
    serde_json::from_value(json!({"id":uuid::Uuid::new_v4().to_string(),"revision":0,"on":day,"kind":"assessment","note":"Porusza się swobodnie."})).unwrap()
}
fn tasks(c: &mut diesel::SqliteConnection, day: &str) -> Vec<worklist::Item> {
    worklist::list(c, day.parse::<NaiveDate>().unwrap())
        .unwrap()
        .into_iter()
        .filter(|i| i.target == "health")
        .collect()
}
fn exit(c: &mut diesel::SqliteConnection, id: &str, day: &str) -> Result<(), String> {
    stay_exit::save(
        c,
        id,
        serde_json::from_value(json!({"endedOn":day,"reason":"missing"})).unwrap(),
        0,
    )
}

#[test]
fn own_history_stay_boundaries_and_safe_corrections() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let pet = admit(&mut c, common::intake("other", "K-1")).unwrap();
    let id = &pet.stay_id;
    let mut weighed = weight("2025-01-03", 832);
    save(&mut c, id, weighed.clone()).unwrap();
    save(&mut c, id, weighed.clone()).unwrap();
    let old = weighed.clone();
    weighed.revision = 1;
    weighed.grams = Some(830);
    save(&mut c, id, weighed.clone()).unwrap();
    save(&mut c, id, weighed).unwrap();
    assert!(save(&mut c, id, old).is_err());
    save(&mut c, id, assessment("2025-01-04")).unwrap();
    assert!(exit(&mut c, id, "2025-01-03").is_err());
    assert!(gaps::save_detail(&mut c, id, "admittedOn", "2025-01-04").is_err());
    exit(&mut c, id, "2025-01-05").unwrap();
    assert!(save(&mut c, id, weight("2025-01-06", 12)).is_err());
    assert!(save(&mut c, id, weight("2024-11-28", 12)).is_err());
    assert!(save(&mut c, id, weight("2025-01-01", 0)).is_err());
    assert!(save(&mut c, id, weight("9999-12-01", 12)).is_err());
    assert!(save(&mut c, id, weight("2025-02-31", 12)).is_err());
    let mut blank = assessment("2025-01-03");
    blank.note = Some("   ".into());
    assert!(save(&mut c, id, blank).is_err());
    drop(c);
    let mut c = db::open(dir.path()).unwrap();
    let data = card(&mut c, &pet.animal_id).unwrap().health;
    assert_eq!(data.len(), 2);
    assert_eq!(data[0].kind, "assessment");
    assert_eq!((data[1].revision, data[1].grams), (2, Some(830)));
    assert!(tasks(&mut c, "2026-04-04").is_empty());
}

#[test]
fn counters_follow_animal_and_year_and_only_offer_real_stay_dates() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let other = admit(&mut c, common::intake("other", "O-1")).unwrap();
    let mut input = common::intake("cat", "M-1");
    input.admitted_on = "2026-03-19".into();
    input.condition = Some("Stan przy przyjęciu".into());
    let cat = admit(&mut c, input).unwrap();
    let id = &cat.stay_id;
    assert_eq!(tasks(&mut c, "2026-03-19").len(), 2);
    assert!(tasks(&mut c, "2026-03-17").is_empty());
    save(&mut c, id, weight("2026-03-20", 3010)).unwrap();
    save(&mut c, id, assessment("2026-03-21")).unwrap();
    exit(&mut c, id, "2026-03-21").unwrap();
    assert!(tasks(&mut c, "2026-04-01").is_empty());
    let mut again = common::intake("cat", "");
    again.animal_id = Some(cat.animal_id.clone());
    again.admitted_on = "2026-04-02".into();
    let current = admit(&mut c, again).unwrap();
    let items = tasks(&mut c, "2026-04-02");
    assert_eq!(items.len(), 2);
    assert!(items.iter().all(|i| i.stay_id == current.stay_id
        && i.label.contains("1/2")
        && i.kind == "gap"
        && i.due_on.is_none()));
    save(&mut c, &current.stay_id, weight("2026-04-02", 3150)).unwrap();
    let remaining = tasks(&mut c, "2026-04-02");
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].field.as_deref(), Some("assessment"));
    assert_eq!(tasks(&mut c, "2027-01-01").len(), 2);
    let after_full_year = tasks(&mut c, "2028-01-01");
    assert_eq!(
        after_full_year
            .iter()
            .filter(|i| i.year == Some(2027))
            .count(),
        2
    );
    assert!(after_full_year
        .iter()
        .all(|i| i.animal_id != other.animal_id));
}

#[test]
fn short_closed_stay_only_flags_missing_documentation_known_by_discharge() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let mut admission = common::intake("dog", "L-1");
    admission.admitted_on = "2026-03-19".into();
    let first = admit(&mut c, admission).unwrap();
    save(&mut c, &first.stay_id, weight("2026-03-19", 9000)).unwrap();
    exit(&mut c, &first.stay_id, "2026-03-20").unwrap();
    let mut again = common::intake("dog", "");
    again.animal_id = Some(first.animal_id.clone());
    again.admitted_on = "2026-04-04".into();
    let second = admit(&mut c, again).unwrap();
    save(&mut c, &second.stay_id, assessment("2026-04-04")).unwrap();
    let archive: Vec<_> = tasks(&mut c, "2026-04-04")
        .into_iter()
        .filter(|i| i.stay_id == first.stay_id)
        .collect();
    assert_eq!(archive.len(), 1);
    assert_eq!(archive[0].field.as_deref(), Some("assessment"));
    assert!(archive[0].year.is_none() && !archive[0].label.contains("/2"));
    save(&mut c, &first.stay_id, assessment("2026-03-20")).unwrap();
    assert!(tasks(&mut c, "2026-04-04")
        .iter()
        .all(|i| i.stay_id != first.stay_id));
}
