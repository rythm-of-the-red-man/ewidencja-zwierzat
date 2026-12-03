ALTER TABLE stays ADD COLUMN origin_establishment BOOLEAN NOT NULL DEFAULT 0
    CHECK (origin_establishment IN (0,1));
ALTER TABLE stays ADD COLUMN origin_place TEXT
    CHECK (origin_place IS NULL OR (origin_establishment = 1 AND length(trim(origin_place)) > 0));
ALTER TABLE stays ADD COLUMN origin_number TEXT
    CHECK (origin_number IS NULL OR (origin_establishment = 1 AND length(trim(origin_number)) > 0));

ALTER TABLE stay_sender_history ADD COLUMN origin_establishment BOOLEAN NOT NULL DEFAULT 0
    CHECK (origin_establishment IN (0,1));
ALTER TABLE stay_sender_history ADD COLUMN origin_place TEXT
    CHECK (origin_place IS NULL OR (origin_establishment = 1 AND length(trim(origin_place)) > 0));
ALTER TABLE stay_sender_history ADD COLUMN origin_number TEXT
    CHECK (origin_number IS NULL OR (origin_establishment = 1 AND length(trim(origin_number)) > 0));

DROP TRIGGER keep_previous_handover;
CREATE TRIGGER keep_previous_handover
BEFORE UPDATE OF sender_kind,sender_name,sender_location,sender_address,capture_confirmed,arrival_note,
                 origin_establishment,origin_place,origin_number ON stays
WHEN OLD.sender_kind IS NOT NEW.sender_kind OR OLD.sender_name IS NOT NEW.sender_name
    OR OLD.sender_location IS NOT NEW.sender_location OR OLD.sender_address IS NOT NEW.sender_address
    OR OLD.capture_confirmed IS NOT NEW.capture_confirmed OR OLD.arrival_note IS NOT NEW.arrival_note
    OR OLD.origin_establishment IS NOT NEW.origin_establishment OR OLD.origin_place IS NOT NEW.origin_place
    OR OLD.origin_number IS NOT NEW.origin_number
BEGIN
    INSERT INTO stay_sender_history(stay_id,sender_kind,sender_name,sender_location,sender_address,
                                    capture_confirmed,arrival_note,origin_establishment,origin_place,origin_number)
    VALUES(OLD.id,OLD.sender_kind,OLD.sender_name,OLD.sender_location,OLD.sender_address,
           OLD.capture_confirmed,OLD.arrival_note,OLD.origin_establishment,OLD.origin_place,OLD.origin_number);
END;
