DROP TRIGGER keep_previous_stay_details;
ALTER TABLE stay_detail_history DROP COLUMN municipality;
CREATE TRIGGER keep_previous_stay_details BEFORE UPDATE OF condition, housing ON stays
WHEN OLD.condition IS NOT NEW.condition OR OLD.housing IS NOT NEW.housing
BEGIN
    INSERT INTO stay_detail_history (stay_id, condition, housing)
    VALUES (OLD.id, OLD.condition, OLD.housing);
END;
