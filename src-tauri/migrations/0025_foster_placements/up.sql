CREATE TABLE foster_placements (
    id TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    stay_id TEXT NOT NULL REFERENCES stays(id),
    started_on TEXT NOT NULL,
    returned_on TEXT CHECK (returned_on IS NULL OR returned_on >= started_on),
    caregiver_name TEXT,
    caregiver_surname TEXT,
    caregiver_address TEXT,
    voided BOOLEAN NOT NULL DEFAULT 0 CHECK (voided IN (0,1)),
    recorded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    PRIMARY KEY (id, revision),
    CHECK ((caregiver_name IS NULL AND caregiver_surname IS NULL AND caregiver_address IS NULL)
        OR (caregiver_name IS NOT NULL AND length(trim(caregiver_name)) > 0
        AND caregiver_surname IS NOT NULL AND length(trim(caregiver_surname)) > 0
        AND caregiver_address IS NOT NULL AND length(trim(caregiver_address)) > 0))
);
CREATE INDEX foster_placements_by_stay ON foster_placements(stay_id, started_on);
CREATE VIEW current_foster_placements AS
SELECT p.* FROM foster_placements p WHERE NOT p.voided AND NOT EXISTS (
    SELECT 1 FROM foster_placements newer WHERE newer.id=p.id AND newer.revision>p.revision
);
