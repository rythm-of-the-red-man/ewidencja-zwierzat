CREATE TABLE stay_exits (
    stay_id TEXT NOT NULL REFERENCES stays(id),
    revision INTEGER NOT NULL CHECK (revision > 0),
    ended_on TEXT NOT NULL,
    reason TEXT NOT NULL CHECK (reason IN ('release', 'death', 'missing')),
    party TEXT CHECK (party IN ('person', 'organization', 'establishment', 'owner')),
    name TEXT,
    surname TEXT,
    location TEXT,
    address TEXT,
    destination_number TEXT,
    recorded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    PRIMARY KEY (stay_id, revision),
    CHECK (party IS NULL OR reason = 'release'),
    CHECK (surname IS NULL OR party IS 'person' OR party IS 'owner'),
    CHECK (destination_number IS NULL OR party IS 'establishment')
);
