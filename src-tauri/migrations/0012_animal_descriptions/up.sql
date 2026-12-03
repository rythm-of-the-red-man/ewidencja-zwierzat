CREATE TABLE animal_descriptions (
    animal_id TEXT NOT NULL REFERENCES animals(id),
    revision INTEGER NOT NULL CHECK (revision > 0),
    born_on TEXT,
    estimated_age TEXT,
    estimated_on TEXT,
    sex TEXT CHECK (sex IN ('female', 'male', 'intersex')),
    breed TEXT,
    coat TEXT,
    marks TEXT,
    recorded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    PRIMARY KEY (animal_id, revision),
    CHECK (born_on IS NULL OR estimated_age IS NULL),
    CHECK (estimated_on IS NULL OR estimated_age IS NOT NULL)
);
