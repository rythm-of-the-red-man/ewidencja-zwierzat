mod common;

use chrono::NaiveDate;
use common::intake;
use diesel::{connection::SimpleConnection, prelude::*};
use ewidencja::{
    admission::{admit, list},
    care::{self, CareInput},
    db,
};
use serde_json::{json, Value};
use tempfile::tempdir;

fn input(v: Value) -> CareInput {
    serde_json::from_value(v).unwrap()
}
fn day(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

#[test]
fn each_dog_and_cat_stay_gets_its_own_quarantine_and_chip_plan() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    for (species, chip_status) in [("dog", "missing"), ("cat", "noncompliant")] {
        let mut admission = intake(species, species);
        admission.admitted_on = "2024-02-20".into();
        let first = admit(&mut c, admission).unwrap();
        let care = care::read(&mut c, &first.stay_id).unwrap();
        assert_eq!(care.input.started_on.as_deref(), Some("2024-02-20"));
        assert_eq!(care.input.ended_on.as_deref(), Some("2024-03-06"));
        assert_eq!(care.standard_due_on.as_deref(), Some("2024-03-13"));
        assert!(care.due_on.is_none() && care.planned_on.is_none());
        let mut input = care.input;
        input.chip_status = Some(chip_status.into());
        care::save(&mut c, &first.stay_id, input).unwrap();
        let saved = care::read(&mut c, &first.stay_id).unwrap();
        assert_eq!(saved.planned_on.as_deref(), Some("2024-03-13"));
        assert!(saved.input.booked_on.is_none() && saved.input.marked_on.is_none());
        assert!(saved.input.marked_number.is_none() && saved.input.observations.is_empty());
        use ewidencja::schema::stays;
        diesel::update(stays::table.find(&first.stay_id))
            .set(stays::ended_on.eq("2024-03-18"))
            .execute(&mut c)
            .unwrap();
        let mut returning = intake(species, "");
        returning.animal_id = Some(first.animal_id);
        returning.admitted_on = "2024-12-24".into();
        let second = admit(&mut c, returning).unwrap();
        let next = care::read(&mut c, &second.stay_id).unwrap();
        assert_eq!(next.input.started_on.as_deref(), Some("2024-12-24"));
        assert_eq!(next.input.ended_on.as_deref(), Some("2025-01-08"));
        assert_eq!(next.standard_due_on.as_deref(), Some("2025-01-15"));
        assert!(next.input.chip_status.is_none() && next.planned_on.is_none());
        assert_eq!(
            care::read(&mut c, &first.stay_id).unwrap().input,
            saved.input
        );
    }
}

#[test]
fn quarantine_end_starts_seven_calendar_days_for_a_known_missing_chip() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let stay = admit(&mut c, intake("dog", "P/1")).unwrap().stay_id;
    let mut facts = json!({"startedOn":"2024-11-29", "observations":[{"on":"2024-12-01", "note":"Bez objawów"}], "chipStatus":"missing"});
    care::save(&mut c, &stay, input(facts.clone())).unwrap();
    assert!(care::read(&mut c, &stay).unwrap().due_on.is_none());
    let missing_end = care::items(&mut c, day("2024-12-31")).unwrap();
    assert_eq!(missing_end.len(), 1);
    assert_eq!(missing_end[0].field.as_deref(), Some("endedOn"));
    assert_eq!(missing_end[0].kind, "gap");
    assert!(missing_end[0].due_on.is_none());
    facts["endedOn"] = json!("2024-12-30");
    care::save(&mut c, &stay, input(facts.clone())).unwrap();
    assert_eq!(
        care::read(&mut c, &stay).unwrap().due_on.as_deref(),
        Some("2025-01-06")
    );
    assert!(care::items(&mut c, day("2024-12-29")).unwrap().is_empty());
    for (today, kind) in [
        ("2024-12-30", "upcoming"),
        ("2025-01-06", "upcoming"),
        ("2025-01-07", "overdue"),
    ] {
        let items = care::items(&mut c, day(today)).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].kind, kind);
        assert_eq!(items[0].target, "chip");
        assert_eq!(items[0].due_on.as_deref(), Some("2025-01-06"));
        assert!(items[0].source.contains("2024-12-30"));
    }
    facts["chipStatus"] = Value::Null;
    care::save(&mut c, &stay, input(facts)).unwrap();
    let items = care::items(&mut c, day("2025-01-07")).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].kind, "gap");
    assert!(items[0].due_on.is_none());
}

