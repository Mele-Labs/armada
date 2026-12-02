-- A notice Fleet held for a Job the plan's limit stopped, told once the Job is back. One row a notice;
-- deleted when it is told. The same words of one notice are held once a Job. `notice` is the word a
-- thread row carries. No foreign key, as `session_limit` has none. Additive.
-- docs/concepts/session/a-job-that-hit-the-plans-limit.md.
CREATE TABLE held_notices (
    id         INTEGER PRIMARY KEY,
    session_id TEXT NOT NULL,
    notice     TEXT NOT NULL,
    text       TEXT NOT NULL,
    news       INTEGER NOT NULL DEFAULT 0,
    held_at    TEXT NOT NULL,
    UNIQUE (session_id, notice, text)
) STRICT;
