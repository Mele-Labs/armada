-- A live Job that waits on another Job: it pauses when its turn ends, and Fleet resumes it when the
-- condition holds. `condition`, `part` and the pull request are a start-after wait's (`session_waits`).
-- `paused_at` is the pause marker the wait set when it paused the Job, as `session_snooze` keeps its own:
-- Fleet resumes the Job only while its pause is still that one. `held_for_walk` is 1 while a turn ended
-- with a walk of the Job open, so the pause waits for the walk. One wait a Job. No foreign key. Additive.
-- docs/concepts/session/pausing-a-job.md, *A wait on another Job*.
CREATE TABLE live_waits (
    session_id  TEXT PRIMARY KEY,
    on_session  TEXT NOT NULL,
    condition   TEXT NOT NULL,
    part        TEXT NOT NULL DEFAULT '',
    by          TEXT NOT NULL,
    pull_number TEXT,
    pull_branch TEXT,
    created_at  TEXT NOT NULL,
    paused_at   TEXT,
    held_for_walk INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX live_waits_on ON live_waits (on_session);
