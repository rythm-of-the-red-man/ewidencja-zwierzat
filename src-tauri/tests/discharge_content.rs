use diesel::{connection::SimpleConnection, SqliteConnection};
use ewidencja::{
    db,
    discharge_content::{preview, Document},
};

fn contents(c: &mut SqliteConnection, stay: &str) -> Document {
    preview(c, stay).unwrap()
}

fn value<'a>(doc: &'a Document, label: &str) -> &'a str {
    &doc.sections
        .iter()
        .flat_map(|s| &s.rows)
        .find(|r| r.label == label)
        .unwrap()
        .value
}

#[test]
fn release_uses_corrected_records_and_only_the_selected_or_earlier_stays() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    c.batch_execute("
        INSERT INTO animals(id,species,name,registry_number,chip) VALUES('a','cat','Miłka','K-18','PRYWATNE-PÓŹNIEJSZY-CZIP');
        INSERT INTO stays(id,animal_id,admitted_on,ended_on,request_id) VALUES('p','a','2025-01-03','2025-01-22','p');
        INSERT INTO stays(id,animal_id,admitted_on,ended_on,request_id,sender_name,sender_address,housing,condition)
          VALUES('s','a','2025-02-01','2025-02-19','s','PRYWATNE-NADAWCA','PRYWATNE-ADRES','PRYWATNE-KOJEC','PRYWATNE-OPIS-PRZYJĘCIA');
        INSERT INTO stay_exits(stay_id,revision,ended_on,reason,party,name,surname,address)
          VALUES('s',1,'2025-02-19','release','person','PRYWATNE-IMIĘ','PRYWATNE-NAZWISKO','PRYWATNE-ADRESAT');
        INSERT INTO stays(id,animal_id,admitted_on,request_id) VALUES('l','a','2025-02-19','l');
        INSERT INTO animal_descriptions(animal_id,revision,estimated_age,estimated_on,sex,breed,coat,marks)
          VALUES('a',1,'ok. 2 lata','2025-01-07','female','europejski','bure','blizna na uchu');
        UPDATE stay_care SET chip_status='noncompliant',admission_chip='STARY-NIEZGODNY',marked_number='ZGODNY-123',marked_on='2025-02-16' WHERE stay_id='s';
        INSERT INTO quarantine_observations(stay_id,observed_on,note) VALUES('s','2025-02-05','Apetyt prawidłowy'), ('p','2025-01-06','PRYWATNE-INNA-KWARANTANNA');
        INSERT INTO health_entries(id,revision,stay_id,kind,observed_on,grams,note) VALUES
          ('h',1,'s','weight','2025-02-15',99999,NULL),('h',2,'s','weight','2025-02-16',4125,NULL),
          ('hh',1,'l','weight','2025-02-19',77777,NULL),('hp',1,'p','assessment','2025-01-21',NULL,'Prawidłowa kondycja'),
          ('hl',1,'l','assessment','2025-02-19',NULL,'PRYWATNE-PÓŹNIEJSZA-OCENA');
        INSERT INTO vaccination_entries(id,revision,animal_id,stay_id,kind,occurred_on,disease_codes,note,due_on) VALUES
          ('v',1,'a',NULL,'given','2025-01-01','rabies','PRYWATNE-PRZED-KOREKTĄ',NULL),
          ('v',2,'a',NULL,'given','2025-01-02','rabies','szczepienie z książeczki',NULL),
          ('v2',1,'a','p','given','2025-01-07','custom','szczepienie dodatkowe',NULL),
          ('v3',1,'a','s','plan','2025-02-04','herpesvirus','PRYWATNE-PLAN','2025-03-01'),
          ('v4',1,'a','l','given','2025-02-19','panleukopenia','PRYWATNE-INNY-POBYT',NULL),
          ('v5',1,'a',NULL,'given','2025-02-20','calicivirus','PRYWATNE-PO-DACIE',NULL),
          ('v6',1,'a','s','first','2025-02-17','rabies','PRYWATNE-BRAK-HISTORII',NULL),
          ('v7',1,'a','s','unknown','2025-02-17','rabies','PRYWATNE-NIEZNANA-HISTORIA',NULL);
        INSERT INTO clinical_records(id,stay_id) VALUES ('exam','s'),('pre','p'),('endo','s'),('ecto','s'),('treat','s'),('ster','p'),('later','l'),('actual-check','s'),('void','s');
        INSERT INTO clinical_revisions(id,revision,kind,occurred_on,note,external,voided) VALUES
          ('exam',1,'exam','2025-02-02','USG brzucha',0,0),('pre',1,'prevention','2025-01-10','Profilaktyka jamy ustnej',0,0),
          ('endo',1,'deworming','2025-02-03','Odrobaczenie preparatem',0,0),('ecto',1,'externalParasites','2025-02-03','Ochrona przed kleszczami',0,0),
          ('treat',1,'treatment','2025-02-06','PRYWATNE-STARY-ZABIEG',0,0),('treat',2,'treatment','2025-02-07','Leczenie ucha',0,0),
          ('ster',1,'sterilization','2024-12-01','',1,0),('later',1,'exam','2025-02-10','PRYWATNE-WCZEŚNIEJSZA-DATA-INNY-POBYT',1,0),
          ('actual-check',1,'checkup','2025-02-09','Otoskopia kontrolna',0,0),
          ('void',1,'checkup','2025-02-11','PRYWATNE-WYCOFANE',0,0),('void',2,'checkup','2025-02-11','PRYWATNE-WYCOFANE',0,1);
        UPDATE clinical_revisions SET due_on='2025-02-18' WHERE id='exam';
    ").unwrap();
    let doc = contents(c, "s");
    let printed = serde_json::to_string(&doc.sections).unwrap();
    for expected in [
        "Kot",
        "Miłka",
        "K-18",
        "ok. 2 lata",
        "07.01.2025",
        "Samica",
        "europejski",
        "bure",
        "blizna na uchu",
        "4,125 kg",
        "16.02.2025",
        "Prawidłowa kondycja",
        "21.01.2025",
        "ZGODNY-123",
        "01.02.2025",
        "Apetyt prawidłowy",
        "wścieklizna",
        "szczepienie z książeczki",
        "szczepienie dodatkowe",
        "USG brzucha",
        "Profilaktyka jamy ustnej",
        "Odrobaczenie preparatem",
        "Ochrona przed kleszczami",
        "Leczenie ucha",
        "Otoskopia kontrolna",
        "01.12.2024",
    ] {
        assert!(printed.contains(expected), "Brakuje {expected}: {printed}");
    }
    assert!(doc.missing.is_empty(), "{:?}", doc.missing);
    assert!(!printed.contains("PRYWATNE"), "{printed}");
    assert!(
        !printed.contains("18.02.2025"),
        "Zaplanowana kontrola pojawiła się wśród czynności wykonanych"
    );
    assert!(!printed.contains("99,999") && !printed.contains("77,777"));
    assert_eq!(doc.format_version, 1);
    assert_eq!(
        serde_json::from_str::<Document>(&serde_json::to_string(&doc).unwrap()).unwrap(),
        doc
    );
}

