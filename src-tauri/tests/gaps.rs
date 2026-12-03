mod common;
use diesel::prelude::*;
use ewidencja::{
    admission::{admit, card, fill_identity},
    db, gaps,
    handover::{save_handover, SenderKind},
    photo,
    schema::stays,
};
use tempfile::tempdir;

#[test]
fn animal_gaps_are_unique_and_stay_gaps_remain_on_each_archived_or_open_stay() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let dog = admit(&mut c, common::intake("dog", "")).unwrap();
    let first = &dog.stay_id;
    diesel::update(stays::table.find(first))
        .set(stays::ended_on.eq("2024-11-30"))
        .execute(&mut c)
        .unwrap();
    let archived = gaps::items(&mut c).unwrap();
    assert_eq!(archived.len(), 6);
    assert!(archived.iter().all(|g| g.animal_id == dog.animal_id
        && g.stay_id == *first
        && g.admitted_on == "2024-11-29"
        && g.kind == "gap"
        && g.due_on.is_none()));

    let mut return_visit = common::intake("dog", "");
    return_visit.animal_id = Some(dog.animal_id.clone());
    return_visit.admitted_on = "2024-12-01".into();
    return_visit.handover.sender_kind = Some(SenderKind::Unknown);
    let second = admit(&mut c, return_visit).unwrap().stay_id;
    let other = admit(&mut c, common::intake("other", "")).unwrap();
    let list = gaps::items(&mut c).unwrap();
    assert_eq!(
        list.iter().filter(|g| g.animal_id == dog.animal_id).count(),
        9
    );
    assert_eq!(
        list.iter()
            .filter(|g| g.animal_id == other.animal_id)
            .count(),
        6
    );
    for (target, provision) in [
        ("identity", "§ 11 pkt 1 lit. b"),
        ("identity", "§ 11 pkt 1 lit. i"),
        ("photo", "§ 11 pkt 7"),
    ] {
        assert_eq!(
            list.iter()
                .filter(|g| g.target == target
                    && g.source.contains(provision)
                    && g.stay_id == second
                    && g.admitted_on == "2024-12-01")
                .count(),
            1
        );
    }
    for stay in [first, &second] {
        for (target, provision) in [
            ("condition", "§ 11 pkt 2"),
            ("handover", "§ 11 pkt 3"),
            ("housing", "§ 11 pkt 8"),
        ] {
            assert!(list
                .iter()
                .any(|g| g.stay_id == *stay && g.target == target && g.source.contains(provision)));
        }
    }

    gaps::save_detail(&mut c, first, "condition", "  Bez widocznych ran  ").unwrap();
    gaps::save_detail(&mut c, first, "housing", "A1").unwrap();
    gaps::save_detail(&mut c, first, "housing", "B2").unwrap();
    assert!(gaps::save_detail(&mut c, first, "condition", " \n ").is_err());
    assert!(gaps::save_detail(&mut c, first, "sender_name", "Ktoś").is_err());
    assert!(gaps::save_detail(&mut c, "inny-pobyt", "housing", "K-3").is_err());
    let stays = card(&mut c, &dog.animal_id).unwrap().stays;
    assert_eq!(stays[1].housing.as_deref(), Some("B2"));
    assert_eq!(stays[1].condition.as_deref(), Some("Bez widocznych ran"));
    assert_eq!(stays[1].sender_name.as_deref(), Some("Straż miejska"));
    assert!(stays[0].housing.is_none() && stays[0].condition.is_none());
    assert!(stays[0].sender_name.is_none());
    let remaining = gaps::items(&mut c).unwrap();
    assert_eq!(remaining.iter().filter(|g| g.stay_id == *first).count(), 1);
    assert_eq!(remaining.iter().filter(|g| g.stay_id == second).count(), 6);
}

#[test]
fn only_missing_required_sender_fields_generate_a_gap_and_repairs_clear_it() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let mut intake = common::intake("cat", "");
    intake.condition = Some("Spokojny".into());
    intake.housing = Some("K-1".into());
    intake.municipality = None;
    let cat = admit(&mut c, intake.clone()).unwrap();
    fill_identity(&mut c, &cat.animal_id, Some("Fred"), None, true).unwrap();
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(3, 2)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    photo::attach(&mut c, &cat.animal_id, png.get_ref()).unwrap();
    for (kind, name, location, address, missing) in [
        (None, Some("Jan"), Some("Poznań"), Some("Lipowa 1"), true),
        (
            Some(SenderKind::Unknown),
            Some("Jan"),
            Some("Poznań"),
            Some("Lipowa 1"),
            true,
        ),
        (Some(SenderKind::Person), Some("Jan"), None, None, true),
        (
            Some(SenderKind::Organization),
            Some("Firma"),
            None,
            Some("Lipowa 1"),
            true,
        ),
        (
            Some(SenderKind::Shelter),
            None,
            Some("Poznań"),
            Some("Lipowa 1"),
            true,
        ),
        (
            Some(SenderKind::Shelter),
            Some("Schronisko"),
            Some("Poznań"),
            Some("Lipowa 1"),
            false,
        ),
        (
            Some(SenderKind::Person),
            Some("Jan"),
            None,
            Some("Lipowa 1"),
            false,
        ),
    ] {
        let mut handover = intake.handover.clone();
        handover.sender_kind = kind;
        handover.sender_name = name.map(str::to_owned);
        handover.sender_location = location.map(str::to_owned);
        handover.sender_address = address.map(str::to_owned);
        save_handover(&mut c, &cat.stay_id, handover).unwrap();
        let items = gaps::items(&mut c).unwrap();
        assert_eq!(items.len(), usize::from(missing));
        assert!(items
            .iter()
            .all(|g| g.target == "handover" && g.stay_id == cat.stay_id));
    }
}

