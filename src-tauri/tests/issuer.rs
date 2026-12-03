mod common;
use base64::{engine::general_purpose::STANDARD, Engine};
use ewidencja::{admission, db, discharge, issuer, stay_exit};

#[test]
fn operator_imprint_is_optional_reviewed_before_issue_and_frozen_in_saved_copies() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    let stay = admission::admit(c, common::intake("dog", "EW-13"))
        .unwrap()
        .stay_id;
    let exit =
        serde_json::from_value(serde_json::json!({"reason":"release", "endedOn":"2024-12-01"}))
            .unwrap();
    stay_exit::save(c, &stay, exit, 0).unwrap();
    let first = discharge::preview(c, &stay).unwrap();
    assert!(!first.sections.iter().any(|s| s.title == "Podmiot wydający"));
    assert!(issuer::save(c, "", "Adres bez nazwy", 0).is_err());
    let saved = issuer::save(
        c,
        " Schronisko testowe ",
        "NIP, sąd i numer KRS\nAdres siedziby",
        0,
    )
    .unwrap();
    let bytes = include_bytes!("fixtures/wypis-0015.pdf");
    let pdf = STANDARD.encode(bytes);
    assert!(discharge::issue(c, &stay, 0, &first, &pdf).is_err());
    let review = discharge::preview(c, &stay).unwrap();
    assert_eq!(review.sections[0].rows[0].value, "Schronisko testowe");
    assert_eq!(
        review.sections[0].rows[1].value,
        "NIP, sąd i numer KRS\nAdres siedziby"
    );
    discharge::issue(c, &stay, 0, &review, &pdf).unwrap();
    assert!(issuer::save(c, "Inny podmiot", "", 0).is_err());
    issuer::save(c, "", "", saved.revision).unwrap();
    assert_eq!(discharge::preview(c, &stay).unwrap(), first);
    assert_eq!(discharge::list(c, &stay).unwrap()[0].document, review);
    assert_eq!(discharge::pdf(c, &stay, 1).unwrap(), bytes);
}
