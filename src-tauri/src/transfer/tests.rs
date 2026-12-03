use super::*;
use diesel::sql_types::{Binary, Text};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use tempfile::tempdir;
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

fn export(c: &mut SqliteConnection, path: &Path) -> Result<()> {
    super::export(c, path, None)
}

fn registry(c: &mut SqliteConnection) {
    c.batch_execute("INSERT INTO animals(id,species) VALUES('a','dog'),('b','cat');
        INSERT INTO stays(rowid,id,animal_id,request_id,admitted_on,ended_on) VALUES(82,'s','a','r1','2024-01-01','2024-01-20'),(90,'t','a','r2','2024-01-21',NULL),(128,'u','b','r3','2024-01-01',NULL);
        UPDATE stays SET sender_kind='person',sender_name='Ewa',housing='Boks 1',municipality='Łódź' WHERE id='s';
        UPDATE stays SET sender_name='Ewa K.',housing='Boks 2' WHERE id='s';
        UPDATE registry_counter SET last_value=108;
        UPDATE discharge_issuer SET name='Przykładowe schronisko',details='Łódź',revision=3;
        INSERT INTO housing_entries(id,revision,stay_id,sequence,kind,day,place,vet_approved) VALUES('move',1,'s',1,'move','2024-01-03','H-1',0),('move',2,'s',1,'move','2024-01-03','H-2',0);
        INSERT INTO chip_submissions VALUES('s','2024-01-02','000000000000001',1,0,'2024-01-03','Rejestr testowy');
        INSERT INTO reproduction_assessments(stay_id,revision,assessed_on,maturity,status) VALUES('s',1,'2024-01-03','mature','unknown');
        INSERT INTO chip_submissions VALUES('s','2024-01-02','000000000000001',2,1,'2024-01-03','Rejestr testowy');
        UPDATE stay_care SET chip_status='missing', marked_on='2024-01-02',marked_number='000000000000001' WHERE stay_id='s';
        INSERT INTO quarantine_observations(stay_id,observed_on,note) VALUES('s','2024-01-02','Obserwacja');
        INSERT INTO care_history(stay_id,previous_data) VALUES('s','{}');
        INSERT INTO animal_descriptions(animal_id,revision,sex) VALUES('a',1,'male');
        INSERT INTO stay_exits(stay_id,revision,ended_on,reason) VALUES ('s',1,'2024-01-20','release');
        INSERT INTO health_entries(id,revision,stay_id,kind,observed_on,grams) VALUES('w',1,'s','weight','2024-01-02',1000),('w',2,'s','weight','2024-01-02',1110);
        INSERT INTO vaccination_entries(rowid,id,revision,animal_id,stay_id,kind,occurred_on,disease_codes) VALUES(29,'v',1,'a','s','given','2024-01-03','rabies'),(38,'v',2,'a','s','given','2024-01-03','rabies');
        INSERT INTO clinical_records(id,stay_id) VALUES('exam','s');
        INSERT INTO clinical_revisions(id,revision,kind,occurred_on,note,external,due_on) VALUES('exam',1,'exam','2024-01-02','Opis',0,'2024-01-05');
        INSERT INTO clinical_records VALUES('check','s','exam');
        INSERT INTO clinical_revisions(id,revision,kind,occurred_on,note,external) VALUES('check',1,'checkup','2024-01-05','Kontrola',0);
        INSERT INTO clinical_records(id,stay_id) VALUES('contra','s');
        INSERT INTO clinical_revisions(id,revision,kind,occurred_on,note,external) VALUES('contra',1,'contraindication','2024-01-02','Odroczyć',0);
        INSERT INTO reproduction_assessments(stay_id,revision,assessed_on,maturity,status,reviewed_contraindication) VALUES('s',2,'2024-01-08','mature','cleared','contra/1');
        INSERT INTO outing_records VALUES('walk','group','s');
        INSERT INTO outing_revisions(id,revision,day,kind) VALUES('walk',1,'2024-01-05','walk');
        INSERT INTO outing_exceptions(id,revision,stay_id,reason,started_on) VALUES('fear',1,'s','fearful','2024-01-02');
        INSERT INTO photos VALUES('a',X'89504E47','image/png',X'FFD8FFD9');
        INSERT INTO paper_discharges(id,stay_id,recorded_on) VALUES('paper','s','2024-01-22');
        INSERT INTO paper_discharge_scans(id,paper_id,name,format,bytes) VALUES(182,'paper','żółty.png','png',X'00FF10');"
    ).unwrap();
    let pdf = include_bytes!("../../tests/fixtures/wypis-0015.pdf");
    for _ in 0..2 {
        diesel::sql_query("INSERT INTO discharge_versions(stay_id,version,created_on,document,pdf) SELECT 's',count(*)+1,'2024-01-21',?,? FROM discharge_versions")
            .bind::<Text,_>(r#"{"formatVersion":1,"sections":[],"missing":[]}"#).bind::<Binary,_>(pdf.as_slice()).execute(c).unwrap();
    }
    c.batch_execute("UPDATE discharge_versions SET handed_on='2024-01-22' WHERE version=1;
        INSERT INTO stay_exits(stay_id,revision,ended_on,reason) VALUES ('s',2,'2024-01-20','missing');").unwrap();
}
fn members(path: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut zip = ZipArchive::new(File::open(path).unwrap()).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut member = zip.by_index(i).unwrap();
            let mut bytes = Vec::new();
            member.read_to_end(&mut bytes).unwrap();
            (member.name().to_owned(), bytes)
        })
        .collect()
}
fn write_package(path: &Path, files: &BTreeMap<String, Vec<u8>>) {
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    for (name, data) in files {
        zip.start_file(
            name,
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
        )
        .unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap();
}
fn without_time(mut files: BTreeMap<String, Vec<u8>>) -> BTreeMap<String, Vec<u8>> {
    let mut manifest: Value = serde_json::from_slice(&files["manifest.json"]).unwrap();
    manifest.as_object_mut().unwrap().remove("exportedAt");
    files.insert(
        "manifest.json".into(),
        serde_json::to_vec(&manifest).unwrap(),
    );
    files
}

#[test]
fn import_preserves_local_retention_decisions_across_registry_replacement() {
    let dir = tempdir().unwrap();
    let c = &mut db::open(&dir.path().join("live")).unwrap();
    registry(c);
    c.batch_execute("UPDATE stays SET origin_establishment=1, origin_place='Zakład A', origin_number='PL-11' WHERE id='t';
        INSERT INTO stays(id,animal_id,request_id,admitted_on,ended_on,sender_kind,sender_name)
        VALUES ('archived','a','archived-request','2019-01-01','2019-01-21','person','Fikcyjny przekazujący');
        INSERT INTO stay_exits(stay_id,revision,ended_on,reason,party,name,surname)
        VALUES ('archived',1,'2019-01-21','release','person','Fikcyjna','Osoba');
        INSERT INTO paper_discharges(id,stay_id,recorded_on,handed_on,note)
        VALUES ('doc','archived','2019-01-21','2019-01-21','Prywatna uwaga');
        INSERT INTO paper_discharge_scans(paper_id,name,format,bytes) VALUES ('doc','Fikcyjna Osoba.png','png',X'010203')").unwrap();
    let old = dir.path().join("before.zip");
    export(c, &old).unwrap();
    use crate::retention::{self, Category};
    for category in [Category::Sender, Category::Recipient, Category::Documents] {
        let preview = retention::preview(c, "archived", category).unwrap();
        retention::apply(c, "archived", category, &preview.token, true).unwrap();
    }
    let current = dir.path().join("after.zip");
    export(c, &current).unwrap();
    let files = members(&current);
    assert!(!files
        .keys()
        .any(|name| name.contains("local_retention_history")));
    let empty = dir.path().join("empty.zip");
    export(&mut db::open(&dir.path().join("other")).unwrap(), &empty).unwrap();
    Candidate::preview(c, empty).unwrap().0.confirm(c).unwrap();
    assert!(matches!(Candidate::preview(c, old.clone()), Err(e) if e.contains("usunięciu")));
    Candidate::preview(c, current.clone())
        .unwrap()
        .0
        .confirm(c)
        .unwrap();
    let place = diesel::sql_query("SELECT origin_place AS value FROM stays WHERE id='t'")
        .get_result::<Json>(c)
        .unwrap();
    assert_eq!(place.value, "Zakład A");
    let copied_date = diesel::sql_query("SELECT handed_on AS value FROM retention_document_metadata WHERE stay_id='archived' AND kind='paper'").get_result::<Json>(c).unwrap();
    assert_eq!(copied_date.value, "2019-01-21");
    assert!(files
        .values()
        .all(|bytes| !String::from_utf8_lossy(bytes).contains("Prywatna uwaga")));
    let fresh = &mut db::open(&dir.path().join("fresh")).unwrap();
    Candidate::preview(fresh, current)
        .unwrap()
        .0
        .confirm(fresh)
        .unwrap();
    assert!(matches!(Candidate::preview(fresh, old), Err(e) if e.contains("usunięciu")));
}

#[test]
fn round_trip_restores_history_blobs_incomplete_cards_order_triggers_and_old_release_corrections() {
    let dir = tempdir().unwrap();
    let src = &mut db::open(&dir.path().join("source")).unwrap();
    registry(src);
    let path = dir.path().join("źródło.zip");
    export(src, &path).unwrap();
    let live = &mut db::open(&dir.path().join("target")).unwrap();
    live.batch_execute("INSERT INTO animals(id,species) VALUES('old','cat')")
        .unwrap();
    let (candidate, previous) = Candidate::preview(live, path.clone()).unwrap();
    assert_eq!(previous.animals, 1);
    assert_eq!(candidate.stage.package.animals, 2);
    assert_eq!(candidate.stage.package.stays, 3);
    assert_eq!(candidate.stage.package.shelter, "Przykładowe schronisko");
    // Saving the current registry at preview must leave its change stamp valid.
    export(live, &dir.path().join("old.zip")).unwrap();
    candidate.confirm(live).unwrap();
    let restored = dir.path().join("powrót.zip");
    export(live, &restored).unwrap();
    assert_eq!(
        without_time(members(&path)),
        without_time(members(&restored))
    );
    assert!(live
        .batch_execute("DELETE FROM discharge_versions")
        .is_err());
    live.batch_execute("INSERT INTO animals(id,species) VALUES('q','cat'); INSERT INTO stays(id,animal_id,request_id,admitted_on) VALUES('z','q','req','2024-01-01')").unwrap();
    assert!(crate::care::read(live, "z").is_ok());
}

#[test]
fn restores_older_embedded_schema_and_keeps_old_optional_fields() {
    let dir = tempdir().unwrap();
    let old = &mut temporary_db().unwrap();
    db::create_import_schema(old, "0002").unwrap();
    old.batch_execute("INSERT INTO animals(id,species,chip) VALUES('a','dog','123'); INSERT INTO stays(rowid,id,animal_id,request_id,admitted_on) VALUES(193,'s','a','r','2024-01-01'); INSERT INTO photos VALUES('a',X'00','image/png',X'FF');").unwrap();
    let path = dir.path().join("old.zip");
    export(old, &path).unwrap();
    let mut stage = stage(File::open(path).unwrap()).unwrap();
    let care = crate::care::read(&mut stage.connection, "s").unwrap();
    assert_eq!(care.input.admission_chip.as_deref(), Some("123"));
    let row = diesel::sql_query("SELECT rowid AS value FROM stays")
        .get_result::<Count>(&mut stage.connection)
        .unwrap();
    assert_eq!(row.value, 193);
}

#[test]
fn reject_tampered_archive_dangling_fk_revision_gaps_unknown_versions_and_paths() {
    let dir = tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    registry(c);
    let good = dir.path().join("good.zip");
    export(c, &good).unwrap();
    let original = members(&good);
    let bad = dir.path().join("invalid.zip");
    for case in [
        "missing",
        "wrongBytes",
        "wrongSummary",
        "newFormat",
        "newSchema",
        "moreFiles",
        "dangling",
        "gap",
        "housingDate",
        "outingDate",
        "assessmentDate",
        "columns",
        "traversal",
        "blobHash",
    ] {
        let mut files = original.clone();
        let mut manifest: Value = serde_json::from_slice(&files["manifest.json"]).unwrap();
        match case {
            "missing" => {
                files.remove("files/photos/0-original.bin");
            }
            "wrongBytes" => {
                files.get_mut("files/photos/0-original.bin").unwrap()[0] ^= 0x55;
            }
            "wrongSummary" => manifest["summary"]["animals"] = json!(7),
            "newFormat" => manifest["formatVersion"] = json!(2),
            "newSchema" => manifest["schemaVersion"] = json!("0999"),
            "moreFiles" => {
                files.insert("../escape".into(), vec![1]);
            }
            "columns" => manifest["tables"][0]["columns"][0] = json!("?); DROP TABLE stays; --"),
            _ => {
                let (table, column, new_value) = match case {
                    "dangling" => ("health_entries", "stay_id", json!("absent")),
                    "gap" => ("outing_revisions", "revision", json!(6)),
                    "housingDate" => ("housing_entries", "day", json!("2024-01-21")),
                    "outingDate" => ("outing_revisions", "day", json!("2024-01-21")),
                    "assessmentDate" => (
                        "reproduction_assessments",
                        "assessed_on",
                        json!("2024-01-21"),
                    ),
                    _ => ("photos", "original", Value::Null),
                };
                let meta = manifest["tables"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|t| t["name"] == table)
                    .unwrap();
                let index = meta["columns"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .position(|v| v == column)
                    .unwrap();
                let page = &mut meta["pages"][0];
                let key = page["path"].as_str().unwrap();
                let mut rows: Value = serde_json::from_slice(&files[key]).unwrap();
                if case == "traversal" {
                    rows[0][index]["path"] = json!("../original");
                } else if case == "blobHash" {
                    rows[0][index]["sha256"] = json!("invalid");
                } else {
                    let current_row = usize::from(matches!(case, "housingDate" | "assessmentDate"));
                    rows[current_row][index] = new_value;
                }
                let bytes = serde_json::to_vec(&rows).unwrap();
                files.insert(key.to_owned(), bytes.clone());
                page["bytes"] = json!(bytes.len());
                page["sha256"] = json!(hex::encode(Sha256::digest(&bytes)));
            }
        }
        files.insert(
            "manifest.json".into(),
            serde_json::to_vec(&manifest).unwrap(),
        );
        write_package(&bad, &files);
        assert!(
            Candidate::preview(c, bad.clone()).is_err(),
            "accepted {case}"
        );
    }
    assert_eq!(crate::admission::list(c, "").unwrap().len(), 2);
}

#[test]
fn preview_cancel_stale_writes_package_changes_and_failure_can_be_retried() {
    let temp = tempdir().unwrap();
    let c = &mut db::open(temp.path()).unwrap();
    registry(c);
    let path = temp.path().join("saved.zip");
    export(c, &path).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let prepare = |c: &mut SqliteConnection| Candidate::preview(c, path.clone()).unwrap().0;
    drop(prepare(c));
    let candidate = prepare(c);
    c.batch_execute("UPDATE animals SET name='Zmiana' WHERE id='a'")
        .unwrap();
    assert!(candidate.confirm(c).unwrap_err().contains("po podglądzie"));
    let candidate = prepare(c);
    let mut other = db::open(temp.path()).unwrap();
    other
        .batch_execute("UPDATE animals SET name='Inna' WHERE id='a'")
        .unwrap();
    assert!(candidate.confirm(c).unwrap_err().contains("po podglądzie"));
    let candidate = prepare(c);
    std::fs::write(&path, b"broken").unwrap();
    assert!(candidate.confirm(c).is_err());
    std::fs::write(&path, &bytes).unwrap();
    let candidate = prepare(c);
    assert!(candidate
        .stage
        .replace(c, candidate.expected, || Err("przerwanie".into()))
        .is_err());
    assert_eq!(
        crate::admission::card(c, "a")
            .unwrap()
            .animal
            .name
            .as_deref(),
        Some("Inna")
    );
    assert!(c.batch_execute("DELETE FROM discharge_versions").is_err());
    prepare(c).confirm(c).unwrap();
    assert_eq!(crate::admission::card(c, "a").unwrap().animal.name, None);
    // A corrupt source stops verification before atomic publication.
    c.batch_execute("UPDATE outing_revisions SET revision=7")
        .unwrap();
    assert!(export(c, &path).is_err());
    assert_eq!(std::fs::read(path).unwrap(), bytes);
}

#[test]
fn crash_during_live_replace_recovers_previous_registry_and_allows_retry() {
    const CHILD: &str = "EWIDENCJA_TEST_REPLACE_CRASH";
    if let Some(dir) = std::env::var_os(CHILD) {
        let dir = PathBuf::from(dir);
        let mut c = db::open(&dir.join("live")).unwrap();
        c.batch_execute("PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL; PRAGMA cache_size=3")
            .unwrap();
        let candidate = Candidate::preview(&mut c, dir.join("replace.zip"))
            .unwrap()
            .0;
        candidate
            .stage
            .replace(&mut c, candidate.expected, || std::process::exit(42))
            .unwrap();
        unreachable!();
    }
    let dir = tempdir().unwrap();
    let live_path = dir.path().join("live");
    {
        let c = &mut db::open(&live_path).unwrap();
        registry(c);
        c.batch_execute("UPDATE photos SET original=zeroblob(2097152)")
            .unwrap();
        let empty = &mut db::open(&dir.path().join("empty")).unwrap();
        export(empty, &dir.path().join("replace.zip")).unwrap();
    }
    let result=std::process::Command::new(std::env::current_exe().unwrap()).arg("--exact")
        .arg("transfer::tests::crash_during_live_replace_recovers_previous_registry_and_allows_retry")
        .env(CHILD,dir.path()).output().unwrap();
    assert_eq!(
        result.status.code(),
        Some(42),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        live_path
            .join(format!("{}-journal", db::FILENAME))
            .metadata()
            .unwrap()
            .len()
            > 512
    );
    let mut c = db::open(&live_path).unwrap();
    assert_eq!(crate::admission::list(&mut c, "").unwrap().len(), 2);
    assert_eq!(
        diesel::sql_query("SELECT length(original) AS value FROM photos")
            .get_result::<Count>(&mut c)
            .unwrap()
            .value,
        2_097_152
    );
    assert!(c.batch_execute("DELETE FROM discharge_versions").is_err());
    Candidate::preview(&mut c, dir.path().join("replace.zip"))
        .unwrap()
        .0
        .confirm(&mut c)
        .unwrap();
    assert!(crate::admission::list(&mut c, "").unwrap().is_empty());
}

#[test]
fn rejects_oversized_compressed_json_and_checks_page_boundaries() {
    let dir = tempdir().unwrap();
    let c = &mut db::open(dir.path()).unwrap();
    c.batch_execute("WITH RECURSIVE seq(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM seq WHERE i<260) INSERT INTO animals(rowid,id,species) SELECT i*5, 'a'||i,'cat' FROM seq").unwrap();
    let good = dir.path().join("pages.zip");
    export(c, &good).unwrap();
    let mut files = members(&good);
    assert!(files.contains_key("data/animals/2.json"));
    let bad = dir.path().join("too-large.zip");
    files.clear();
    files.insert("manifest.json".into(), vec![b' '; (16 << 20) + 1]);
    write_package(&bad, &files);
    assert!(bad.metadata().unwrap().len() < 100_000);
    assert!(stage(File::open(&bad).unwrap()).is_err());
    assert_eq!(
        diesel::sql_query("SELECT COUNT(*) AS value FROM animals")
            .get_result::<Count>(c)
            .unwrap()
            .value,
        260
    );
}

#[test]
fn export_during_preview_protects_source_aliases_and_rechecks_at_publication() {
    let temp = tempdir().unwrap();
    let dir = temp.path().join("packages");
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("źródło.zip");
    let c = &mut db::open(temp.path()).unwrap();
    registry(c);
    export(c, &path).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let backup = dir.join("copy.zip");
    let candidate = Candidate::preview(c, path.clone()).unwrap().0;
    assert!(super::export(c, &path, Some(&candidate)).is_err());
    let alias = dir.join("alias.zip");
    std::fs::hard_link(&path, &alias).unwrap();
    assert!(super::export(c, &alias, Some(&candidate)).is_err());
    #[cfg(unix)]
    {
        let link = temp.path().join("alias-folder");
        std::os::unix::fs::symlink(&dir, &link).unwrap();
        assert!(super::export(c, &link.join("źródło.zip"), Some(&candidate)).is_err());
    }
    let fresh = ExportDestination::open(&backup, Some(&candidate)).unwrap();
    std::fs::hard_link(&path, &backup).unwrap();
    assert!(fresh
        .publish(
            tempfile::NamedTempFile::new_in(&dir).unwrap(),
            Some(&candidate)
        )
        .is_err());
    assert_eq!(std::fs::read(&backup).unwrap(), bytes);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    super::export(c, &dir.join("poprzednia.zip"), Some(&candidate)).unwrap();
    candidate.confirm(c).unwrap();
}

#[test]
fn preview_hash_and_staged_data_follow_one_immutable_copy() {
    let dir = tempdir().unwrap();
    let live = &mut db::open(dir.path()).unwrap();
    registry(live);
    let path = dir.path().join("chosen.zip");
    export(live, &path).unwrap();
    let mut selected = File::open(&path).unwrap();
    let (copy, digest) = snapshot(&mut selected).unwrap();
    let valid = std::fs::read(&path).unwrap();
    assert_eq!(digest.as_slice(), Sha256::digest(&valid).as_slice());
    // Simulate another program changing the selected file after copying but
    // before SQLite starts validating it.
    std::fs::write(&path, b"replaced after selection").unwrap();
    assert_eq!(stage(copy).unwrap().package.animals, 2);
    assert_ne!(
        hash_and_copy(&mut File::open(&path).unwrap(), &mut std::io::sink()).unwrap(),
        digest
    );
}

#[test]
fn transfer_accepts_superseded_dates_and_planned_permission_after_stay() {
    let dir = tempdir().unwrap();
    let live = &mut db::open(dir.path()).unwrap();
    registry(live);
    live.batch_execute("UPDATE housing_entries SET day='2024-01-21' WHERE revision=1;
        UPDATE reproduction_assessments SET assessed_on='2024-02-01' WHERE revision=1;
        INSERT INTO housing_entries (id,revision,stay_id,sequence,kind,day,end,approved_until,reason,vet_approved) VALUES('exception',1,'s',2,'exception','2024-01-10','2024-01-15','2024-02-01','Leczenie',1);
        INSERT INTO outing_revisions(id,revision,day,kind,voided) VALUES('walk',2,'2024-01-05','walk',1);
        UPDATE outing_revisions SET day='2024-02-01' WHERE revision=1;
        ").unwrap();
    let path = dir.path().join("history.zip");
    export(live, &path).unwrap();
    Candidate::preview(live, path)
        .unwrap()
        .0
        .confirm(live)
        .unwrap();
}

#[test]
fn long_archived_document_versions_share_pages_by_byte_size() {
    let dir = tempdir().unwrap();
    let live = &mut db::open(dir.path()).unwrap();
    registry(live);
    live.batch_execute("INSERT INTO stay_exits(stay_id,revision,ended_on,reason) VALUES ('s',3,'2024-01-20','release');
        WITH RECURSIVE seq(i) AS (VALUES(3) UNION ALL SELECT i+1 FROM seq WHERE i<128)
        INSERT INTO discharge_versions(stay_id,version,created_on,document,pdf)
        SELECT 's',i,'2024-01-21',
        json_object('formatVersion',1,'missing',json('[]'),'sections',json_array(json_object('title','Opieka','rows',json_array(json_object('label','Opis','value',replace(hex(zeroblob(81920)),'0','x')))))),
        (SELECT pdf FROM discharge_versions WHERE stay_id='s' AND version=1) FROM seq").unwrap();
    let path = dir.path().join("long-versions.zip");
    export(live, &path).unwrap();
    let files = members(&path);
    let first: Value = serde_json::from_slice(&files["data/discharge_versions/0.json"]).unwrap();
    let second: Value = serde_json::from_slice(&files["data/discharge_versions/1.json"]).unwrap();
    let a = first.as_array().unwrap().len();
    assert!(a > 0 && a < 128);
    assert_eq!(a + second.as_array().unwrap().len(), 128);
    assert_eq!(stage(File::open(path).unwrap()).unwrap().package.animals, 2);
}

#[test]
fn upgrading_0024_retains_decisions_document_metadata_triggers_and_local_only_markers() {
    let c = &mut temporary_db().unwrap();
    db::create_import_schema(c, "0024").unwrap();
    registry(c);
    c.batch_execute(
        "INSERT INTO retention_decisions VALUES ('s','documents','2024-02-01');
        INSERT INTO local_retention_history VALUES ('replaced-registry-stay','sender')",
    )
    .unwrap();
    let triggers = |c: &mut SqliteConnection| {
        diesel::sql_query("SELECT sql AS value FROM sqlite_schema WHERE type='trigger'")
            .load::<Json>(c)
            .unwrap()
            .into_iter()
            .map(|row| row.value)
            .collect::<std::collections::BTreeSet<_>>()
    };
    let before = triggers(c);
    db::upgrade_import(c).unwrap();
    assert!(before.is_subset(&triggers(c)));
    let mut read = |sql| diesel::sql_query(sql).get_result::<Count>(c).unwrap().value;
    assert_eq!(read("SELECT count(*) AS value FROM local_retention_history WHERE (stay_id='replaced-registry-stay' AND category='sender') OR (stay_id='s' AND category='documents')"), 2);
    assert_eq!(read("SELECT count(*) AS value FROM retention_decisions WHERE stay_id='s' AND category='documents' AND decided_on='2024-02-01'"), 1);
    assert_eq!(
        read("SELECT count(*) AS value FROM retention_document_metadata WHERE stay_id='s'"),
        3
    );
    assert!(c.batch_execute("DELETE FROM retention_decisions").is_err());
}

#[test]
fn foster_retirement_rejects_old_zip_and_only_exports_redacted_history() {
    use crate::retention::{self, Category};
    let dir = tempdir().unwrap();
    let live = &mut db::open(&dir.path().join("live")).unwrap();
    registry(live);
    live.batch_execute("INSERT INTO foster_placements(id,revision,stay_id,started_on,returned_on,caregiver_name,caregiver_surname,caregiver_address)
        VALUES('78483ce2-a8db-41cd-a1cf-e60bc5f53071',1,'s','2024-01-03','2024-01-08','FikcyjneImie','StareNazwisko','DawnyAdres'),
              ('78483ce2-a8db-41cd-a1cf-e60bc5f53071',2,'s','2024-01-04','2024-01-08','FikcyjneImie','NoweNazwisko','NowyAdres')").unwrap();
    let stale = dir.path().join("before.zip");
    export(live, &stale).unwrap();
    let category = Category::Foster;
    let preview = retention::preview(live, "s", category).unwrap();
    retention::apply(live, "s", category, &preview.token, true).unwrap();
    let current = dir.path().join("after.zip");
    export(live, &current).unwrap();
    let files = members(&current);
    for private in [
        "FikcyjneImie",
        "StareNazwisko",
        "NoweNazwisko",
        "DawnyAdres",
        "NowyAdres",
    ] {
        assert!(files
            .values()
            .all(|bytes| !String::from_utf8_lossy(bytes).contains(private)));
    }

    // A package can retain a valid digest but hide personal data in a superseded revision.
    let mut inconsistent = files;
    let mut manifest: Value = serde_json::from_slice(&inconsistent["manifest.json"]).unwrap();
    let table = manifest["tables"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|t| t["name"] == "foster_placements")
        .unwrap();
    let original = members(&stale);
    let path = table["pages"][0]["path"].as_str().unwrap().to_string();
    let old_rows: Value = serde_json::from_slice(&original[&path]).unwrap();
    let mut rows: Value = serde_json::from_slice(&inconsistent[&path]).unwrap();
    rows[0] = old_rows[0].clone();
    let bytes = serde_json::to_vec(&rows).unwrap();
    table["pages"][0]["bytes"] = json!(bytes.len());
    table["pages"][0]["sha256"] = json!(hex::encode(Sha256::digest(&bytes)));
    inconsistent.insert(path, bytes);
    inconsistent.insert(
        "manifest.json".into(),
        serde_json::to_vec(&manifest).unwrap(),
    );
    let invalid = dir.path().join("inconsistent.zip");
    write_package(&invalid, &inconsistent);
    let fresh = &mut db::open(&dir.path().join("fresh")).unwrap();
    assert!(
        matches!(Candidate::preview(fresh, invalid), Err(e) if e.contains("decyzją o retencji"))
    );
    assert!(matches!(Candidate::preview(live, stale.clone()), Err(e) if e.contains("usunięciu")));
    Candidate::preview(fresh, current)
        .unwrap()
        .0
        .confirm(fresh)
        .unwrap();
    let rows = diesel::sql_query("SELECT count(*) AS value FROM foster_placements WHERE stay_id='s'
        AND returned_on='2024-01-08' AND caregiver_name IS NULL AND caregiver_surname IS NULL AND caregiver_address IS NULL")
        .get_result::<Count>(fresh).unwrap();
    assert_eq!(rows.value, 2);
    assert!(matches!(Candidate::preview(fresh, stale), Err(e) if e.contains("usunięciu")));
}