#[test]
fn a_future_quarantine_can_be_rescheduled_without_recording_work_in_advance() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let stay = admit(&mut c, intake("dog", "A")).unwrap().stay_id;
    let mut plan = input(json!({
        "startedOn":"2096-02-20", "endedOn":"2096-02-28", "chipStatus":"missing"
    }));
    care::save(&mut c, &stay, plan.clone()).unwrap();
    let saved = care::read(&mut c, &stay).unwrap();
    assert_eq!(saved.due_on.as_deref(), Some("2096-03-06"));
    assert!(care::items(&mut c, day("2096-02-19")).unwrap().is_empty());
    for today in ["2096-02-20", "2096-02-27"] {
        let items = care::items(&mut c, day(today)).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].field.as_deref(), Some("observations"));
    }
    plan.ended_on = Some("2096-03-03".into());
    care::save(&mut c, &stay, plan.clone()).unwrap();
    let revised = care::read(&mut c, &stay).unwrap();
    assert_eq!(revised.planned_on.as_deref(), Some("2096-03-10"));
    assert_eq!(revised.due_on.as_deref(), Some("2096-03-10"));
    assert!(revised.input.booked_on.is_none() && revised.input.marked_on.is_none());
    assert!(revised.input.marked_number.is_none() && revised.input.observations.is_empty());
    assert!(chip_items(&mut c, "2096-02-28").is_empty());
    assert_eq!(
        chip_items(&mut c, "2096-03-03")[0].due_on.as_deref(),
        Some("2096-03-10")
    );
    let mut observation = plan.clone();
    observation.observations.push(care::Observation {
        on: "2096-02-21".into(),
        note: "Je".into(),
    });
    assert!(care::save(&mut c, &stay, observation).is_err());
    let mut marking = plan.clone();
    marking.marked_on = Some("2096-03-10".into());
    marking.marked_number = Some("00123".into());
    assert!(care::save(&mut c, &stay, marking).is_err());
    assert_eq!(care::read(&mut c, &stay).unwrap().input, plan);
}

#[test]
fn an_early_exit_preserves_the_previous_plan_and_allows_historical_corrections() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let stay = admit(&mut c, intake("dog", "A")).unwrap().stay_id;
    let mut input = input(json!({
        "startedOn":"2024-11-29", "endedOn":"2024-12-14", "chipStatus":"missing",
        "observations":[{"on":"2024-11-30", "note":"Je"}]
    }));
    care::save(&mut c, &stay, input.clone()).unwrap();
    c.batch_execute("UPDATE stays SET ended_on='2024-12-02'")
        .unwrap();
    input.observations[0].note = "Je i pije".into();
    care::save(&mut c, &stay, input.clone()).unwrap();
    assert_eq!(care::read(&mut c, &stay).unwrap().input, input);
    let items = care::items(&mut c, day("2024-12-30")).unwrap();
    assert!(items.iter().any(|i| i.field.as_deref() == Some("endedOn")));
    assert!(items.iter().all(|i| i.kind == "gap" && i.due_on.is_none()));
    let mut invalid = input.clone();
    invalid.ended_on = Some("2024-12-15".into());
    assert!(care::save(&mut c, &stay, invalid).is_err());
    let mut invalid = input.clone();
    invalid.observations[0].on = "2024-12-03".into();
    assert!(care::save(&mut c, &stay, invalid).is_err());
    input.ended_on = Some("2024-12-02".into());
    care::save(&mut c, &stay, input.clone()).unwrap();
    assert_eq!(care::read(&mut c, &stay).unwrap().input, input);
    assert!(care::items(&mut c, day("2024-12-30"))
        .unwrap()
        .iter()
        .all(|i| i.target == "chip"));
}

