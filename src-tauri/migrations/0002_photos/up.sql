CREATE TABLE photos (
    animal_id TEXT PRIMARY KEY NOT NULL REFERENCES animals(id),
    original BLOB NOT NULL,
    media_type TEXT NOT NULL,
    preview BLOB NOT NULL
);
