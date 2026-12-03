CREATE TABLE outing_records (
    id TEXT NOT NULL PRIMARY KEY,
    request_id TEXT NOT NULL,
    stay_id TEXT NOT NULL REFERENCES stays(id),
    UNIQUE (request_id, stay_id)
);
CREATE INDEX outing_records_by_stay ON outing_records(stay_id);

CREATE TABLE outing_revisions (
    id TEXT NOT NULL REFERENCES outing_records(id),
    revision INTEGER NOT NULL CHECK (revision > 0),
    day TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('walk', 'run')),
    voided BOOLEAN NOT NULL DEFAULT 0 CHECK (voided IN (0, 1)),
    recorded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    PRIMARY KEY (id, revision)
);
CREATE INDEX outing_revisions_by_day ON outing_revisions(day);

CREATE VIEW current_outings AS
    SELECT r.id, r.stay_id, v.revision, v.day, v.kind
    FROM outing_records r JOIN outing_revisions v ON r.id = v.id
    WHERE v.voided = 0 AND v.revision = (
        SELECT MAX(revision) FROM outing_revisions WHERE id = r.id
    );
