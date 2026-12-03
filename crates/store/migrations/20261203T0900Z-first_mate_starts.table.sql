-- A start a Job asked for, held for its project's first mate. `start` is the start whole as the Job asked it (JSON), so a
-- start nothing settled starts as it would have. `state` is held, queued, settled or lapsed; `outcome` is how the first
-- mate settled it (JSON), the last time it did. No foreign key. Additive.
CREATE TABLE first_mate_starts (
    id         TEXT PRIMARY KEY,
    project    TEXT NOT NULL,
    job        TEXT NOT NULL,
    title      TEXT NOT NULL,
    message    TEXT NOT NULL,
    start      TEXT NOT NULL,
    held_at    TEXT NOT NULL,
    state      TEXT NOT NULL,
    outcome    TEXT,
    settled_at TEXT
) STRICT;

CREATE INDEX first_mate_starts_by_project ON first_mate_starts (project, held_at);
CREATE INDEX first_mate_starts_by_state ON first_mate_starts (state);
