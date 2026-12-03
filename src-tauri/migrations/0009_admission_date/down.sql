DROP TRIGGER keep_previous_stay_details;
ALTER TABLE stay_detail_history DROP COLUMN admitted_on;
ALTER TABLE stay_care DROP COLUMN manual_quarantine_end;
ALTER TABLE stay_care DROP COLUMN manual_quarantine_start;
CREATE TRIGGER keep_previous_stay_details BEFORE UPDATE OF condition, housing, municipality ON stays
WHEN OLD.condition IS NOT NEW.condition OR OLD.housing IS NOT NEW.housing
    OR OLD.municipality IS NOT NEW.municipality
BEGIN
    INSERT INTO stay_detail_history (stay_id, condition, housing, municipality)
    VALUES (OLD.id, OLD.condition, OLD.housing, OLD.municipality);
END;
