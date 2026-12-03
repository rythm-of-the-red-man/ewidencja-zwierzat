CREATE TABLE retention_decisions (
    stay_id TEXT NOT NULL REFERENCES stays(id),
    category TEXT NOT NULL CHECK (category IN ('sender','recipient','documents')),
    decided_on TEXT NOT NULL CHECK (length(decided_on)=10 AND date(decided_on,'+0 days') IS decided_on),
    PRIMARY KEY (stay_id, category)
) WITHOUT ROWID;

CREATE TABLE retention_document_metadata (
    stay_id TEXT NOT NULL REFERENCES stays(id),
    kind TEXT NOT NULL CHECK (kind IN ('digital','paper')),
    copy_key TEXT NOT NULL CHECK (length(copy_key)>0),
    created_on TEXT NOT NULL CHECK (length(created_on)=10 AND date(created_on,'+0 days') IS created_on),
    handed_on TEXT CHECK (handed_on IS NULL OR (length(handed_on)=10 AND date(handed_on,'+0 days') IS handed_on)),
    PRIMARY KEY (stay_id,kind,copy_key)
) WITHOUT ROWID;

CREATE TRIGGER retention_closed_stay BEFORE INSERT ON retention_decisions
WHEN NOT EXISTS (SELECT 1 FROM stays WHERE id=NEW.stay_id AND ended_on <= NEW.decided_on)
    OR NEW.decided_on > date('now','localtime')
BEGIN SELECT RAISE(ABORT,'invalid retention decision'); END;

CREATE TRIGGER retention_decision_immutable BEFORE UPDATE ON retention_decisions
BEGIN SELECT RAISE(ABORT,'immutable retention decision'); END;
CREATE TRIGGER retention_decision_retain BEFORE DELETE ON retention_decisions
BEGIN SELECT RAISE(ABORT,'immutable retention decision'); END;

-- An issued document remains immutable. Only a decision for this stay can remove the whole copy.
DROP TRIGGER discharge_version_retain;
DROP TRIGGER paper_discharge_retain;
DROP TRIGGER paper_scan_retain;

CREATE TRIGGER discharge_version_retain BEFORE DELETE ON discharge_versions
WHEN NOT EXISTS (SELECT 1 FROM retention_decisions WHERE stay_id=OLD.stay_id AND category='documents')
BEGIN SELECT RAISE(ABORT,'retained discharge version'); END;
CREATE TRIGGER paper_discharge_retain BEFORE DELETE ON paper_discharges
WHEN NOT EXISTS (SELECT 1 FROM retention_decisions WHERE stay_id=OLD.stay_id AND category='documents')
BEGIN SELECT RAISE(ABORT,'retained paper discharge'); END;
CREATE TRIGGER paper_scan_retain BEFORE DELETE ON paper_discharge_scans
WHEN NOT EXISTS (SELECT 1 FROM paper_discharges p JOIN retention_decisions r ON r.stay_id=p.stay_id
                 WHERE p.id=OLD.paper_id AND r.category='documents')
BEGIN SELECT RAISE(ABORT,'retained paper discharge scan'); END;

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

CREATE TRIGGER retired_digital_insert BEFORE INSERT ON discharge_versions
WHEN EXISTS (SELECT 1 FROM retention_decisions WHERE stay_id=NEW.stay_id AND category='documents')
BEGIN SELECT RAISE(ABORT,'retired documents'); END;
CREATE TRIGGER retired_paper_insert BEFORE INSERT ON paper_discharges
WHEN EXISTS (SELECT 1 FROM retention_decisions WHERE stay_id=NEW.stay_id AND category='documents')
BEGIN SELECT RAISE(ABORT,'retired documents'); END;

CREATE TRIGGER retired_sender_update BEFORE UPDATE OF sender_name,sender_location,sender_address,arrival_note ON stays
WHEN (NEW.sender_name IS NOT NULL OR NEW.sender_location IS NOT NULL OR NEW.sender_address IS NOT NULL OR NEW.arrival_note IS NOT NULL)
    AND EXISTS (SELECT 1 FROM retention_decisions WHERE stay_id=NEW.id AND category='sender')
BEGIN SELECT RAISE(ABORT,'retired sender'); END;

CREATE TRIGGER retired_recipient_insert BEFORE INSERT ON stay_exits
WHEN NEW.reason='release' AND (NEW.name IS NOT NULL OR NEW.surname IS NOT NULL OR NEW.location IS NOT NULL OR NEW.address IS NOT NULL)
    AND EXISTS (SELECT 1 FROM retention_decisions WHERE stay_id=NEW.stay_id AND category='recipient')
BEGIN SELECT RAISE(ABORT,'retired recipient'); END;
