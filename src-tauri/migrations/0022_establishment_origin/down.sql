DROP TRIGGER keep_previous_handover;
ALTER TABLE stay_sender_history DROP COLUMN origin_number;
ALTER TABLE stay_sender_history DROP COLUMN origin_place;
ALTER TABLE stay_sender_history DROP COLUMN origin_establishment;
ALTER TABLE stays DROP COLUMN origin_number;
ALTER TABLE stays DROP COLUMN origin_place;
ALTER TABLE stays DROP COLUMN origin_establishment;

CREATE TRIGGER keep_previous_handover
BEFORE UPDATE OF sender_kind,sender_name,sender_location,sender_address,capture_confirmed,arrival_note ON stays
WHEN OLD.sender_kind IS NOT NEW.sender_kind OR OLD.sender_name IS NOT NEW.sender_name
    OR OLD.sender_location IS NOT NEW.sender_location OR OLD.sender_address IS NOT NEW.sender_address
    OR OLD.capture_confirmed IS NOT NEW.capture_confirmed OR OLD.arrival_note IS NOT NEW.arrival_note
BEGIN
    INSERT INTO stay_sender_history(stay_id,sender_kind,sender_name,sender_location,sender_address,capture_confirmed,arrival_note)
    VALUES(OLD.id,OLD.sender_kind,OLD.sender_name,OLD.sender_location,OLD.sender_address,OLD.capture_confirmed,OLD.arrival_note);
END;
