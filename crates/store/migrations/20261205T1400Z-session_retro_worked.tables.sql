-- The retro's *What it worked with* part: each entry a retro suggested an update for, with that update, and when the
-- person handed it to the Job. An entry with no suggestion is not kept. docs/concepts/retro.md. Additive.
CREATE TABLE session_retro_worked (
    retro_id  INTEGER NOT NULL REFERENCES session_retros(retro_id),
    ordinal   INTEGER NOT NULL CHECK (ordinal >= 0),
    entry_id  TEXT NOT NULL,
    kind      TEXT NOT NULL,
    name      TEXT NOT NULL,
    touched   TEXT NOT NULL,
    how       TEXT NOT NULL,
    offer     TEXT NOT NULL,
    section   TEXT,
    words     TEXT NOT NULL,
    place     TEXT NOT NULL,
    lands     TEXT NOT NULL,
    handed_at TEXT,
    PRIMARY KEY (retro_id, entry_id)
) STRICT;
