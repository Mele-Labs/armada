-- The line of each pinned command the owner confirmed a run of on this Mac. A run asks him first until the line it
-- would run is the one kept here, so a changed command asks again. Additive, a new table only.
-- docs/practices/protocol/projects.md, *Pinned commands*.
CREATE TABLE pinned_confirmed (
    project      TEXT NOT NULL,
    command_id   TEXT NOT NULL,
    run          TEXT NOT NULL,
    confirmed_at TEXT NOT NULL,
    PRIMARY KEY (project, command_id)
) STRICT;
