CREATE TABLE discharge_issuer (
    id INTEGER NOT NULL PRIMARY KEY CHECK (id = 1),
    name TEXT NOT NULL DEFAULT '',
    details TEXT NOT NULL DEFAULT '',
    revision INTEGER NOT NULL DEFAULT 0 CHECK (revision >= 0),
    CHECK (name <> '' OR details = '')
);
INSERT INTO discharge_issuer(id) VALUES (1);
