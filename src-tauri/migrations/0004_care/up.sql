CREATE TABLE stay_care (
    stay_id TEXT PRIMARY KEY NOT NULL REFERENCES stays(id),
    initial_chip TEXT,
    started_on TEXT,
    ended_on TEXT CHECK (started_on IS NULL OR ended_on >= started_on),
    chip_status TEXT CHECK (chip_status IN ('compliant', 'missing', 'noncompliant')),
    admission_chip TEXT,
    vet_note TEXT,
    vet_due_on TEXT CHECK (vet_due_on IS NULL OR vet_note IS NOT NULL),
    marked_on TEXT,
    marked_number TEXT
);

CREATE TABLE quarantine_observations (
    id INTEGER PRIMARY KEY NOT NULL,
    stay_id TEXT NOT NULL REFERENCES stay_care(stay_id),
    observed_on TEXT NOT NULL,
    note TEXT NOT NULL CHECK (length(trim(note)) > 0)
);
CREATE INDEX observations_by_stay ON quarantine_observations(stay_id, observed_on, id);

CREATE TABLE care_history (
    id INTEGER PRIMARY KEY NOT NULL,
    stay_id TEXT NOT NULL REFERENCES stay_care(stay_id),
    replaced_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    previous_data TEXT NOT NULL
);

-- The legacy chip belongs to the animal. Only the latest stay gets it as a suggestion.
WITH ranked AS (
    SELECT s.id, a.chip, row_number() OVER (
        PARTITION BY s.animal_id
        ORDER BY (s.ended_on IS NULL) DESC, s.admitted_on DESC, s.recorded_at DESC, s.rowid DESC
    ) AS position FROM stays s JOIN animals a ON a.id = s.animal_id
)
INSERT INTO stay_care(stay_id, initial_chip, admission_chip)
SELECT id, CASE WHEN position = 1 THEN chip END, CASE WHEN position = 1 THEN chip END FROM ranked;

CREATE TRIGGER snapshot_chip_on_intake AFTER INSERT ON stays
BEGIN
    INSERT INTO stay_care(stay_id, initial_chip, admission_chip)
    SELECT NEW.id, chip, chip FROM animals WHERE id = NEW.animal_id;
END;
