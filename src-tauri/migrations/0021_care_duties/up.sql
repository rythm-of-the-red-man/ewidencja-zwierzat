CREATE TABLE chip_submissions (
    stay_id TEXT NOT NULL REFERENCES stay_care(stay_id),
    marked_on TEXT NOT NULL,
    marked_number TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    withdrawn BOOLEAN NOT NULL DEFAULT 0 CHECK (withdrawn IN (0,1)),
    submitted_on TEXT NOT NULL CHECK (submitted_on >= marked_on),
    database_name TEXT NOT NULL CHECK (length(trim(database_name)) > 0),
    PRIMARY KEY (stay_id, marked_on, marked_number, revision)
);

CREATE TABLE reproduction_assessments (
    stay_id TEXT NOT NULL REFERENCES stays(id),
    revision INTEGER NOT NULL CHECK (revision > 0),
    assessed_on TEXT NOT NULL,
    maturity TEXT NOT NULL CHECK (maturity IN ('unknown','immature','mature')),
    status TEXT NOT NULL CHECK (status IN ('unknown','intact','cleared')),
    reviewed_contraindication TEXT,
    CHECK ((status = 'cleared') = (reviewed_contraindication IS NOT NULL)),
    PRIMARY KEY (stay_id, revision)
);
