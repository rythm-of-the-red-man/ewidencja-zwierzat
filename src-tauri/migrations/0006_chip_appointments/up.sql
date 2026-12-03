ALTER TABLE stay_care ADD COLUMN booked_on TEXT;
ALTER TABLE stay_care ADD COLUMN awaiting_vet BOOLEAN NOT NULL DEFAULT 0
    CHECK (awaiting_vet IN (0, 1) AND (awaiting_vet = 0 OR vet_note IS NULL));
