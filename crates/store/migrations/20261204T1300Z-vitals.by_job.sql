-- The machine by whom it is used, kept on each reading so the Vitals page's graph by Job has the day behind it:
-- `by_job` is a JSON list, one object a Job with a process up, then Fleet, then every other app, each
-- `{who, id?, title?, cores, memory_gb, doing?}` with `who` `job`, `fleet` or `other_apps`. `[]` where the process
-- table would not read, and on every reading kept before this. `docs/concepts/vitals.md`. Additive.
ALTER TABLE vitals_readings ADD COLUMN by_job TEXT NOT NULL DEFAULT '[]';
