CREATE TABLE stay_detail_history (
    id INTEGER PRIMARY KEY NOT NULL,
    stay_id TEXT NOT NULL REFERENCES stays(id),
    replaced_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    condition TEXT,
    housing TEXT
);
CREATE TRIGGER keep_previous_stay_details BEFORE UPDATE OF condition, housing ON stays
WHEN OLD.condition IS NOT NEW.condition OR OLD.housing IS NOT NEW.housing
BEGIN
    INSERT INTO stay_detail_history (stay_id, condition, housing)
    VALUES (OLD.id, OLD.condition, OLD.housing);
END;
