CREATE TABLE paper_discharges (
    id TEXT NOT NULL PRIMARY KEY,
    stay_id TEXT NOT NULL REFERENCES stays(id),
    recorded_on TEXT NOT NULL DEFAULT (date('now','localtime'))
        CHECK (length(recorded_on) = 10 AND date(recorded_on, '+0 days') IS recorded_on),
    handed_on TEXT CHECK (handed_on IS NULL OR
        (length(handed_on) = 10 AND date(handed_on, '+0 days') IS handed_on)),
    note TEXT CHECK (note IS NULL OR length(trim(note)) > 0)
);

CREATE INDEX paper_discharges_by_stay ON paper_discharges(stay_id);

CREATE TRIGGER paper_discharge_insert BEFORE INSERT ON paper_discharges
WHEN EXISTS (SELECT 1 FROM paper_discharges WHERE id = NEW.id)
    OR NEW.recorded_on > date('now','localtime')
    OR NEW.handed_on > NEW.recorded_on
    OR NOT EXISTS (SELECT 1 FROM discharge_stays WHERE stay_id = NEW.stay_id
        AND released_on <= COALESCE(NEW.handed_on, NEW.recorded_on))
BEGIN
    SELECT RAISE(ABORT, 'invalid paper discharge');
END;

CREATE TRIGGER paper_discharge_immutable BEFORE UPDATE OF id, stay_id, recorded_on, note ON paper_discharges
BEGIN
    SELECT RAISE(ABORT, 'immutable paper discharge');
END;

CREATE TRIGGER paper_discharge_date_once BEFORE UPDATE OF handed_on ON paper_discharges
WHEN OLD.handed_on IS NOT NULL OR NEW.handed_on IS NULL OR NEW.handed_on > NEW.recorded_on OR NEW.handed_on > date('now','localtime')
    OR NOT EXISTS (SELECT 1 FROM discharge_stays
        WHERE stay_id = NEW.stay_id AND released_on <= NEW.handed_on)
BEGIN
    SELECT RAISE(ABORT, 'invalid paper handoff date');
END;

CREATE TRIGGER paper_discharge_retain BEFORE DELETE ON paper_discharges
BEGIN
    SELECT RAISE(ABORT, 'retained paper discharge');
END;

-- The integer key preserves the order of the selected pages, including pages appended later.
CREATE TABLE paper_discharge_scans (
    id INTEGER NOT NULL PRIMARY KEY,
    paper_id TEXT NOT NULL REFERENCES paper_discharges(id),
    name TEXT NOT NULL CHECK (length(name) > 0),
    format TEXT NOT NULL CHECK (format IN ('pdf','jpeg','png')),
    bytes BLOB NOT NULL CHECK (typeof(bytes) = 'blob' AND length(bytes) > 0)
);

CREATE INDEX paper_discharge_scans_by_paper ON paper_discharge_scans(paper_id);

CREATE TRIGGER paper_scan_insert BEFORE INSERT ON paper_discharge_scans
WHEN EXISTS (SELECT 1 FROM paper_discharge_scans WHERE id = NEW.id)
    OR NOT EXISTS (SELECT 1 FROM paper_discharges p JOIN discharge_stays s ON s.stay_id = p.stay_id
        WHERE p.id = NEW.paper_id AND s.released_on <= date('now','localtime'))
BEGIN
    SELECT RAISE(ABORT, 'invalid paper discharge scan');
END;

CREATE TRIGGER paper_scan_immutable BEFORE UPDATE ON paper_discharge_scans
BEGIN
    SELECT RAISE(ABORT, 'immutable paper discharge scan');
END;

CREATE TRIGGER paper_scan_retain BEFORE DELETE ON paper_discharge_scans
BEGIN
    SELECT RAISE(ABORT, 'retained paper discharge scan');
END;