#[test]
fn individual_recommendations_with_and_without_a_date_replace_the_default() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let stay = admit(&mut c, intake("cat", "K")).unwrap().stay_id;
    let mut facts = json!({"startedOn":"2024-11-29", "endedOn":"2024-12-16", "observations":[{"on":"2024-11-29", "note":"Je i pije"}], "chipStatus":"noncompliant", "vetNote":"Po kontroli", "vetDueOn":"2025-01-16"});
    care::save(&mut c, &stay, input(facts.clone())).unwrap();
    assert!(care::items(&mut c, day("2024-12-23")).unwrap().is_empty());
    let items = care::items(&mut c, day("2025-01-16")).unwrap();
    assert_eq!(items[0].due_on.as_deref(), Some("2025-01-16"));
    assert!(items[0].source.contains("Po kontroli"));
    facts["vetDueOn"] = Value::Null;
    care::save(&mut c, &stay, input(facts.clone())).unwrap();
    let pending = care::items(&mut c, day("2025-01-17")).unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].kind, "gap");
    assert!(pending[0].source.contains("Po kontroli"));
    assert!(pending[0].due_on.is_none());
    assert!(care::read(&mut c, &stay).unwrap().due_on.is_none());
    facts["markedOn"] = json!("2025-01-10");
    facts["markedNumber"] = json!("00123");
    care::save(&mut c, &stay, input(facts)).unwrap();
    assert!(care::items(&mut c, day("2025-01-17")).unwrap().is_empty());
    assert_eq!(list(&mut c, "00123").unwrap().len(), 1);
}

#[test]
fn historical_corrections_preserve_later_identity_and_open_separate_gaps() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let mut a = intake("dog", "A");
    a.chip = Some("000FIRST".into());
    let first = admit(&mut c, a).unwrap();
    let before = care::read(&mut c, &first.stay_id).unwrap().input;
    assert_eq!(before.admission_chip.as_deref(), Some("000FIRST"));
    assert!(before.chip_status.is_none());
    c.batch_execute("UPDATE stays SET ended_on='2024-12-24'")
        .unwrap();
    let mut a = intake("dog", "");
    a.animal_id = Some(first.animal_id.clone());
    a.admitted_on = "2024-12-25".into();
    let second = admit(&mut c, a).unwrap();
    care::save(
        &mut c,
        &second.stay_id,
        input(json!({"chipStatus":"compliant", "admissionChip":"000LATEST"})),
    )
    .unwrap();
    care::save(&mut c, &first.stay_id, input(json!({"chipStatus":"missing", "startedOn":"2024-11-29", "endedOn":"2024-12-14", "markedOn":"2024-12-16", "markedNumber":"000HISTORY"}))).unwrap();
    assert_eq!(list(&mut c, "000LATEST").unwrap().len(), 1);
    assert!(list(&mut c, "000HISTORY").unwrap().is_empty());
    assert_eq!(
        care::read(&mut c, &first.stay_id)
            .unwrap()
            .input
            .marked_number
            .as_deref(),
        Some("000HISTORY")
    );
    care::save(
        &mut c,
        &first.stay_id,
        input(json!({"chipStatus":"missing", "startedOn":"2024-11-29", "endedOn":"2024-12-14"})),
    )
    .unwrap();
    assert_eq!(
        care::read(&mut c, &first.stay_id)
            .unwrap()
            .due_on
            .as_deref(),
        Some("2024-12-21")
    );
    let items = care::items(&mut c, day("2024-12-30")).unwrap();
    assert!(items
        .iter()
        .any(|item| item.stay_id == first.stay_id && item.target == "chip" && item.kind == "gap"));
    assert!(items.iter().all(|item| item.kind == "gap"));
}

