mod common;
use ewidencja::{
    admission::{admit, card, list},
    db, photo,
};
use tempfile::tempdir;

#[test]
fn only_a_decodable_photo_clears_the_selected_animals_reminder() {
    let dir = tempdir().unwrap();
    let mut conn = db::open(dir.path()).unwrap();
    let cat = admit(&mut conn, common::intake("cat", "K")).unwrap();
    admit(&mut conn, common::intake("dog", "P")).unwrap();
    let other = admit(&mut conn, common::intake("other", "Z")).unwrap();
    assert!(photo::attach(&mut conn, &cat.animal_id, b"bad").is_err());
    assert_eq!(
        list(&mut conn, "")
            .unwrap()
            .iter()
            .filter(|r| r.missing_photo.is_some())
            .count(),
        3
    );
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(3, 2)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    for id in [&cat, &other] {
        photo::attach(&mut conn, &id.animal_id, png.get_ref()).unwrap();
    }
    drop(conn);
    let mut conn = db::open(dir.path()).unwrap();
    assert!(card(&mut conn, &cat.animal_id)
        .unwrap()
        .animal
        .missing_photo
        .is_none());
    assert_eq!(
        list(&mut conn, "P").unwrap()[0]
            .missing_photo
            .as_ref()
            .unwrap()
            .stay_id
            .len(),
        36
    );
    use diesel::prelude::*;
    use ewidencja::schema::photos;
    let original: Vec<u8> = photos::table
        .find(&cat.animal_id)
        .select(photos::original)
        .first(&mut conn)
        .unwrap();
    assert_eq!(&original, png.get_ref());
}
