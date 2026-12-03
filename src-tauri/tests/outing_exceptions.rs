mod common;
use common::intake;
use ewidencja::{admission::admit, db, outing_exceptions as ex};
use ex::Input;

fn draft(reason: &str, from: &str, through: Option<&str>) -> Input {
    Input {
        id: uuid::Uuid::new_v4().to_string(),
        revision: 0,
        reason: reason.into(),
        start: from.into(),
        end: through.map(str::to_string),
        voided: false,
    }
}

#[test]
fn exception_applies_only_on_its_dates_and_corrections_preserve_previous_revision() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let dog = admit(c, intake("dog", "S18")).unwrap();
    let mut input = draft("vet", "2024-12-01", Some("2024-12-05"));
    ex::save(c, &dog.stay_id, &input).unwrap();
    for day in ["2024-12-01", "2024-12-05"] {
        assert_eq!(ex::active_on(c, day).unwrap()[&dog.stay_id], ["vet"]);
    }
    assert!(ex::active_on(c, "2024-12-06").unwrap().is_empty());
    assert_eq!(ex::list(c, &dog.stay_id).unwrap().len(), 1);
    input.revision = 1;
    input.end = None;
    ex::save(c, &dog.stay_id, &input).unwrap();
    assert!(ex::save(c, &dog.stay_id, &input).is_err());
    assert_eq!(
        ex::active_on(c, "2024-12-06").unwrap()[&dog.stay_id],
        ["vet"]
    );
    input.revision = 2;
    input.voided = true;
    ex::save(c, &dog.stay_id, &input).unwrap();
    assert!(ex::active_on(c, "2024-12-06").unwrap().is_empty());
    assert!(ex::list(c, &dog.stay_id).unwrap().is_empty());
}

#[test]
fn rejects_another_species_wrong_stay_dates_and_unknown_reasons() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let cat = admit(c, intake("cat", "K1")).unwrap();
    let dog = admit(c, intake("dog", "P1")).unwrap();
    assert!(ex::save(c, &cat.stay_id, &draft("puppy", "2024-12-02", None)).is_err());
    assert!(ex::save(c, &dog.stay_id, &draft("puppy", "2024-11-28", None)).is_err());
    assert!(ex::save(c, &dog.stay_id, &draft("unknown", "2024-12-01", None)).is_err());
    assert!(ex::save(
        c,
        &dog.stay_id,
        &draft("vet", "2024-12-01", Some("2024-11-30"))
    )
    .is_err());
}

#[test]
fn actual_start_limits_stay_date_corrections_but_future_end_does_not_delay_release() {
    use ewidencja::{gaps, stay_exit};
    use serde_json::json;
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let dog = admit(c, intake("dog", "S19")).unwrap();
    ex::save(
        c,
        &dog.stay_id,
        &draft("puppy", "2024-12-03", Some("2025-03-31")),
    )
    .unwrap();
    assert!(
        gaps::save_detail(c, &dog.stay_id, "admittedOn", "2024-12-04")
            .unwrap_err()
            .contains("wyjątku")
    );
    let exit = |day| {
        serde_json::from_value::<stay_exit::ExitInput>(json!({"reason":"missing","endedOn":day}))
            .unwrap()
    };
    assert!(stay_exit::save(c, &dog.stay_id, exit("2024-12-02"), 0)
        .unwrap_err()
        .contains("wyjątku"));
    stay_exit::save(c, &dog.stay_id, exit("2024-12-03"), 0).unwrap();
    assert!(ex::active_on(c, "2024-12-04").unwrap().is_empty());
}
