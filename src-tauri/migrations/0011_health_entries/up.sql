CREATE TABLE health_entries (
    id TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    stay_id TEXT NOT NULL REFERENCES stays(id),
    kind TEXT NOT NULL CHECK (kind IN ('weight','assessment')),
    observed_on TEXT NOT NULL,
    grams INTEGER,
    note TEXT,
    recorded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    PRIMARY KEY (id, revision),
    CHECK ((kind = 'weight' AND grams IS NOT NULL AND grams > 0 AND note IS NULL)
        OR (kind = 'assessment' AND grams IS NULL AND note IS NOT NULL AND length(trim(note)) > 0))
);
CREATE INDEX health_entries_by_stay ON health_entries(stay_id, observed_on);
CREATE VIEW current_health_entries AS
    SELECT id, revision, stay_id, kind, observed_on, grams, note
    FROM health_entries e
    WHERE revision = (SELECT MAX(revision) FROM health_entries WHERE id = e.id);