#[test]
fn bad_dates_observations_and_chip_collisions_leave_saved_facts_intact() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let mut occupied = intake("cat", "K");
    occupied.chip = Some("OCCUPIED".into());
    admit(&mut c, occupied).unwrap();
    let stay = admit(&mut c, intake("dog", "P")).unwrap().stay_id;
    let facts = json!({"startedOn":"2024-11-30", "endedOn":"2024-12-14", "observations":[{"on":"2024-12-01", "note":"Je"}], "chipStatus":"missing"});
    care::save(&mut c, &stay, input(facts.clone())).unwrap();
    for invalid in [
        json!({"endedOn":"2024-11-29"}),
        json!({"startedOn":"2024-11-28"}),
        json!({"endedOn":"2024-12-8"}),
        json!({"endedOn":"2024-02-30"}),
        json!({"observations":[{"on":"2024-12-15", "note":"Je"}]}),
        json!({"observations":[{"on":"2024-12-10", "note":"   "}]}),
        json!({"vetDueOn":"2025-01-01"}),
        json!({"markedOn":"2024-12-21", "markedNumber":"OCCUPIED"}),
    ] {
        let mut attempt = facts.clone();
        attempt
            .as_object_mut()
            .unwrap()
            .extend(invalid.as_object().unwrap().clone());
        assert!(care::save(&mut c, &stay, input(attempt)).is_err());
    }
    let persisted = care::read(&mut c, &stay).unwrap().input;
    assert_eq!(persisted.observations.len(), 1);
    assert_eq!(persisted.observations[0].note, "Je");
    assert_eq!(persisted.ended_on.as_deref(), Some("2024-12-14"));
    assert!(persisted.marked_on.is_none());
    c.batch_execute("UPDATE stays SET ended_on='2024-12-23'")
        .unwrap();
    let mut invalid = facts;
    invalid["markedOn"] = json!("2024-12-24");
    assert!(care::save(&mut c, &stay, input(invalid)).is_err());
}

#[test]
fn correction_survives_reopen_and_retries_do_not_duplicate_history_or_observations() {
    use ewidencja::schema::care_history;
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let stay = admit(&mut c, intake("dog", "A")).unwrap().stay_id;
    let mut facts = json!({"startedOn":"2024-11-29", "observations":[{"on":"2024-12-01", "note":"Pierwszy wpis"}]});
    care::save(&mut c, &stay, input(facts.clone())).unwrap();
    facts["observations"][0]["note"] = json!("Skorygowany wpis");
    care::save(&mut c, &stay, input(facts.clone())).unwrap();
    let history = care_history::table
        .select(care_history::previous_data)
        .load::<String>(&mut c)
        .unwrap();
    assert!(history.iter().any(|old| old.contains("Pierwszy wpis")));
    care::save(&mut c, &stay, input(facts)).unwrap();
    drop(c);
    let mut c = db::open(dir.path()).unwrap();
    let current = care::read(&mut c, &stay).unwrap().input;
    assert_eq!(current.observations.len(), 1);
    assert_eq!(current.observations[0].note, "Skorygowany wpis");
    assert_eq!(
        care_history::table
            .count()
            .get_result::<i64>(&mut c)
            .unwrap(),
        history.len() as i64
    );
}

#[test]
fn rabbits_have_no_statutory_care_work_items() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let stay = admit(&mut c, intake("other", "R")).unwrap().stay_id;
    let care = care::read(&mut c, &stay).unwrap();
    assert!(care.input.started_on.is_none() && care.input.ended_on.is_none());
    assert!(care.standard_due_on.is_none() && care.due_on.is_none() && care.planned_on.is_none());
    assert!(care::items(&mut c, day("2025-05-01")).unwrap().is_empty());
}

