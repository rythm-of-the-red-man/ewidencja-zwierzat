CREATE TABLE outing_exceptions (
    id TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    stay_id TEXT NOT NULL REFERENCES stays(id),
    reason TEXT NOT NULL CHECK (reason IN ('fearful','aggressive','dam','puppy','vet')),
    started_on TEXT NOT NULL,
    ended_on TEXT CHECK (ended_on IS NULL OR ended_on >= started_on),
    voided BOOLEAN NOT NULL DEFAULT 0 CHECK (voided IN (0,1)),
    recorded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    PRIMARY KEY (id, revision)
);
CREATE INDEX outing_exceptions_by_stay ON outing_exceptions(stay_id,started_on);
CREATE VIEW current_outing_exceptions AS
SELECT e.* FROM outing_exceptions e
WHERE NOT e.voided AND NOT EXISTS (
    SELECT 1 FROM outing_exceptions newer WHERE newer.id=e.id AND newer.revision>e.revision
);
