ALTER TABLE stays ADD COLUMN sender_kind TEXT
    CHECK (sender_kind IN ('person','organization','shelter','unknown'));
ALTER TABLE stays ADD COLUMN capture_confirmed BOOLEAN NOT NULL DEFAULT 0;
ALTER TABLE stays ADD COLUMN arrival_note TEXT;

CREATE TABLE registry_counter (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    last_value BIGINT NOT NULL CHECK (last_value >= 0)
);
INSERT INTO registry_counter VALUES (1, 0);

CREATE TABLE stay_sender_history (
    id INTEGER PRIMARY KEY NOT NULL,
    stay_id TEXT NOT NULL REFERENCES stays(id),
    replaced_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    sender_kind TEXT,
    sender_name TEXT,
    sender_location TEXT,
    sender_address TEXT,
    capture_confirmed BOOLEAN NOT NULL,
    arrival_note TEXT
);
CREATE TRIGGER keep_previous_handover
BEFORE UPDATE OF sender_kind,sender_name,sender_location,sender_address,capture_confirmed,arrival_note ON stays
WHEN OLD.sender_kind IS NOT NEW.sender_kind OR OLD.sender_name IS NOT NEW.sender_name
    OR OLD.sender_location IS NOT NEW.sender_location OR OLD.sender_address IS NOT NEW.sender_address
    OR OLD.capture_confirmed IS NOT NEW.capture_confirmed OR OLD.arrival_note IS NOT NEW.arrival_note
BEGIN
    INSERT INTO stay_sender_history(stay_id,sender_kind,sender_name,sender_location,sender_address,capture_confirmed,arrival_note)
    VALUES(OLD.id,OLD.sender_kind,OLD.sender_name,OLD.sender_location,OLD.sender_address,OLD.capture_confirmed,OLD.arrival_note);
END;