#[test]
fn saved_bird_appears_in_the_facility_worklist_and_completed_gaps_disappear() {
    use ewidencja::worklist;

    let dir = tempdir().unwrap();
    let mut conn = db::open(dir.path()).unwrap();
    let mut bird = common::intake("other", "");
    bird.name = Some("Stach".into());
    bird.species_name = Some("ptak".into());
    bird.handover.sender_kind = Some(SenderKind::Unknown);
    let saved = admit(&mut conn, bird).unwrap();
    drop(conn);

    let mut conn = db::open(dir.path()).unwrap();
    let day = chrono::NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
    let items = worklist::list(&mut conn, day).unwrap();
    let mut fields: Vec<_> = items.iter().filter_map(|i| i.field.as_deref()).collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        [
            "condition",
            "handover",
            "housing",
            "photo",
            "registryNumber"
        ]
    );
    assert!(items.iter().all(|i| i.animal_id == saved.animal_id
        && i.stay_id == saved.stay_id
        && i.kind == "gap"
        && i.due_on.is_none()
        && !i.source.contains('§')));
    let stach = card(&mut conn, &saved.animal_id).unwrap();
    assert_eq!(stach.animal.name.as_deref(), Some("Stach"));
    assert_eq!(stach.animal.species_label, "ptak");
    let photo_gap = items.iter().find(|i| i.target == "photo").unwrap();
    assert_eq!(
        stach.animal.missing_photo.as_ref().unwrap().source,
        photo_gap.source
    );

    gaps::save_detail(&mut conn, &saved.stay_id, "housing", "Woliera 3").unwrap();
    let remaining = worklist::list(&mut conn, day).unwrap();
    assert_eq!(remaining.len(), 4);
    assert!(remaining.iter().all(|i| i.target != "housing"));
}

#[test]
fn municipality_edits_persist_per_stay_and_can_be_cleared() {
    let dir = tempdir().unwrap();
    let mut c = db::open(dir.path()).unwrap();
    let first = admit(&mut c, common::intake("cat", "K-1")).unwrap();
    diesel::update(stays::table.find(&first.stay_id))
        .set(stays::ended_on.eq("2024-12-01"))
        .execute(&mut c)
        .unwrap();
    let mut returning = common::intake("cat", "");
    returning.animal_id = Some(first.animal_id.clone());
    returning.admitted_on = "2024-12-03".into();
    returning.municipality = None;
    let second = admit(&mut c, returning).unwrap();
    gaps::save_detail(&mut c, &first.stay_id, "municipality", "  Puck  ").unwrap();
    gaps::save_detail(&mut c, &second.stay_id, "municipality", "Hel").unwrap();
    drop(c);
    let mut c = db::open(dir.path()).unwrap();
    let visits = card(&mut c, &first.animal_id).unwrap().stays;
    assert_eq!(visits[0].municipality.as_deref(), Some("Hel"));
    assert_eq!(visits[1].municipality.as_deref(), Some("Puck"));
    gaps::save_detail(&mut c, &first.stay_id, "municipality", " ").unwrap();
    gaps::save_detail(&mut c, &first.stay_id, "municipality", "").unwrap();
    let visits = card(&mut c, &first.animal_id).unwrap().stays;
    assert!(visits[1].municipality.is_none());
    assert_eq!(visits[0].municipality.as_deref(), Some("Hel"));
    assert!(gaps::save_detail(&mut c, "nieistniejący", "municipality", "").is_err());
    use ewidencja::schema::stay_detail_history as history;
    let previous = history::table
        .filter(history::stay_id.eq(&first.stay_id))
        .order(history::id)
        .select(history::municipality)
        .load::<Option<String>>(&mut c)
        .unwrap();
    assert_eq!(previous, [Some("Gmina A".into()), Some("Puck".into())]);
}
