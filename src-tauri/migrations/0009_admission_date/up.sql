ALTER TABLE stay_care ADD COLUMN manual_quarantine_start BOOLEAN NOT NULL DEFAULT 0;
ALTER TABLE stay_care ADD COLUMN manual_quarantine_end BOOLEAN NOT NULL DEFAULT 0;

-- Earlier versions stored dates but not their origin. Follow a default only if
-- it still matches the intake schedule and no previous revision contradicts it.
WITH plans AS (
    SELECT c.stay_id,
           c.started_on IS NOT s.admitted_on OR
               max(h.id IS NOT NULL AND json_extract(h.previous_data, '$.startedOn') IS NOT c.started_on) AS manual_start,
           c.ended_on IS NOT date(s.admitted_on, '+15 days') OR
               max(h.id IS NOT NULL AND json_extract(h.previous_data, '$.endedOn') IS NOT c.ended_on) AS manual_end
    FROM stay_care c JOIN stays s ON s.id = c.stay_id
    LEFT JOIN care_history h ON h.stay_id = c.stay_id
    GROUP BY c.stay_id
)
UPDATE stay_care
SET manual_quarantine_start = p.manual_start, manual_quarantine_end = p.manual_end
FROM plans p WHERE stay_care.stay_id = p.stay_id;

ALTER TABLE stay_detail_history ADD COLUMN admitted_on TEXT;
DROP TRIGGER keep_previous_stay_details;
CREATE TRIGGER keep_previous_stay_details BEFORE UPDATE OF condition, housing, municipality, admitted_on ON stays
WHEN OLD.condition IS NOT NEW.condition OR OLD.housing IS NOT NEW.housing
    OR OLD.municipality IS NOT NEW.municipality OR OLD.admitted_on IS NOT NEW.admitted_on
BEGIN
    INSERT INTO stay_detail_history (stay_id, condition, housing, municipality, admitted_on)
    VALUES (OLD.id, OLD.condition, OLD.housing, OLD.municipality, OLD.admitted_on);
END;