#[test]
fn noncompliant_number_and_partial_marking_are_kept_as_separate_facts() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let stay = admit(&mut c, intake("dog", "A")).unwrap().stay_id;
    let mut facts =
        json!({"chipStatus":"noncompliant","admissionChip":"000OLD","endedOn":"2024-12-30"});
    care::save(&mut c, &stay, input(facts.clone())).unwrap();
    assert_eq!(
        care::read(&mut c, &stay)
            .unwrap()
            .input
            .admission_chip
            .as_deref(),
        Some("000OLD")
    );
    assert_eq!(list(&mut c, "000OLD").unwrap().len(), 1);
    for (on, number) in [(Some("2025-01-02"), None), (None, Some("000NEW"))] {
        facts["markedOn"] = json!(on);
        facts["markedNumber"] = json!(number);
        care::save(&mut c, &stay, input(facts.clone())).unwrap();
        let chips: Vec<_> = care::items(&mut c, day("2025-01-07"))
            .unwrap()
            .into_iter()
            .filter(|i| i.target == "chip")
            .collect();
        assert_eq!(chips.len(), 1);
        assert_eq!(chips[0].kind, "gap");
        assert!(chips[0].due_on.is_none());
    }
    assert_eq!(list(&mut c, "000NEW").unwrap().len(), 1);
    assert!(list(&mut c, "000OLD").unwrap().is_empty());
}

#[test]
fn quarantine_gaps_link_to_missing_dates_in_open_and_closed_stays() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let stay = admit(&mut c, intake("dog", "A")).unwrap().stay_id;
    care::save(&mut c, &stay, input(json!({"startedOn":"2024-11-29"}))).unwrap();
    let fields = |c: &mut SqliteConnection| {
        let mut fields: Vec<_> = care::items(c, day("2025-01-01"))
            .unwrap()
            .into_iter()
            .filter(|i| i.target == "quarantine")
            .map(|i| serde_json::to_value(i).unwrap()["field"].clone())
            .collect();
        fields.sort_by_key(|v| v.as_str().unwrap_or_default().to_owned());
        fields
    };
    assert_eq!(
        fields(&mut c),
        vec![json!("endedOn"), json!("observations")]
    );
    c.batch_execute("UPDATE stays SET ended_on='2024-12-30'")
        .unwrap();
    assert_eq!(
        fields(&mut c),
        vec![json!("endedOn"), json!("observations")]
    );
}

fn chip_items(c: &mut SqliteConnection, today: &str) -> Vec<ewidencja::worklist::Item> {
    care::items(c, day(today))
        .unwrap()
        .into_iter()
        .filter(|i| i.target == "chip")
        .collect()
}

#[test]
fn standard_date_is_visible_before_selecting_chip_status_on_dog_and_cat_cards() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    for species in ["dog", "cat", "other"] {
        let stay = admit(&mut c, intake(species, species)).unwrap().stay_id;
        care::save(&mut c, &stay, input(json!({"endedOn":"2024-12-30"}))).unwrap();
        let care = serde_json::to_value(care::read(&mut c, &stay).unwrap()).unwrap();
        assert_eq!(
            care["standardDueOn"],
            if species == "other" {
                Value::Null
            } else {
                json!("2025-01-06")
            }
        );
        assert!(care["dueOn"].is_null());
    }
}

#[test]
fn booking_before_quarantine_ends_generates_only_a_shelter_reminder() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let stay = admit(&mut c, intake("dog", "A")).unwrap().stay_id;
    let facts = json!({"chipStatus":"missing", "bookedOn":"2025-01-09"});
    care::save(&mut c, &stay, input(facts)).unwrap();
    drop(c);
    let mut c = db::open(dir.path()).unwrap();
    let current = serde_json::to_value(care::read(&mut c, &stay).unwrap()).unwrap();
    assert_eq!(current["input"]["bookedOn"], "2025-01-09");
    assert_eq!(current["input"]["awaitingVet"], false);
    assert!(current["input"]["markedOn"].is_null());
    assert!(current["input"]["markedNumber"].is_null());
    assert!(current["dueOn"].is_null());
    assert!(chip_items(&mut c, "2025-01-01").is_empty());
    for (today, kind) in [
        ("2025-01-02", "upcoming"),
        ("2025-01-09", "upcoming"),
        ("2025-01-10", "overdue"),
    ] {
        let items = chip_items(&mut c, today);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].field.as_deref(), Some("bookedOn"));
        assert_eq!(items[0].due_on.as_deref(), Some("2025-01-09"));
        assert_eq!(items[0].kind, kind);
        assert!(items[0].label.to_lowercase().contains("zaplanowan"));
        assert!(!items[0].source.contains('§'));
    }
}

