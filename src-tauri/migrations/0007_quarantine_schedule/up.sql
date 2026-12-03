DROP TRIGGER snapshot_chip_on_intake;
CREATE TRIGGER initialize_care_on_intake AFTER INSERT ON stays
BEGIN
    INSERT INTO stay_care(stay_id, initial_chip, admission_chip, started_on, ended_on)
    SELECT NEW.id, chip, chip,
           CASE WHEN species IN ('dog', 'cat') THEN NEW.admitted_on END,
           CASE WHEN species IN ('dog', 'cat') THEN date(NEW.admitted_on, '+15 days') END
    FROM animals WHERE id = NEW.animal_id;
END;

-- Retain recorded dates. A later observation rules out the default end date.
WITH open_plans AS (
    SELECT s.id, coalesce(c.started_on, s.admitted_on) AS start_date,
           date(coalesce(c.started_on, s.admitted_on), '+15 days') AS default_end
    FROM stays s
    JOIN animals a ON a.id = s.animal_id
    JOIN stay_care c ON c.stay_id = s.id
    WHERE a.species IN ('dog', 'cat') AND s.ended_on IS NULL
          AND (c.started_on IS NULL OR c.ended_on IS NULL)
)
UPDATE stay_care
SET started_on = p.start_date,
    ended_on = coalesce(stay_care.ended_on, CASE WHEN NOT EXISTS (
        SELECT 1 FROM quarantine_observations
        WHERE stay_id = p.id AND observed_on > p.default_end
    ) THEN p.default_end END)
FROM open_plans p
WHERE stay_care.stay_id = p.id;
