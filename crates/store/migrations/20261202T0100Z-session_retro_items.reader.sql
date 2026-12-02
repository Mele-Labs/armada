-- Who reads a retro item, and what a person did with it beside a Job: the issue filed for it, or the Logbook
-- entry it was kept as. `settled_at` is when he agreed to it or kept it. `repeats_retro` and `repeats_ordinal` name the earlier item, resolved, that this one
-- brings back. All are NULL on an item kept before. Additive.
ALTER TABLE session_retro_items ADD COLUMN reader TEXT
    CHECK (reader IS NULL OR reader IN ('owner', 'future_jobs', 'first_mate'));
ALTER TABLE session_retro_items ADD COLUMN repeats_retro INTEGER;
ALTER TABLE session_retro_items ADD COLUMN repeats_ordinal INTEGER;
ALTER TABLE session_retro_items ADD COLUMN issue_filed TEXT;
ALTER TABLE session_retro_items ADD COLUMN logbook_entry TEXT;
ALTER TABLE session_retro_items ADD COLUMN settled_at TEXT;