#[test]
fn booking_cannot_hide_an_overdue_deadline_and_matching_days_share_a_reminder() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let stay = admit(&mut c, intake("dog", "A")).unwrap().stay_id;
    let mut facts =
        json!({"chipStatus":"noncompliant","endedOn":"2024-12-30","bookedOn":"2025-01-12"});
    care::save(&mut c, &stay, input(facts.clone())).unwrap();
    let items = chip_items(&mut c, "2025-01-07");
    assert_eq!(items.len(), 2);
    assert!(items.iter().any(|i| i.field.as_deref() == Some("markedOn")
        && i.kind == "overdue"
        && i.due_on.as_deref() == Some("2025-01-06")
        && i.source.contains("§ 10")));
    assert!(items.iter().any(|i| i.field.as_deref() == Some("bookedOn")
        && i.kind == "upcoming"
        && i.due_on.as_deref() == Some("2025-01-12")));
    facts["bookedOn"] = json!("2025-01-06");
    care::save(&mut c, &stay, input(facts)).unwrap();
    let items = chip_items(&mut c, "2025-01-07");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].kind, "overdue");
    assert!(items[0].source.contains("§ 10"));
    assert!(items[0].label.to_lowercase().contains("zaplanowan"));
}

#[test]
fn awaiting_vet_preserves_standard_deadline_until_actual_advice_is_saved() {
    use ewidencja::schema::care_history;
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let stay = admit(&mut c, intake("cat", "A")).unwrap().stay_id;
    let mut facts = json!({"chipStatus":"missing","endedOn":"2024-12-30","awaitingVet":true});
    care::save(&mut c, &stay, input(facts.clone())).unwrap();
    assert_eq!(
        care::read(&mut c, &stay).unwrap().due_on.as_deref(),
        Some("2025-01-06")
    );
    let items = chip_items(&mut c, "2025-01-07");
    assert_eq!(items.len(), 2);
    assert!(items.iter().any(|i| i.field.as_deref() == Some("vetNote")
        && i.kind == "gap"
        && i.due_on.is_none()
        && !i.source.contains('§')));
    assert!(items
        .iter()
        .any(|i| i.field.as_deref() == Some("markedOn") && i.kind == "overdue"));
    facts["awaitingVet"] = json!(false);
    facts["vetNote"] = json!("Po kontroli");
    facts["vetDueOn"] = json!("2025-02-01");
    care::save(&mut c, &stay, input(facts.clone())).unwrap();
    drop(c);
    let mut c = db::open(dir.path()).unwrap();
    let saved = serde_json::to_value(care::read(&mut c, &stay).unwrap()).unwrap();
    assert_eq!(saved["input"]["vetNote"], "Po kontroli");
    assert_eq!(saved["dueOn"], "2025-02-01");
    assert_eq!(saved["standardDueOn"], "2025-01-06");
    assert!(chip_items(&mut c, "2025-01-07").is_empty());
    let history = care_history::table
        .select(care_history::previous_data)
        .load::<String>(&mut c)
        .unwrap();
    assert!(history
        .iter()
        .map(|old| serde_json::from_str::<Value>(old).unwrap())
        .any(|old| old["awaitingVet"] == true));
    facts["vetDueOn"] = Value::Null;
    care::save(&mut c, &stay, input(facts)).unwrap();
    let items = chip_items(&mut c, "2025-01-07");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].field.as_deref(), Some("vetNote"));
    assert!(items[0].source.contains("Po kontroli"));
}

