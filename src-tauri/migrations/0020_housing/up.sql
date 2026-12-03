-- Earlier versions recorded the time a value was edited, not the day of a move.
CREATE INDEX stay_detail_history_by_stay ON stay_detail_history(stay_id, id);
CREATE TABLE housing_legacy_stays (
    stay_id TEXT PRIMARY KEY NOT NULL REFERENCES stays(id),
    history_through INTEGER NOT NULL,
    imported_on TEXT NOT NULL
);
INSERT INTO housing_legacy_stays (stay_id, history_through, imported_on)
SELECT s.id, COALESCE(MAX(h.id), 0), date('now','localtime') FROM stays s
LEFT JOIN stay_detail_history h ON h.stay_id = s.id GROUP BY s.id;

CREATE TABLE housing_entries (
    id TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    stay_id TEXT NOT NULL REFERENCES stays(id),
    sequence INTEGER NOT NULL CHECK (sequence > 0),
    kind TEXT NOT NULL CHECK (kind IN ('move','exception')),
    day TEXT NOT NULL,
    end TEXT CHECK (end IS NULL OR end >= day),
    approved_until TEXT CHECK (approved_until IS NULL OR approved_until >= day),
    place TEXT CHECK (place IS NULL OR length(trim(place)) > 0),
    reason TEXT CHECK (reason IS NULL OR length(trim(reason)) > 0),
    vet_approved BOOLEAN NOT NULL CHECK (vet_approved IN (0,1)),
    voided BOOLEAN NOT NULL DEFAULT 0 CHECK (voided IN (0,1)),
    recorded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    PRIMARY KEY (id, revision),
    CHECK ((kind='move' AND place IS NOT NULL AND end IS NULL AND approved_until IS NULL AND reason IS NULL AND NOT vet_approved)
        OR (kind='exception' AND reason IS NOT NULL AND vet_approved))
);
CREATE INDEX housing_entries_by_stay ON housing_entries (stay_id, kind, day);
CREATE UNIQUE INDEX housing_move_order ON housing_entries (stay_id, sequence) WHERE revision=1;
CREATE VIEW current_housing_entries AS
SELECT e.* FROM housing_entries e
WHERE NOT e.voided AND NOT EXISTS (
    SELECT 1 FROM housing_entries newer WHERE newer.id=e.id AND newer.revision>e.revision
);
