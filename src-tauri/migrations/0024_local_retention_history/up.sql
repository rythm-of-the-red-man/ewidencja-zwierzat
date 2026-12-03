-- Keep decisions known to this installation even when a different registry is imported.
-- Only the decisions associated with stays in the current registry travel with an export.
CREATE TABLE local_retention_history (
    stay_id TEXT NOT NULL,
    category TEXT NOT NULL CHECK (category IN ('sender','recipient','documents')),
    PRIMARY KEY (stay_id, category)
) WITHOUT ROWID;

INSERT INTO local_retention_history SELECT stay_id,category FROM retention_decisions;

CREATE TRIGGER remember_local_retention AFTER INSERT ON retention_decisions
BEGIN
    INSERT OR IGNORE INTO local_retention_history(stay_id,category) VALUES (NEW.stay_id,NEW.category);
END;
