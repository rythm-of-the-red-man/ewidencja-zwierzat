DROP TRIGGER retired_recipient_insert;
DROP TRIGGER retired_sender_update;
DROP TRIGGER retired_digital_insert;
DROP TRIGGER retired_paper_insert;
DROP TRIGGER retire_documents;
DROP TRIGGER discharge_version_retain;
DROP TRIGGER paper_discharge_retain;
DROP TRIGGER paper_scan_retain;
CREATE TRIGGER discharge_version_retain BEFORE DELETE ON discharge_versions
BEGIN
    SELECT RAISE(ABORT, 'retained discharge version');
END;
CREATE TRIGGER paper_discharge_retain BEFORE DELETE ON paper_discharges
BEGIN
    SELECT RAISE(ABORT, 'retained paper discharge');
END;
CREATE TRIGGER paper_scan_retain BEFORE DELETE ON paper_discharge_scans
BEGIN
    SELECT RAISE(ABORT, 'retained paper discharge scan');
END;
DROP TABLE retention_document_metadata;
DROP TABLE retention_decisions;
