-- `from_saved` is 0 where settings.json held no value for the key before the change, so an Undo drops the key and the shipped
-- value is in force again. It was first added to the vitals migration after that had run, so a store made before has no column.
-- Rows already kept are taken as saved: they are put back as they were, as before the column.
ALTER TABLE limit_changes ADD COLUMN from_saved INTEGER NOT NULL DEFAULT 1;
