use crate::db::Result;
use chrono::{Local, Months, NaiveDate};
use diesel::{
    connection::{DefaultLoadingMode, SimpleConnection},
    dsl::sql,
    expression::SqlLiteral,
    prelude::*,
    sql_types::{Binary, Bool, Integer, Nullable, Text},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Copy, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    Sender,
    Recipient,
    Foster,
    Documents,
}

impl Category {
    fn code(self) -> &'static str {
        match self {
            Self::Sender => "sender",
            Self::Recipient => "recipient",
            Self::Foster => "foster",
            Self::Documents => "documents",
        }
    }
}

pub(crate) fn sender_retired() -> SqlLiteral<Bool> {
    sql("EXISTS (SELECT 1 FROM retention_decisions WHERE stay_id=stays.id AND category='sender')")
}
pub(crate) fn recipient_retired() -> SqlLiteral<Bool> {
    sql("EXISTS (SELECT 1 FROM retention_decisions WHERE stay_id=stays.id AND category='recipient')")
}
fn documents_retired() -> SqlLiteral<Bool> {
    sql("EXISTS (SELECT 1 FROM retention_decisions WHERE stay_id=stays.id AND category='documents')")
}
fn foster_retired() -> SqlLiteral<Bool> {
    sql("EXISTS (SELECT 1 FROM retention_decisions WHERE stay_id=stays.id AND category='foster')")
}

#[derive(Debug, Serialize, Queryable, Selectable)]
#[diesel(table_name=crate::schema::stays)]
pub struct Status {
    #[diesel(select_expression=sender_retired(), select_expression_type=SqlLiteral<Bool>)]
    pub sender: bool,
    #[diesel(select_expression=recipient_retired(), select_expression_type=SqlLiteral<Bool>)]
    pub recipient: bool,
    #[diesel(select_expression=foster_retired(), select_expression_type=SqlLiteral<Bool>)]
    pub foster: bool,
    #[diesel(select_expression=documents_retired(), select_expression_type=SqlLiteral<Bool>)]
    pub documents: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub stay_id: String,
    pub category: Category,
    pub ended_on: String,
    pub earliest_on: Option<String>,
    pub blocked_reason: Option<String>,
    pub decided_on: Option<String>,
    pub affected_rows: usize,
    pub sender_revisions: usize,
    pub exit_revisions: usize,
    pub digital_copies: usize,
    pub paper_copies: usize,
    pub scans: usize,
    pub token: String,
}

struct RetentionError(String);
impl From<diesel::result::Error> for RetentionError {
    fn from(_: diesel::result::Error) -> Self {
        Self("Nie udało się wykonać operacji retencji w bazie danych.".into())
    }
}
impl From<String> for RetentionError {
    fn from(message: String) -> Self {
        Self(message)
    }
}

#[derive(QueryableByName)]
struct Context {
    #[diesel(sql_type=Text)]
    species: String,
    #[diesel(sql_type=Nullable<Text>)]
    ended_on: Option<String>,
    #[diesel(sql_type=Nullable<Text>)]
    reason: Option<String>,
    #[diesel(sql_type=Integer)]
    revision: i32,
    #[diesel(sql_type=Nullable<Text>)]
    decided_on: Option<String>,
}

fn earliest_date(
    species: &str,
    reason: Option<&str>,
    ended_on: &str,
    category: Category,
) -> Result<Option<NaiveDate>> {
    // The release-based term applies to its specified categories. The administrator
    // assesses all purposes and retention periods for foster caregivers separately.
    if category == Category::Foster {
        return Ok(None);
    }
    let dog_or_cat = matches!(species, "dog" | "cat");
    // The 2022 rules also set a three-year term for recipients and discharge copies.
    let protected = if ended_on >= "2026-03-18" {
        dog_or_cat
    } else {
        ended_on >= "2023-01-27" && category != Category::Sender
    };
    // Older schemas could close a stay without recording its outcome. Until that is
    // clarified, a possible release still matters during the category's applicable term.
    if !matches!(reason, None | Some("release")) || !protected {
        return Ok(None);
    }
    let earliest = ended_on
        .parse::<NaiveDate>()
        .ok()
        .and_then(|d| d.checked_add_months(Months::new(36)))
        .and_then(|d| d.succ_opt())
        .ok_or("Sprawdź poprawność daty wydania przed podjęciem decyzji.")?;
    Ok(Some(earliest))
}

