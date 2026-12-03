DROP TRIGGER initialize_care_on_intake;
CREATE TRIGGER snapshot_chip_on_intake AFTER INSERT ON stays
BEGIN
    INSERT INTO stay_care(stay_id, initial_chip, admission_chip)
    SELECT NEW.id, chip, chip FROM animals WHERE id = NEW.animal_id;
END;
