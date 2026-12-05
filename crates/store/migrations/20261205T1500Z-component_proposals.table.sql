-- A component a Job proposed for its project's design library with propose_component, as its wire entry, one a
-- (project, name). The Job proposing it again replaces it; his Approve stamps approved_at, and the row is dropped once
-- the library file on main holds the name. Additive, a new table only. docs/concepts/design-library.md.
CREATE TABLE component_proposals (
    project       TEXT    NOT NULL,
    name          TEXT    NOT NULL,
    session_id    TEXT    NOT NULL,
    entry         TEXT    NOT NULL,
    proposed_at   TEXT    NOT NULL,
    changes_asked INTEGER NOT NULL DEFAULT 0,
    approved_at   TEXT,
    PRIMARY KEY (project, name)
) STRICT;
