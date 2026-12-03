DROP TRIGGER keep_previous_handover;
DROP TABLE stay_sender_history;
DROP TABLE registry_counter;
ALTER TABLE stays DROP COLUMN arrival_note;
ALTER TABLE stays DROP COLUMN capture_confirmed;
ALTER TABLE stays DROP COLUMN sender_kind;
