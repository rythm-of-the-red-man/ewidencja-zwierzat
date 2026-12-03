-- The previous CHECK constraint intentionally rejects rollback if this installation
-- knows a foster decision. Losing that marker could allow a stale ZIP to restore it.
DROP TRIGGER retired_foster_insert;
DROP TRIGGER retired_foster_update;

-- SQLite requires a table rebuild to change a CHECK constraint. Keep both sets of
-- decisions: local history can refer to stays no longer in the active registry.
CREATE TEMP TABLE saved_decisions AS SELECT stay_id,category,decided_on FROM retention_decisions;
CREATE TEMP TABLE saved_local_history AS SELECT stay_id,category FROM local_retention_history;
DROP TABLE retention_decisions;
DROP TABLE local_retention_history;

CREATE TABLE retention_decisions (
    stay_id TEXT NOT NULL REFERENCES stays(id),
    category TEXT NOT NULL CHECK (category IN ('sender','recipient','documents')),
    decided_on TEXT NOT NULL CHECK (length(decided_on)=10 AND date(decided_on,'+0 days') IS decided_on),
    PRIMARY KEY (stay_id, category)
) WITHOUT ROWID;

CREATE TABLE local_retention_history (
    stay_id TEXT NOT NULL,
    category TEXT NOT NULL CHECK (category IN ('sender','recipient','documents')),
    PRIMARY KEY (stay_id, category)
) WITHOUT ROWID;

-- Restore rows before attaching decision triggers: copying an existing decision
-- must not run document disposal a second time.
INSERT INTO retention_decisions SELECT stay_id,category,decided_on FROM saved_decisions;
INSERT INTO local_retention_history SELECT stay_id,category FROM saved_local_history;
DROP TABLE temp.saved_decisions;
DROP TABLE temp.saved_local_history;

CREATE TRIGGER retention_closed_stay BEFORE INSERT ON retention_decisions
WHEN NOT EXISTS (SELECT 1 FROM stays WHERE id=NEW.stay_id AND ended_on <= NEW.decided_on)
    OR NEW.decided_on > date('now','localtime')
BEGIN SELECT RAISE(ABORT,'invalid retention decision'); END;

CREATE TRIGGER retention_decision_immutable BEFORE UPDATE ON retention_decisions
BEGIN SELECT RAISE(ABORT,'immutable retention decision'); END;
CREATE TRIGGER retention_decision_retain BEFORE DELETE ON retention_decisions
BEGIN SELECT RAISE(ABORT,'immutable retention decision'); END;

CREATE TRIGGER retire_documents AFTER INSERT ON retention_decisions WHEN NEW.category='documents'
BEGIN
    INSERT INTO retention_document_metadata SELECT stay_id,'digital',CAST(version AS TEXT),created_on,handed_on
        FROM discharge_versions WHERE stay_id=NEW.stay_id;
    INSERT INTO retention_document_metadata SELECT stay_id,'paper',id,recorded_on,handed_on
        FROM paper_discharges WHERE stay_id=NEW.stay_id;
    DELETE FROM paper_discharge_scans WHERE paper_id IN (SELECT id FROM paper_discharges WHERE stay_id=NEW.stay_id);
    DELETE FROM paper_discharges WHERE stay_id=NEW.stay_id;
    DELETE FROM discharge_versions WHERE stay_id=NEW.stay_id;
END;

CREATE TRIGGER remember_local_retention AFTER INSERT ON retention_decisions
BEGIN
    INSERT OR IGNORE INTO local_retention_history(stay_id,category) VALUES (NEW.stay_id,NEW.category);
END;
