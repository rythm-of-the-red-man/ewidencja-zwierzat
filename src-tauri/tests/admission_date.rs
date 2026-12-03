mod common;
use diesel::prelude::*;
use ewidencja::{
    admission::{admit, card},
    care, db, gaps,
    schema::stays,
    worklist,
};
use tempfile::tempdir;

fn change(c: &mut SqliteConnection, id: &str, day: &str) -> Result<(), String> {
    gaps::save_detail(c, id, "admittedOn", day)
}

#[test]
fn correcting_admission_recalculates_quarantine_chip_and_worklist_after_restart() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let stay = admit(&mut c, common::intake("dog", "P1")).unwrap();
    let mut input = care::read(&mut c, &stay.stay_id).unwrap().input;
    input.chip_status = Some("missing".into());
    care::save(&mut c, &stay.stay_id, input).unwrap();
    let stale = care::read(&mut c, &stay.stay_id).unwrap().input;
    change(&mut c, &stay.stay_id, "2024-12-19").unwrap();
    change(&mut c, &stay.stay_id, "2024-12-19").unwrap();
    assert!(care::save_for_admission(&mut c, &stay.stay_id, stale, Some("2024-11-29")).is_err());
    drop(c);
    let mut c = db::open(dir.path()).unwrap();
    let result = care::read(&mut c, &stay.stay_id).unwrap();
    assert_eq!(result.input.started_on.as_deref(), Some("2024-12-19"));
    assert_eq!(result.input.ended_on.as_deref(), Some("2025-01-03"));
    assert_eq!(result.planned_on.as_deref(), Some("2025-01-10"));
    let items = worklist::list(&mut c, "2025-01-08".parse().unwrap()).unwrap();
    assert!(items.iter().all(|i| i.admitted_on == "2024-12-19"));
    assert!(items
        .iter()
        .any(|i| i.due_on.as_deref() == Some("2025-01-10")));
    assert!(!items
        .iter()
        .any(|i| i.due_on.as_deref() == Some("2024-12-21")));
    assert_eq!(
        card(&mut c, &stay.animal_id).unwrap().stays[0].admitted_on,
        "2024-12-19"
    );
}

#[test]
fn explicit_dates_remain_fixed_even_when_they_match_an_automatic_date_again() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let id = admit(&mut c, common::intake("cat", "1")).unwrap().stay_id;
    let mut edit = care::read(&mut c, &id).unwrap().input;
    edit.ended_on = Some("2024-12-20".into());
    edit.chip_status = Some("missing".into());
    edit.booked_on = Some("2024-12-21".into());
    edit.vet_note = Some("Po kontroli".into());
    edit.vet_due_on = Some("2024-12-22".into());
    edit.marked_on = Some("2024-12-18".into());
    edit.marked_number = Some("123".into());
    edit.observations.push(care::Observation {
        on: "2024-12-05".into(),
        note: "Pije".into(),
    });
    care::save(&mut c, &id, edit.clone()).unwrap();
    edit.ended_on = Some("2024-12-14".into());
    care::save(&mut c, &id, edit.clone()).unwrap();
    change(&mut c, &id, "2024-11-28").unwrap();
    edit.started_on = Some("2024-11-28".into());
    let saved = care::read(&mut c, &id).unwrap();
    assert_eq!(saved.input, edit);
    assert_eq!(saved.standard_due_on.as_deref(), Some("2024-12-21"));
    assert_eq!(saved.planned_on.as_deref(), Some("2024-12-21"));
}

#[test]
fn invalid_corrections_leave_dates_and_other_stays_intact() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let first = admit(&mut c, common::intake("dog", "1")).unwrap();
    diesel::update(stays::table.find(&first.stay_id))
        .set(stays::ended_on.eq("2024-12-03"))
        .execute(&mut c)
        .unwrap();
    let mut next = common::intake("dog", "");
    next.animal_id = Some(first.animal_id.clone());
    next.admitted_on = "2024-12-07".into();
    let second = admit(&mut c, next).unwrap();
    let mut edit = care::read(&mut c, &second.stay_id).unwrap().input;
    edit.observations.push(care::Observation {
        on: "2024-12-09".into(),
        note: "Spokojny".into(),
    });
    care::save(&mut c, &second.stay_id, edit.clone()).unwrap();
    for invalid in ["", "2024-02-31", "9999-12-31", "2024-12-02", "2024-12-10"] {
        assert!(
            change(&mut c, &second.stay_id, invalid).is_err(),
            "{invalid}"
        );
        assert_eq!(care::read(&mut c, &second.stay_id).unwrap().input, edit);
    }
    assert!(change(&mut c, &first.stay_id, "2024-12-04").is_err());
    change(&mut c, &second.stay_id, "2024-12-03").unwrap();
    assert_eq!(
        card(&mut c, &first.animal_id).unwrap().stays[1].admitted_on,
        "2024-11-29"
    );
}