#[test]
fn invalid_plans_do_not_replace_saved_data() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let stay = admit(&mut c, intake("dog", "A")).unwrap().stay_id;
    let original = json!({"chipStatus":"missing","bookedOn":"2025-01-05"});
    care::save(&mut c, &stay, input(original.clone())).unwrap();
    for changes in [
        json!({"bookedOn":"2024-11-28"}),
        json!({"bookedOn":"2025-02-30"}),
        json!({"awaitingVet":true, "vetNote":"Po kontroli"}),
    ] {
        let mut facts = original.clone();
        facts
            .as_object_mut()
            .unwrap()
            .extend(changes.as_object().unwrap().clone());
        assert!(care::save(&mut c, &stay, input(facts)).is_err());
    }
    let saved = serde_json::to_value(care::read(&mut c, &stay).unwrap().input).unwrap();
    assert_eq!(saved["bookedOn"], "2025-01-05");
}

#[test]
fn partial_marking_and_closed_stays_show_only_factual_gaps_regardless_of_plans() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let stay = admit(&mut c, intake("dog", "A")).unwrap().stay_id;
    for (on, number, closed, field) in [
        (Some("2025-01-05"), None, false, Some("markedNumber")),
        (None, Some("00123"), false, Some("markedOn")),
        (Some("2025-01-05"), Some("00123"), false, None),
        (None, None, true, Some("markedOn")),
    ] {
        if closed {
            c.batch_execute("UPDATE stays SET ended_on='2025-01-06'")
                .unwrap();
        }
        let facts = json!({"chipStatus":"missing","endedOn":"2024-12-30","bookedOn":"2025-01-05","awaitingVet":true,"markedOn":on,"markedNumber":number});
        care::save(&mut c, &stay, input(facts)).unwrap();
        let items = chip_items(&mut c, "2025-01-07");
        assert_eq!(
            items
                .iter()
                .map(|i| i.field.as_deref().unwrap())
                .collect::<Vec<_>>(),
            field.into_iter().collect::<Vec<_>>()
        );
        assert!(items.iter().all(|i| i.kind == "gap"));
    }
}

#[test]
fn automatic_date_follows_the_applicable_deadline_and_manual_booking_survives_corrections() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let stay = admit(&mut c, intake("dog", "A")).unwrap().stay_id;
    let mut facts = json!({"chipStatus":"missing","awaitingVet":true});
    for (changes, planned, due) in [
        (json!({}), None, None),
        (
            json!({"endedOn":"2024-12-30"}),
            Some("2025-01-06"),
            Some("2025-01-06"),
        ),
        (
            json!({"endedOn":"2024-12-31"}),
            Some("2025-01-07"),
            Some("2025-01-07"),
        ),
        (
            json!({"bookedOn":"2025-01-05"}),
            Some("2025-01-05"),
            Some("2025-01-07"),
        ),
        (
            json!({"endedOn":"2025-01-01"}),
            Some("2025-01-05"),
            Some("2025-01-08"),
        ),
        (
            json!({"bookedOn":null,"awaitingVet":false,"vetNote":"Po kontroli"}),
            None,
            None,
        ),
        (
            json!({"vetDueOn":"2025-01-22"}),
            Some("2025-01-22"),
            Some("2025-01-22"),
        ),
        (
            json!({"markedOn":"2025-01-14","markedNumber":"00123"}),
            Some("2025-01-22"),
            Some("2025-01-22"),
        ),
    ] {
        facts
            .as_object_mut()
            .unwrap()
            .extend(changes.as_object().unwrap().clone());
        care::save(&mut c, &stay, input(facts.clone())).unwrap();
        drop(c);
        c = db::open(dir.path()).unwrap();
        let current = serde_json::to_value(care::read(&mut c, &stay).unwrap()).unwrap();
        assert_eq!(current["plannedOn"], json!(planned));
        assert_eq!(current["dueOn"], json!(due));
        for key in ["bookedOn", "awaitingVet", "markedOn", "markedNumber"] {
            assert_eq!(current["input"][key], facts[key]);
        }
    }
}