#[test]
fn short_stay_keeps_plans_separate_from_facts_and_does_not_invent_negatives() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    c.batch_execute("
        INSERT INTO animals(id,species,chip) VALUES('a','dog','PRYWATNE-NOWY-NUMER');
        INSERT INTO stays(id,animal_id,admitted_on,ended_on,request_id,recorded_at) VALUES
          ('s','a','2025-03-01','2025-03-01','s','2025-03-01T10:00:00Z'),
          ('l','a','2025-03-01','2025-03-01','l','2025-03-01T10:00:00Z');
        INSERT INTO animal_descriptions(animal_id,revision,estimated_age,estimated_on) VALUES('a',1,'PRYWATNE-PÓŹNIEJSZY-WIEK','2025-03-02');
        UPDATE stay_care SET admission_chip=NULL, chip_status='missing',booked_on='2025-03-10' WHERE stay_id='s';
        INSERT INTO clinical_records(id,stay_id) VALUES ('law','s'),('other','l');
        INSERT INTO clinical_revisions(id,revision,kind,occurred_on,note,external) VALUES
          ('law',1,'contraindication','2025-03-01','Lekarz stwierdził niewydolność serca',0),
          ('other',1,'sterilization','2025-03-01','PRYWATNE-INNY-ZABIEG',0);
    ").unwrap();
    let doc = contents(c, "s");
    let printed = serde_json::to_string(&doc.sections).unwrap();
    assert!(printed.contains("Lekarz stwierdził niewydolność serca"));
    assert!(!printed.contains("PRYWATNE"), "{printed}");
    assert_eq!(value(&doc, "Planowany termin oznakowania"), "10.03.2025");
    for label in [
        "Imię",
        "Data wykonania oznakowania",
        "Numer wszczepionego transpondera",
        "Zakończenie kwarantanny",
        "Wykonane szczepienia",
        "Ostatnia masa ciała i data ważenia",
    ] {
        assert!(doc.missing.iter().any(|m| m == label), "Brak pola {label}");
        assert_eq!(value(&doc, label), "Brak danych w ewidencji");
    }
    assert!(!doc.missing.iter().any(|m| m.contains("przeciwwskazania")));
    c.batch_execute("UPDATE stay_care SET booked_on=NULL,vet_note='Ponowne ustalenie terminu' WHERE stay_id='s';").unwrap();
    let no_plan = contents(c, "s");
    assert_eq!(
        value(&no_plan, "Planowany termin oznakowania"),
        "Brak danych w ewidencji"
    );
    assert!(no_plan
        .missing
        .iter()
        .any(|label| label == "Planowany termin oznakowania"));
    c.batch_execute("UPDATE stay_care SET chip_status='compliant',admission_chip='123456789',booked_on=NULL WHERE stay_id='s';
        INSERT INTO animal_descriptions(animal_id,revision,born_on,marks) VALUES('a',2,'2024-09-11','Brak znaków szczególnych');").unwrap();
    let complete = contents(c, "s");
    assert_eq!(value(&complete, "Data urodzenia"), "11.09.2024");
    assert_eq!(
        value(&complete, "Numer zgodnego transpondera przy przyjęciu"),
        "123456789"
    );
    assert_eq!(
        value(&complete, "Znaki szczególne"),
        "Brak znaków szczególnych"
    );
    assert!(!complete.missing.iter().any(|m| m.contains("oznakowania")
        || m.contains("transpondera")
        || m == "Znaki szczególne"));
}

#[test]
fn historical_release_uses_the_estimate_applicable_then_including_backfilled_corrections() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    c.batch_execute("
        INSERT INTO animals(id,species) VALUES('a','cat');
        INSERT INTO stays(id,animal_id,admitted_on,ended_on,request_id)
          VALUES('first','a','2025-01-01','2025-02-01','r1'),('second','a','2025-03-01',NULL,'r2');
        INSERT INTO animal_descriptions(animal_id, revision,estimated_age,estimated_on)
          VALUES('a',1,'6 miesięcy','2025-01-01'),('a',2,'7 miesięcy','2025-01-01'),('a',3,'9 miesięcy','2025-03-01');
    ").unwrap();
    let label = "Wiek oszacowany przez lekarza lub technika weterynarii";
    assert_eq!(
        value(&contents(c, "first"), label),
        "7 miesięcy (oszacowano 01.01.2025)"
    );
    assert_eq!(
        value(&contents(c, "second"), label),
        "9 miesięcy (oszacowano 01.03.2025)"
    );
    c.batch_execute(
        "INSERT INTO animal_descriptions(animal_id,revision,born_on) VALUES('a',4,'2024-06-10');",
    )
    .unwrap();
    assert_eq!(value(&contents(c, "first"), "Data urodzenia"), "10.06.2024");
}

#[test]
fn latest_same_day_measurement_uses_order_of_recording_and_preserves_it_after_a_correction() {
    let dir = tempfile::tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    c.batch_execute("
        INSERT INTO animals(id,species) VALUES('a','dog');
        INSERT INTO stays(id,animal_id,admitted_on,ended_on,request_id) VALUES('s','a','2025-01-01','2025-02-01','s');
        INSERT INTO health_entries(id,revision,stay_id,kind,observed_on,grams,note) VALUES
          ('zz',1,'s','weight','2025-02-01',3900,NULL),
          ('aa',1,'s','weight','2025-02-01',4100,NULL),
          ('zz',2,'s','weight','2025-02-01',3990,NULL),
          ('z',1,'s','assessment','2025-02-01',NULL,'Rano'),
          ('a',1,'s','assessment','2025-02-01',NULL,'Po południu'),
          ('z',2,'s','assessment','2025-02-01',NULL,'Rano po korekcie');
    ").unwrap();
    let doc = contents(c, "s");
    assert_eq!(
        value(&doc, "Ostatnia masa ciała i data ważenia"),
        "01.02.2025 · 4,1 kg"
    );
    assert_eq!(
        value(&doc, "Ostatnia ocena kondycji i stanu zdrowia"),
        "01.02.2025 · Po południu"
    );
}
