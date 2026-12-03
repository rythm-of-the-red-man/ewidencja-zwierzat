use super::{
    database_error, invalid,
    layout::{Count, Json, Schema},
    Result,
};
use diesel::prelude::*;

fn reject_rows(c: &mut SqliteConnection, select: &str) -> Result<()> {
    let bad = diesel::sql_query(format!("SELECT EXISTS({select}) AS value"))
        .get_result::<Count>(c)
        .map_err(database_error)?;
    if bad.value != 0 {
        return Err(invalid());
    }
    Ok(())
}

pub(super) fn registry(c: &mut SqliteConnection, schema: &Schema) -> Result<()> {
    crate::retention::validate_import(c)?;
    crate::foster::validate_import(c)?;
    // All revisions are append-only and start at 1 per logical record. The
    // issuer has one mutable row and keeps only its optimistic-lock counter.
    for (table, key, revision) in [
        ("stay_exits", "stay_id", "revision"),
        ("health_entries", "id", "revision"),
        ("animal_descriptions", "animal_id", "revision"),
        ("vaccination_entries", "id", "revision"),
        ("clinical_revisions", "id", "revision"),
        ("discharge_versions", "stay_id", "version"),
        ("outing_revisions", "id", "revision"),
        ("outing_exceptions", "id", "revision"),
        ("housing_entries", "id", "revision"),
        (
            "chip_submissions",
            "stay_id,marked_on,marked_number",
            "revision",
        ),
        ("reproduction_assessments", "stay_id", "revision"),
    ] {
        reject_rows(c, &format!("SELECT 1 FROM {table} GROUP BY {key} HAVING MIN({revision})!=1 OR MAX({revision})!=count(*)"))?;
    }
    for query in [
        "SELECT 1 WHERE (SELECT count(*) FROM registry_counter)!=1 OR (SELECT count(*) FROM discharge_issuer)!=1",
        "SELECT 1 FROM stays s LEFT JOIN stay_care c ON s.id=c.stay_id WHERE c.stay_id IS NULL",
        "SELECT 1 FROM stay_exits e JOIN stays s ON s.id=e.stay_id WHERE e.revision=(SELECT max(revision) FROM stay_exits WHERE stay_id=e.stay_id) AND s.ended_on IS NOT e.ended_on",
        "SELECT 1 FROM health_entries GROUP BY id HAVING min(stay_id)!=max(stay_id) OR min(kind)!=max(kind)",
        "SELECT 1 FROM vaccination_entries GROUP BY id HAVING min(animal_id)!=max(animal_id)",
        "SELECT 1 FROM vaccination_entries v JOIN stays s ON s.id=v.stay_id WHERE s.animal_id!=v.animal_id",
        "SELECT 1 FROM clinical_records r WHERE NOT EXISTS (SELECT 1 FROM clinical_revisions v WHERE v.id=r.id)",
        "SELECT 1 FROM current_clinical_entries c LEFT JOIN current_clinical_entries p ON p.id=c.follow_up_of WHERE c.follow_up_of IS NOT NULL AND (c.kind!='checkup' OR c.external OR (NOT c.voided AND (p.voided OR p.due_on IS NULL OR c.occurred_on<p.occurred_on)))",
        "SELECT 1 FROM current_clinical_entries WHERE follow_up_of IS NOT NULL AND NOT voided GROUP BY follow_up_of HAVING count(*)>1",
        "SELECT 1 FROM outing_records r WHERE NOT EXISTS (SELECT 1 FROM outing_revisions v WHERE v.id=r.id)",
        "SELECT 1 FROM outing_exceptions GROUP BY id HAVING min(stay_id)!=max(stay_id)",
        "SELECT 1 FROM housing_entries GROUP BY id HAVING min(stay_id)!=max(stay_id) OR min(kind)!=max(kind) OR min(sequence)!=max(sequence)",
        "SELECT 1 FROM discharge_versions d WHERE NOT EXISTS (SELECT 1 FROM stay_exits e WHERE e.stay_id=d.stay_id AND e.reason='release' AND e.ended_on<=d.created_on)",
        "SELECT 1 FROM paper_discharges p WHERE p.handed_on>p.recorded_on OR NOT EXISTS (SELECT 1 FROM stay_exits e WHERE e.stay_id=p.stay_id AND e.reason='release' AND e.ended_on<=coalesce(p.handed_on,p.recorded_on))",
        "SELECT 1 FROM reproduction_assessments a JOIN stays assessed ON assessed.id=a.stay_id WHERE a.reviewed_contraindication IS NOT NULL AND NOT EXISTS (
            SELECT 1 FROM clinical_revisions v JOIN clinical_records r ON r.id=v.id
            JOIN stays animal_visit ON animal_visit.id=r.stay_id WHERE animal_visit.animal_id=assessed.animal_id
            AND a.reviewed_contraindication=(v.id || '/' || v.revision) AND v.kind='contraindication' AND v.occurred_on<=a.assessed_on)",
        "SELECT 1 FROM current_housing_entries h JOIN stays s ON h.stay_id=s.id JOIN animals a ON a.id=s.animal_id
            WHERE h.day<s.admitted_on OR h.day>s.ended_on OR h.end>s.ended_on OR (h.kind='exception' AND a.species NOT IN ('dog','cat'))",
        "SELECT 1 FROM current_outings o JOIN stays s ON o.stay_id=s.id JOIN animals a ON a.id=s.animal_id
            WHERE o.day<s.admitted_on OR o.day>s.ended_on OR a.species!='dog'",
        "SELECT 1 FROM current_outing_exceptions o JOIN stays s ON o.stay_id=s.id JOIN animals a ON a.id=s.animal_id
            WHERE o.started_on<s.admitted_on OR o.started_on>s.ended_on OR a.species!='dog'",
        "SELECT 1 FROM reproduction_assessments r JOIN stays s ON r.stay_id=s.id JOIN animals a ON a.id=s.animal_id
            WHERE r.revision=(SELECT max(revision) FROM reproduction_assessments WHERE stay_id=r.stay_id)
            AND (r.assessed_on<s.admitted_on OR r.assessed_on>s.ended_on OR a.species NOT IN ('dog','cat'))",
        "SELECT 1 FROM care_history WHERE NOT json_valid(previous_data)",
    ] { reject_rows(c, query)?; }
    for table in &schema.tables {
        let dates = table
            .names()
            .into_iter()
            .filter(|n| n.ends_with("_on") || matches!(*n, "day" | "end" | "approved_until"))
            .map(|n| {
                format!("({n} IS NOT NULL AND (length({n})!=10 OR date({n},'+0 days') IS NOT {n}))")
            })
            .collect::<Vec<_>>();
        if !dates.is_empty() {
            reject_rows(
                c,
                &format!("SELECT 1 FROM {} WHERE {}", table.name, dates.join(" OR ")),
            )?;
        }
    }
    let documents = diesel::sql_query("SELECT document AS value FROM discharge_versions")
        .load_iter::<Json, diesel::connection::DefaultLoadingMode>(c)
        .map_err(database_error)?;
    for document in documents {
        let d: crate::discharge_content::Document =
            serde_json::from_str(&document.map_err(database_error)?.value)
                .map_err(|_| invalid())?;
        if d.format_version != 1 {
            return Err("Nieobsługiwana wersja treści wypisu w pakiecie.".into());
        }
    }
    Ok(())
}
