PRAGMA application_id = 1396918348;
CREATE TABLE animals (
    id TEXT PRIMARY KEY NOT NULL,
    species TEXT NOT NULL CHECK (species IN ('dog','cat','other')),
    species_name TEXT,
    registry_number TEXT COLLATE NOCASE UNIQUE,
    name TEXT,
    chip TEXT UNIQUE,
    CHECK ((species = 'other' AND species_name IS NOT NULL AND length(trim(species_name)) > 0)
        OR (species IN ('dog','cat') AND species_name IS NULL))
);
CREATE TABLE stays (
    id TEXT PRIMARY KEY NOT NULL,
    animal_id TEXT NOT NULL REFERENCES animals(id),
    request_id TEXT NOT NULL UNIQUE,
    admitted_on TEXT NOT NULL,
    ended_on TEXT CHECK (ended_on IS NULL OR ended_on >= admitted_on),
    recorded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    condition TEXT,
    housing TEXT,
    sender_name TEXT,
    sender_location TEXT,
    sender_address TEXT,
    municipality TEXT
);
CREATE UNIQUE INDEX one_open_stay ON stays(animal_id) WHERE ended_on IS NULL;
CREATE INDEX animal_stay_dates ON stays(animal_id, admitted_on DESC);