// Length prefixes distinguish adjacent variable-length fields. The digest stays in the
// preview and is never persisted as a fingerprint of a person's data.
fn digest_field(digest: &mut Sha256, bytes: &[u8]) {
    digest.update((bytes.len() as u64).to_le_bytes());
    digest.update(bytes);
}

#[derive(QueryableByName)]
struct SnapshotRow {
    #[diesel(sql_type=Text)]
    metadata: String,
    #[diesel(sql_type=Binary)]
    bytes: Vec<u8>,
}

fn digest_rows(
    c: &mut SqliteConnection,
    stay: &str,
    query: &str,
    digest: &mut Sha256,
) -> QueryResult<usize> {
    let mut count = 0;
    for row in diesel::sql_query(query)
        .bind::<Text, _>(stay)
        .load_iter::<SnapshotRow, DefaultLoadingMode>(c)?
    {
        let row = row?;
        digest_field(digest, row.metadata.as_bytes());
        digest_field(digest, &row.bytes);
        count += 1;
    }
    digest_field(digest, &(count as u64).to_le_bytes());
    Ok(count)
}

const SENDER_CONTENT: &str = "sender_name IS NOT NULL OR sender_location IS NOT NULL OR sender_address IS NOT NULL OR arrival_note IS NOT NULL";
const RECIPIENT_CONTENT: &str = "reason='release' AND (name IS NOT NULL OR surname IS NOT NULL OR location IS NOT NULL OR address IS NOT NULL)";
const FOSTER_CONTENT: &str =
    "caregiver_name IS NOT NULL OR caregiver_surname IS NOT NULL OR caregiver_address IS NOT NULL";

