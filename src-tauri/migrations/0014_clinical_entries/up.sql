-- An identity stays with one visit. A checkup can fulfill exactly one recommendation.
CREATE TABLE clinical_records (
    id TEXT NOT NULL PRIMARY KEY,
    stay_id TEXT NOT NULL REFERENCES stays(id),
    follow_up_of TEXT,
    UNIQUE (id, stay_id),
    CHECK (id != follow_up_of),
    FOREIGN KEY (follow_up_of, stay_id) REFERENCES clinical_records(id, stay_id)
);
CREATE INDEX clinical_records_by_stay ON clinical_records(stay_id);
CREATE INDEX clinical_records_by_parent ON clinical_records(follow_up_of);

CREATE TABLE clinical_revisions (
    id TEXT NOT NULL REFERENCES clinical_records(id),
    revision INTEGER NOT NULL CHECK (revision > 0),
    kind TEXT NOT NULL CHECK (kind IN ('exam','treatment','deworming','externalParasites','prevention','sterilization','contraindication','checkup')),
    occurred_on TEXT NOT NULL,
    note TEXT NOT NULL CHECK (kind = 'sterilization' OR length(trim(note)) > 0),
    external BOOLEAN NOT NULL CHECK (external IN (0, 1)),
    due_on TEXT CHECK (due_on > occurred_on),
    voided BOOLEAN NOT NULL DEFAULT 0 CHECK (voided IN (0, 1) AND (voided = 0 OR kind = 'checkup')),
    recorded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    PRIMARY KEY (id, revision)
);

CREATE VIEW current_clinical_entries AS
    SELECT r.id, v.revision, r.stay_id, v.kind, v.occurred_on, v.note, v.external, v.due_on, r.follow_up_of, v.voided
    FROM clinical_records r JOIN clinical_revisions v ON r.id = v.id
    WHERE v.revision = (SELECT MAX(revision) FROM clinical_revisions WHERE id = r.id);
