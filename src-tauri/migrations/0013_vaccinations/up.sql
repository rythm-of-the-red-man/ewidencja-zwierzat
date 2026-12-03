CREATE TABLE vaccination_entries (
    id TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    animal_id TEXT NOT NULL REFERENCES animals(id),
    stay_id TEXT REFERENCES stays(id),
    kind TEXT NOT NULL CHECK (kind IN ('given', 'plan', 'first', 'unknown')),
    occurred_on TEXT NOT NULL,
    disease_codes TEXT NOT NULL CHECK (length(disease_codes) > 0),
    due_on TEXT,
    note TEXT,
    recorded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    PRIMARY KEY (id, revision),
    CHECK (kind != 'plan' OR due_on IS NOT NULL),
    CHECK (kind NOT IN ('first', 'unknown') OR (disease_codes = 'rabies' AND due_on IS NULL))
);
CREATE INDEX vaccination_entries_by_animal ON vaccination_entries(animal_id, occurred_on);
CREATE VIEW current_vaccinations AS
    SELECT id, revision, animal_id, stay_id, kind, occurred_on, disease_codes, due_on, note, e.rowid AS write_order
    FROM vaccination_entries e
    WHERE revision = (SELECT MAX(revision) FROM vaccination_entries WHERE id = e.id);
