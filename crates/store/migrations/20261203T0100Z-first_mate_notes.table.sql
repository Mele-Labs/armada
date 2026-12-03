-- A note or bug report about Armada held for Armada's first mate: the first mate of the project that holds Armada's own
-- repository. One row a note, by the note's own id. `kind` is `bug` for a bug report and `annotation` for a note he left on
-- a screen of Armada. `held_at` is when it was held, and
-- the hold lapses fifteen minutes after; `told_at` is when the first mate was told of it, `lapsed_at` when its lapse was
-- published. `outcome` is empty until the first mate settles it: `job`, `issue`, `held`, `dropped` or `merged_into`, with
-- `detail` the Job, the issue, the reason or the note it was merged into. An annotation keeps the repository it was left on
-- (`manifest`), what the first mate is told of it (`title`, `words`), the send it came in (`batch`, empty for one left
-- unsent) and what its lapse needs (`payload`: the send, on the batch's first row, or the note's file). No foreign key.
-- Additive.
CREATE TABLE first_mate_notes (
    note       TEXT PRIMARY KEY,
    kind       TEXT NOT NULL,
    project    TEXT NOT NULL,
    held_at    TEXT NOT NULL,
    told_at    TEXT,
    lapsed_at  TEXT,
    outcome    TEXT,
    detail     TEXT,
    settled_at TEXT,
    settled_by TEXT,
    manifest   TEXT,
    batch      TEXT,
    title      TEXT,
    words      TEXT,
    payload    TEXT
) STRICT;
