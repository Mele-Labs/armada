-- A car the Check bay owes a Job's push, kept so a Fleet that restarts checks it. One row per
-- (repository, job, branch): a newer push of that branch replaces it, and the row is dropped when the
-- car's verdict is told. `branch` is NULL where the push named none. `heard_at` is when the push was
-- heard, in unix milliseconds, so the verdict is timed from the push across a restart.
-- Additive, a new table only. docs/concepts/manifest.md, The Check bay.
CREATE TABLE check_bay_cars (
    repository TEXT    NOT NULL,
    job        TEXT    NOT NULL,
    branch     TEXT,
    worktree   TEXT    NOT NULL,
    heard_at   INTEGER NOT NULL
) STRICT;

CREATE INDEX check_bay_cars_by_job ON check_bay_cars (repository, job);
