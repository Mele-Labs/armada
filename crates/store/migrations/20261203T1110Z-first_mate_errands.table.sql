-- The errands the person handed a project's first mate, kept so a restart or a hand on at the context limit loses none.
-- One row an errand, per project. `until` and `every` are his words or a time, kept as text and never read. `state` is
-- `open` or `ended`. No foreign key. Additive.
CREATE TABLE first_mate_errands (
    id         TEXT PRIMARY KEY,
    project    TEXT NOT NULL,
    words      TEXT NOT NULL,
    until      TEXT,
    every      TEXT,
    state      TEXT NOT NULL,
    set_at     TEXT NOT NULL,
    ended_at   TEXT,
    ended_why  TEXT
) STRICT;
