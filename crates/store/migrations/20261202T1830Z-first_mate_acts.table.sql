-- Every act a project's first mate made through Fleet's door, kept as it was made so it can read what it did and he can
-- undo one. One row an act: a call that changed something, or was refused. `job` is the Job it named, where it named one.
-- `words` is what it said or asked, cut to 2000 characters. `detail` is what Fleet needs to reverse it and nobody else
-- reads: a hold's id, the rule a lift dropped, the act of a command. `undone_at` is empty until he undoes it. No foreign
-- key. Additive.
CREATE TABLE first_mate_acts (
    id        TEXT PRIMARY KEY,
    project   TEXT NOT NULL,
    at        TEXT NOT NULL,
    operation TEXT NOT NULL,
    job       TEXT,
    words     TEXT NOT NULL,
    outcome   TEXT NOT NULL,
    why       TEXT,
    detail    TEXT,
    undone_at TEXT
) STRICT;
CREATE INDEX first_mate_acts_by_project ON first_mate_acts (project, at);