#[test]
fn archived_plans_and_other_species_keep_their_own_scope() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let cat = admit(&mut c, common::intake("cat", "A")).unwrap();
    diesel::update(stays::table.find(&cat.stay_id))
        .set(stays::ended_on.eq("2024-12-02"))
        .execute(&mut c)
        .unwrap();
    change(&mut c, &cat.stay_id, "2024-11-30").unwrap();
    assert_eq!(
        care::read(&mut c, &cat.stay_id)
            .unwrap()
            .input
            .ended_on
            .as_deref(),
        Some("2024-12-15")
    );
    assert_eq!(
        card(&mut c, &cat.animal_id).unwrap().stays[0]
            .ended_on
            .as_deref(),
        Some("2024-12-02")
    );
    let other = admit(&mut c, common::intake("other", "B")).unwrap().stay_id;
    change(&mut c, &other, "2024-11-27").unwrap();
    let result = care::read(&mut c, &other).unwrap();
    assert!(
        result.input.started_on.is_none()
            && result.input.ended_on.is_none()
            && result.planned_on.is_none()
    );
}

#[test]
fn conflicting_clinical_dates_explain_why_the_original_schedule_is_kept() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let stay = admit(&mut c, common::intake("dog", "C")).unwrap();
    for (field, label) in [
        ("bookedOn", "Ręcznie ustawiony"),
        ("vetDueOn", "lekarza"),
        ("markedOn", "Wykonanie"),
        ("startedOn", "Początek"),
    ] {
        let mut input = care::read(&mut c, &stay.stay_id).unwrap().input;
        input.chip_status = Some("missing".into());
        input.booked_on = None;
        input.vet_due_on = None;
        input.vet_note = None;
        input.marked_on = None;
        let date = Some("2024-12-02".into());
        match field {
            "bookedOn" => input.booked_on = date,
            "vetDueOn" => {
                input.vet_note = Some("Po kontroli".into());
                input.vet_due_on = date;
            }
            "markedOn" => input.marked_on = date,
            _ => input.started_on = date,
        }
        care::save(&mut c, &stay.stay_id, input.clone()).unwrap();
        let err = change(&mut c, &stay.stay_id, "2024-12-03").unwrap_err();
        assert!(err.contains(label) && err.contains("2024-12-02"), "{err}");
        assert_eq!(care::read(&mut c, &stay.stay_id).unwrap().input, input);
        assert_eq!(
            card(&mut c, &stay.animal_id).unwrap().stays[0].admitted_on,
            "2024-11-29"
        );
    }
}

#[test]
fn a_failed_reschedule_rolls_back_the_admission_and_both_history_entries() {
    use diesel::connection::SimpleConnection;
    use ewidencja::schema::{care_history, stay_detail_history};
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let stay = admit(&mut c, common::intake("cat", "D")).unwrap();
    c.batch_execute("CREATE TEMP TRIGGER fail_plan BEFORE UPDATE ON stay_care BEGIN SELECT RAISE(ABORT, 'simulate write failure'); END;").unwrap();
    assert!(change(&mut c, &stay.stay_id, "2024-12-01").is_err());
    assert_eq!(
        card(&mut c, &stay.animal_id).unwrap().stays[0].admitted_on,
        "2024-11-29"
    );
    assert_eq!(
        care::read(&mut c, &stay.stay_id)
            .unwrap()
            .input
            .ended_on
            .as_deref(),
        Some("2024-12-14")
    );
    assert_eq!(
        stay_detail_history::table
            .count()
            .get_result::<i64>(&mut c)
            .unwrap(),
        0
    );
    assert_eq!(
        care_history::table
            .count()
            .get_result::<i64>(&mut c)
            .unwrap(),
        0
    );
    c.batch_execute("DROP TRIGGER fail_plan").unwrap();
    change(&mut c, &stay.stay_id, "2024-12-01").unwrap();
}