fn snapshot(
    c: &mut SqliteConnection,
    stay: &str,
    category: Category,
) -> std::result::Result<Preview, RetentionError> {
    let context = diesel::sql_query(
        "SELECT a.species,s.ended_on,e.reason,coalesce(e.revision,0) AS revision,r.decided_on
         FROM stays s JOIN animals a ON a.id=s.animal_id
         LEFT JOIN stay_exits e ON e.stay_id=s.id AND e.revision=(
             SELECT max(revision) FROM stay_exits WHERE stay_id=s.id)
         LEFT JOIN retention_decisions r ON r.stay_id=s.id AND r.category=?2 WHERE s.id=?1",
    )
    .bind::<Text, _>(stay)
    .bind::<Text, _>(category.code())
    .get_result::<Context>(c)
    .optional()?
    .ok_or_else(|| RetentionError("Nie znaleziono pobytu.".into()))?;
    let ended_on = context.ended_on.ok_or_else(|| {
        RetentionError("Decyzję o retencji można podjąć po zakończeniu pobytu.".into())
    })?;
    let earliest = earliest_date(
        &context.species,
        context.reason.as_deref(),
        &ended_on,
        category,
    )?;
    let blocked_reason = earliest
        .filter(|day| *day > Local::now().date_naive())
        .map(|day| {
            if context.reason.is_none() {
                "Najpierw uzupełnij sposób zakończenia pobytu. Jeśli zwierzę wydano, nadal trwa okres przechowywania tej kategorii danych.".into()
            } else {
                format!("Trwa trzyletni okres przechowywania od wydania zwierzęcia. Najwcześniejszy dzień decyzji to {day}.")
            }
        });
    let mut digest = Sha256::new();
    for field in [
        stay,
        category.code(),
        &ended_on,
        &context.species,
        context.reason.as_deref().unwrap_or(""),
        &context.revision.to_string(),
    ] {
        digest_field(&mut digest, field.as_bytes());
    }
    let mut view = Preview {
        stay_id: stay.into(),
        category,
        ended_on,
        earliest_on: earliest
            .filter(|_| context.reason.is_some())
            .map(|d| d.to_string()),
        blocked_reason,
        decided_on: context.decided_on,
        affected_rows: 0,
        sender_revisions: 0,
        exit_revisions: 0,
        digital_copies: 0,
        paper_copies: 0,
        scans: 0,
        token: String::new(),
    };
    match category {
        Category::Sender => {
            let fields = "sender_kind,sender_name,sender_location,sender_address,arrival_note";
            let current = digest_rows(
                c,
                stay,
                &format!(
                    "SELECT json_array({fields}) AS metadata,X'' AS bytes
                    FROM stays WHERE id=? AND ({SENDER_CONTENT})"
                ),
                &mut digest,
            )?;
            view.sender_revisions = digest_rows(
                c,
                stay,
                &format!(
                    "SELECT json_array(id,{fields}) AS metadata,X'' AS bytes
                    FROM stay_sender_history WHERE stay_id=? AND ({SENDER_CONTENT}) ORDER BY id"
                ),
                &mut digest,
            )?;
            view.affected_rows = current + view.sender_revisions;
        }
        Category::Recipient => {
            view.exit_revisions = digest_rows(
                c, stay, &format!("SELECT json_array(revision,ended_on,party,name,surname,location,address,destination_number) AS metadata,X'' AS bytes
                    FROM stay_exits WHERE stay_id=? AND {RECIPIENT_CONTENT} ORDER BY revision"), &mut digest,
            )?;
            view.affected_rows = view.exit_revisions;
        }
        Category::Foster => {
            view.affected_rows = digest_rows(
                c, stay, &format!("SELECT json_array(id,revision,started_on,returned_on,caregiver_name,caregiver_surname,caregiver_address) AS metadata,X'' AS bytes
                    FROM foster_placements WHERE stay_id=? AND ({FOSTER_CONTENT}) ORDER BY id,revision"), &mut digest,
            )?;
        }
        Category::Documents => {
            view.digital_copies = digest_rows(
                c,
                stay,
                "SELECT json_array(version,created_on,handed_on,document) AS metadata,pdf AS bytes
                    FROM discharge_versions WHERE stay_id=? ORDER BY version",
                &mut digest,
            )?;
            view.paper_copies = digest_rows(
                c,
                stay,
                "SELECT json_array(id,recorded_on,handed_on,note) AS metadata,X'' AS bytes
                    FROM paper_discharges WHERE stay_id=? ORDER BY id",
                &mut digest,
            )?;
            view.scans = digest_rows(
                c,
                stay,
                "SELECT json_array(s.id,s.paper_id,s.name,s.format) AS metadata,s.bytes
                    FROM paper_discharge_scans s JOIN paper_discharges p ON p.id=s.paper_id
                    WHERE p.stay_id=? ORDER BY s.id",
                &mut digest,
            )?;
            view.affected_rows = view.digital_copies + view.paper_copies + view.scans;
        }
    }
    view.token = hex::encode(digest.finalize());
    Ok(view)
}

pub fn preview(c: &mut SqliteConnection, stay: &str, category: Category) -> Result<Preview> {
    c.transaction(|c| snapshot(c, stay, category))
        .map_err(|e| e.0)
}

pub fn apply(
    c: &mut SqliteConnection,
    stay: &str,
    category: Category,
    token: &str,
    confirmed: bool,
) -> Result<()> {
    if !confirmed {
        return Err("Potwierdź decyzję administratora po sprawdzeniu wszystkich podstaw i okresów przechowywania.".into());
    }
    c.immediate_transaction::<_, RetentionError, _>(|c| {
        let view = snapshot(c, stay, category)?;
        if let Some(message) = view.blocked_reason {
            return Err(RetentionError(message));
        }
        if view.decided_on.is_some() {
            return Err(RetentionError("Decyzję dla tej kategorii już wykonano.".into()));
        }
        if view.token != token {
            return Err(RetentionError("Dane zmieniły się od otwarcia podglądu. Sprawdź ponownie zakres decyzji.".into()));
        }
        if view.affected_rows == 0 {
            return Err(RetentionError("Brak danych do usunięcia w tej kategorii.".into()));
        }
        c.batch_execute("PRAGMA secure_delete=ON")?;
        match category {
            Category::Sender => {
                // A normal handover update snapshots the outgoing values. Clear history afterwards
                // to retain its dates, classifications and establishment origin without the sender details.
                for (table, key) in [("stays", "id"), ("stay_sender_history", "stay_id")] {
                    diesel::sql_query(format!(
                        "UPDATE {table} SET sender_name=NULL,sender_location=NULL,sender_address=NULL,arrival_note=NULL
                         WHERE {key}=? AND ({SENDER_CONTENT})"
                    ))
                    .bind::<Text, _>(stay)
                    .execute(c)?;
                }
            }
            Category::Recipient => {
                diesel::sql_query(format!("UPDATE stay_exits SET name=NULL,surname=NULL,location=NULL,address=NULL
                    WHERE stay_id=? AND {RECIPIENT_CONTENT}"))
                    .bind::<Text, _>(stay)
                    .execute(c)?;
            }
            // These categories are cleared by triggers upon insertion of the decision.
            Category::Documents | Category::Foster => {}
        }
        diesel::sql_query("INSERT INTO retention_decisions(stay_id,category,decided_on)
                           VALUES(?,?,date('now','localtime'))")
            .bind::<Text, _>(stay)
            .bind::<Text, _>(category.code())
            .execute(c)?;
        Ok(())
    }).map_err(|e| e.0)
}

#[derive(QueryableByName)]
struct Flag {
    #[diesel(sql_type=Bool)]
    value: bool,
}
pub(crate) fn ensure_active(
    c: &mut SqliteConnection,
    stay: &str,
    category: Category,
) -> Result<()> {
    let retired = diesel::sql_query(
        "SELECT EXISTS(SELECT 1 FROM retention_decisions WHERE stay_id=? AND category=?) AS value",
    )
    .bind::<Text, _>(stay)
    .bind::<Text, _>(category.code())
    .get_result::<Flag>(c)
    .map_err(|_| "Nie udało się sprawdzić decyzji o retencji.")?
    .value;
    if retired {
        return Err(
            "Administrator zakończył przechowywanie tej kategorii danych dla tego pobytu.".into(),
        );
    }
    Ok(())
}

#[derive(QueryableByName)]
struct Day {
    #[diesel(sql_type=Nullable<Text>)]
    day: Option<String>,
}
pub(crate) fn earliest_handoff(
    c: &mut SqliteConnection,
    stay: &str,
) -> QueryResult<Option<String>> {
    diesel::sql_query(
        "SELECT min(CASE WHEN kind='paper' THEN coalesce(handed_on,created_on) ELSE handed_on END) AS day
         FROM retention_document_metadata WHERE stay_id=?",
    )
    .bind::<Text, _>(stay)
    .get_result::<Day>(c)
    .map(|row| row.day)
}

#[derive(QueryableByName)]
struct Decision {
    #[diesel(sql_type=Text)]
    category: String,
    #[diesel(sql_type=Text)]
    decided_on: String,
    #[diesel(sql_type=Text)]
    species: String,
}
fn check_release_day(decision: &Decision, reason: Option<&str>, ended_on: &str) -> Result<()> {
    let category = match decision.category.as_str() {
        "sender" => Category::Sender,
        "documents" => Category::Documents,
        "recipient" => Category::Recipient,
        "foster" => Category::Foster,
        _ => return Err("Nierozpoznana kategoria decyzji o retencji.".into()),
    };
    if ended_on > decision.decided_on.as_str()
        || earliest_date(&decision.species, reason, ended_on, category)?
            .is_some_and(|earliest| earliest.to_string() > decision.decided_on)
    {
        return Err(
            "Data lub rodzaj zakończenia pobytu są sprzeczne z odnotowaną decyzją o retencji."
                .into(),
        );
    }
    Ok(())
}

pub(crate) fn check_exit(
    c: &mut SqliteConnection,
    stay: &str,
    input: &crate::stay_exit::ExitInput,
) -> Result<()> {
    let decisions = diesel::sql_query(
        "SELECT r.category,r.decided_on,a.species FROM retention_decisions r
        JOIN stays s ON s.id=r.stay_id JOIN animals a ON a.id=s.animal_id WHERE r.stay_id=?",
    )
    .bind::<Text, _>(stay)
    .load::<Decision>(c)
    .map_err(|_| "Nie udało się sprawdzić decyzji o retencji.")?;
    for decision in decisions {
        check_release_day(&decision, Some(&input.reason), &input.ended_on)?;
        if decision.category == "recipient"
            && input.reason == "release"
            && [&input.name, &input.surname, &input.location, &input.address]
                .iter()
                .any(|field| field.is_some())
        {
            return Err(
                "Administrator zakończył przechowywanie danych odbiorcy tego zwierzęcia.".into(),
            );
        }
    }
    Ok(())
}

pub(crate) fn validate_import(c: &mut SqliteConnection) -> Result<()> {
    let inconsistent = "Pakiet zawiera dane sprzeczne z zapisaną decyzją o retencji.";
    // Import reconstructs all rows with triggers suspended. Check the same scope before activation.
    for predicate in [
        format!("SELECT 1 FROM stays WHERE id IN (SELECT stay_id FROM retention_decisions WHERE category='sender') AND ({SENDER_CONTENT})"),
        format!("SELECT 1 FROM stay_sender_history WHERE stay_id IN (SELECT stay_id FROM retention_decisions WHERE category='sender') AND ({SENDER_CONTENT})"),
        format!("SELECT 1 FROM stay_exits WHERE stay_id IN (SELECT stay_id FROM retention_decisions WHERE category='recipient') AND {RECIPIENT_CONTENT}"),
        format!("SELECT 1 FROM foster_placements WHERE stay_id IN (SELECT stay_id FROM retention_decisions WHERE category='foster') AND ({FOSTER_CONTENT})"),
        "SELECT 1 FROM retention_decisions r WHERE category='documents' AND
         (EXISTS (SELECT 1 FROM discharge_versions WHERE stay_id=r.stay_id) OR EXISTS (SELECT 1 FROM paper_discharges WHERE stay_id=r.stay_id)
          OR NOT EXISTS (SELECT 1 FROM retention_document_metadata WHERE stay_id=r.stay_id))".into(),
        "SELECT 1 FROM retention_document_metadata m WHERE NOT EXISTS (SELECT 1 FROM retention_decisions r WHERE r.stay_id=m.stay_id AND r.category='documents' AND m.created_on<=r.decided_on AND (m.handed_on IS NULL OR m.handed_on<=r.decided_on))
         OR (m.kind='paper' AND m.handed_on>m.created_on) OR (m.kind='digital' AND (m.handed_on<m.created_on OR m.copy_key!=CAST(CAST(m.copy_key AS INTEGER) AS TEXT) OR CAST(m.copy_key AS INTEGER)<1))
         OR NOT EXISTS (SELECT 1 FROM stay_exits e WHERE e.stay_id=m.stay_id AND e.reason='release' AND e.ended_on<=coalesce(m.handed_on,m.created_on) AND e.ended_on<=m.created_on)".into(),
        "SELECT 1 FROM retention_decisions r JOIN stays s ON r.stay_id=s.id WHERE s.ended_on IS NULL OR r.decided_on>date('now','localtime')".into(),
    ] {
        let bad = diesel::sql_query(format!("SELECT EXISTS({predicate}) AS value"))
            .get_result::<Flag>(c).map_err(|_| inconsistent)?.value;
        if bad { return Err(inconsistent.into()); }
    }
    #[derive(QueryableByName)]
    struct StayDecision {
        #[diesel(embed)]
        decision: Decision,
        #[diesel(sql_type=Text)]
        ended_on: String,
        #[diesel(sql_type=Nullable<Text>)]
        reason: Option<String>,
    }
    let rows = diesel::sql_query(
        "SELECT r.category,r.decided_on,a.species,s.ended_on,e.reason FROM retention_decisions r
         JOIN stays s ON r.stay_id=s.id JOIN animals a ON a.id=s.animal_id
         LEFT JOIN stay_exits e ON e.stay_id=s.id AND e.revision=(SELECT max(revision) FROM stay_exits WHERE stay_id=s.id)"
    )
    .load_iter::<StayDecision, DefaultLoadingMode>(c)
    .map_err(|_| inconsistent)?;
    for row in rows {
        let row = row.map_err(|_| inconsistent)?;
        check_release_day(&row.decision, row.reason.as_deref(), &row.ended_on)?;
    }
    Ok(())
}
