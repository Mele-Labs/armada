-- The machine by whom it is used, kept on each reading so the Vitals page's graph by Job has the day behind it:
-- `by_job` is a JSON list, one object a Job with a process up, then Fleet, then every other app, each
-- `{who, id?, title?, cores, memory_gb, doing?}` with `who` `job`, `fleet` or `other_apps`. `[]` where the process
-- table would not read, where the pass was skipped, and on every reading kept before this.
-- `by_job_ms` is the whole milliseconds the pass took, NULL where it did not run; `by_job_skipped` is 1 where it took
-- longer than Fleet's budget and its shares were dropped. `docs/concepts/vitals.md`. Additive.
ALTER TABLE vitals_readings ADD COLUMN by_job TEXT NOT NULL DEFAULT '[]';
ALTER TABLE vitals_readings ADD COLUMN by_job_ms INTEGER;
ALTER TABLE vitals_readings ADD COLUMN by_job_skipped INTEGER NOT NULL DEFAULT 0;
