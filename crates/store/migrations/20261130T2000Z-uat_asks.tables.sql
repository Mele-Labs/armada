-- What a UAT session asked the person before it changed the round's environment, and each Set up of a round. Additive.
-- docs/practices/protocol/uat-rounds.md.
CREATE TABLE uat_asks (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    round       TEXT NOT NULL,
    -- The session Job whose Needs you holds the ask.
    session_id  TEXT NOT NULL,
    -- `command`, one run of an allowed command, or `write`, a request that writes, for the rest of the session.
    kind        TEXT NOT NULL,
    -- The command's name, or the request: a saved one's ids, or the method and address as written.
    key         TEXT NOT NULL,
    -- What he is shown: the command line, or the method and address as written.
    what        TEXT NOT NULL,
    -- The allowed command's or the saved request's name, empty for a request of the session's own.
    ran         TEXT NOT NULL DEFAULT '',
    environment TEXT NOT NULL,
    -- `asked`, `allowed` or `refused`.
    state       TEXT NOT NULL,
    raised_at   TEXT NOT NULL,
    answered_at TEXT NOT NULL DEFAULT ''
) STRICT;

CREATE INDEX uat_asks_session ON uat_asks (session_id, state);

CREATE TABLE uat_set_ups (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    round      TEXT NOT NULL,
    session_id TEXT NOT NULL DEFAULT '',
    at         TEXT NOT NULL,
    -- Each check, as the wire writes it. Opaque here.
    checks     TEXT NOT NULL
) STRICT;

CREATE INDEX uat_set_ups_round ON uat_set_ups (round);
