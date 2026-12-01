-- How many Jobs a Job that started Jobs lets run at once below it, where it set its own number. A row is
-- absent for a Job that never did, and it reads the machine's `limits.startedJobsAtOnce`. No foreign key.
-- Additive. docs/concepts/session/a-job-that-started-jobs.md, *Places*.
CREATE TABLE started_places (
    session_id TEXT NOT NULL PRIMARY KEY,
    places     INTEGER NOT NULL,
    set_at     TEXT NOT NULL
) STRICT;
