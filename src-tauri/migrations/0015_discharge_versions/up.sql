-- An open stay can be previewed. Issuing and handing over require a recorded release.
CREATE VIEW discharge_stays AS
    SELECT s.id AS stay_id, s.animal_id, s.admitted_on, s.ended_on AS released_on
    FROM stays s
    JOIN animals a ON a.id = s.animal_id
    LEFT JOIN stay_exits e ON e.stay_id = s.id
        AND e.revision = (SELECT MAX(revision) FROM stay_exits WHERE stay_id = s.id)
    WHERE a.species IN ('dog', 'cat')
        AND ((s.ended_on IS NULL AND e.stay_id IS NULL)
            OR (e.reason = 'release' AND e.ended_on = s.ended_on));

CREATE TABLE discharge_versions (
    stay_id TEXT NOT NULL REFERENCES stays(id),
    version INTEGER NOT NULL CHECK (version > 0),
    created_on TEXT NOT NULL CHECK (length(created_on) = 10 AND date(created_on, '+0 days') IS created_on),
    document TEXT NOT NULL CHECK (json_valid(document)),
    pdf BLOB NOT NULL CHECK (typeof(pdf) = 'blob' AND length(pdf) > 0),
    handed_on TEXT CHECK (handed_on IS NULL OR
        (length(handed_on) = 10 AND date(handed_on, '+0 days') IS handed_on AND handed_on >= created_on)),
    PRIMARY KEY (stay_id, version)
) WITHOUT ROWID;

CREATE TRIGGER discharge_version_append BEFORE INSERT ON discharge_versions
WHEN NEW.version != (SELECT COALESCE(MAX(version), 0) + 1 FROM discharge_versions WHERE stay_id = NEW.stay_id)
    OR NEW.handed_on IS NOT NULL
    OR NOT EXISTS (SELECT 1 FROM discharge_stays
        WHERE stay_id = NEW.stay_id AND released_on <= NEW.created_on)
BEGIN
    SELECT RAISE(ABORT, 'invalid discharge version');
END;

CREATE TRIGGER discharge_version_immutable BEFORE UPDATE OF stay_id, version, created_on, document, pdf ON discharge_versions
BEGIN
    SELECT RAISE(ABORT, 'immutable discharge version');
END;

CREATE TRIGGER discharge_confirm_once BEFORE UPDATE OF handed_on ON discharge_versions
WHEN OLD.handed_on IS NOT NULL OR NEW.handed_on IS NULL OR NEW.handed_on > date('now', 'localtime')
    OR NOT EXISTS (SELECT 1 FROM discharge_stays
        WHERE stay_id = NEW.stay_id AND released_on <= NEW.handed_on)
BEGIN
    SELECT RAISE(ABORT, 'invalid discharge confirmation');
END;

CREATE TRIGGER discharge_version_retain BEFORE DELETE ON discharge_versions
BEGIN
    SELECT RAISE(ABORT, 'retained discharge version');
END;
