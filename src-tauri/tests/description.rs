mod common;
use ewidencja::{
    admission::{self, admit, card},
    db, worklist,
};
use serde_json::{json, Value};

fn intake(species: &str, description: Value) -> admission::Admission {
    let v = json!({"requestId":uuid::Uuid::new_v4().to_string(),"species":species,"speciesName":if species=="other" {Some("Ptak")} else {None}, "admittedOn":"2026-03-20","description":description});
    serde_json::from_value(v).unwrap()
}
fn description_gaps(c: &mut diesel::SqliteConnection) -> Vec<worklist::Item> {
    worklist::list(c, "2026-04-15".parse().unwrap())
        .unwrap()
        .into_iter()
        .filter(|i| i.target == "description")
        .collect()
}

#[test]
fn estimate_and_traits_survive_restart_and_belong_to_the_animal() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let data = json!({"estimatedAge":" 8–10 tygodni ", "estimatedOn":"2026-03-19","sex":"female","breed":"mieszaniec","coat":"rude","marks":"Nie stwierdzono"});
    let input = intake("dog", data);
    let dog = admit(&mut c, input.clone()).unwrap();
    assert_eq!(admit(&mut c, input).unwrap(), dog);
    drop(c);
    let mut c = db::open(dir.path()).unwrap();
    let stored = serde_json::to_value(card(&mut c, &dog.animal_id).unwrap()).unwrap();
    assert_eq!(stored["description"]["estimatedAge"], "8–10 tygodni");
    assert_eq!(stored["description"]["estimatedOn"], "2026-03-19");
    assert!(stored["description"]["bornOn"].is_null());
    assert_eq!(stored["description"]["revision"], 1);
    assert!(description_gaps(&mut c).is_empty());
}
#[test]
fn impossible_known_date_rolls_back_whole_admission_but_missing_data_allows_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let mut bad = intake("cat", json!({"bornOn":"2026-03-21"}));
    bad.generate_number = true;
    assert!(admit(&mut c, bad).is_err());
    assert!(admission::list(&mut c, "").unwrap().is_empty());
    assert_eq!(admission::suggest_number(&mut c).unwrap(), "EW-000001");
    let cat = admit(&mut c, intake("cat", Value::Null)).unwrap();
    admit(&mut c, intake("other", Value::Null)).unwrap();
    let tasks = description_gaps(&mut c);
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].stay_id, cat.stay_id);
    assert_eq!(tasks[0].field.as_deref(), Some("age"));
}

#[test]
fn return_reuses_description_and_correction_preserves_the_previous_revision() {
    use diesel::prelude::*;
    use ewidencja::{description, gaps, schema::animal_descriptions as versions, stay_exit};
    let dir = tempfile::tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let pet = admit(&mut c,intake("dog",json!({"estimatedAge":"około 1 roku","breed":"mieszaniec","sex":"female","coat":"rude"}))).unwrap();
    let missing = description_gaps(&mut c);
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].field.as_deref(), Some("marks"));
    stay_exit::save(
        &mut c,
        &pet.stay_id,
        serde_json::from_value(json!({"endedOn":"2026-03-22","reason":"missing"})).unwrap(),
        0,
    )
    .unwrap();
    assert_eq!(description_gaps(&mut c)[0].stay_id, pet.stay_id);
    let mut returning = intake("dog", Value::Null);
    returning.animal_id = Some(pet.animal_id.clone());
    returning.admitted_on = "2026-04-04".into();
    let next = admit(&mut c, returning).unwrap();
    let missing = description_gaps(&mut c);
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].stay_id, next.stay_id);
    let old = description::read(&mut c, &pet.animal_id)
        .unwrap()
        .unwrap()
        .description;
    let mut corrected = old.clone();
    corrected.estimated_age = None;
    corrected.born_on = Some("2026-03-01".into());
    corrected.marks = Some("Nie stwierdzono".into());
    description::save(&mut c, &pet.animal_id, corrected.clone(), 1).unwrap();
    description::save(&mut c, &pet.animal_id, corrected.clone(), 1).unwrap();
    assert!(description::save(&mut c, &pet.animal_id, old.clone(), 1).is_err());
    assert!(gaps::save_detail(&mut c, &pet.stay_id, "admittedOn", "2026-02-28").is_err());
    assert!(description_gaps(&mut c).is_empty());
    let saved = description::read(&mut c, &pet.animal_id).unwrap().unwrap();
    assert_eq!(saved.revision, 2);
    assert_eq!(saved.description, corrected);
    assert_eq!(
        versions::table
            .find((&pet.animal_id, 1))
            .select(description::Description::as_select())
            .first(&mut c)
            .unwrap(),
        old
    );
}
#[test]
fn invalid_estimates_and_dates_do_not_replace_partial_descriptions() {
    use ewidencja::description::{read, save, Description};
    let dir = tempfile::tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let bird = admit(&mut c, intake("other", json!({"coat":"zielone pióra"}))).unwrap();
    for invalid in [
        json!({"bornOn":"2025-02-30"}),
        json!({"bornOn":"2020-03-01","estimatedAge":"kilka miesięcy"}),
        json!({"estimatedAge":"  ","estimatedOn":"2026-03-19"}),
        json!({"estimatedAge":"8 tygodni","estimatedOn":"9999-12-01"}),
        json!({"sex":"unknown-value"}),
    ] {
        let input: Description = serde_json::from_value(invalid).unwrap();
        assert!(save(&mut c, &bird.animal_id, input, 1).is_err());
    }
    let stored = read(&mut c, &bird.animal_id).unwrap().unwrap();
    assert_eq!(stored.description.coat.as_deref(), Some("zielone pióra"));
    assert_eq!(stored.revision, 1);
    assert!(description_gaps(&mut c).is_empty());
}
