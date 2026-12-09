-- When Start was pressed on a Job held on its start card, so the time it sat there is counted as the
-- person's after the hold is lifted (armada-ln8e). Null for a Job never held and for one pressed before
-- this column. Additive.
ALTER TABLE hosted_sessions ADD COLUMN start_pressed_at TEXT;
