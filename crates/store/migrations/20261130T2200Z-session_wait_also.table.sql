-- The second and later waits of a Session that waits on more than one Session. The first wait stays in
-- `session_waits`, which also holds what the Session starts on (`brief`, `held`) and when it started
-- (`started_at`), so a build that does not know this table reads a Session that waits on several as
-- waiting on its first. `slot` counts from 1 in the order the waits were made. No foreign key. Additive.
-- docs/concepts/session/a-job-that-started-jobs.md, *Waits on several Jobs*.
CREATE TABLE session_wait_also (
    session_id  TEXT NOT NULL,
    slot        INTEGER NOT NULL,
    on_session  TEXT NOT NULL,
    condition   TEXT NOT NULL,
    part        TEXT NOT NULL DEFAULT '',
    base        TEXT NOT NULL,
    needs       TEXT NOT NULL DEFAULT '',
    told        INTEGER NOT NULL DEFAULT 0,
    by          TEXT NOT NULL,
    pull_number TEXT,
    pull_branch TEXT,
    created_at  TEXT NOT NULL,
    PRIMARY KEY (session_id, slot)
) STRICT;
CREATE INDEX session_wait_also_on ON session_wait_also (on_session);
