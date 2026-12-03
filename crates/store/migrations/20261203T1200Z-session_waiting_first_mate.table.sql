-- A project's first mate's reading of one of its Jobs' open asks (`read_item`), apart from the Job's own reading on
-- `session_waiting`, so the Job's `waiting_for` never writes over it. One row an ask: its one-line read, the Jobs it is
-- about as ids one a line, and its feature area, each empty where it gave none. Any open ask, the Job's or Fleet's, so it
-- is not a column of `session_waiting`. The store deletes the row when the ask closes or the Job drops it. Additive.
CREATE TABLE session_waiting_first_mate (
    session_id TEXT NOT NULL,
    item_id    TEXT NOT NULL,
    reading    TEXT NOT NULL,
    about_jobs TEXT NOT NULL,
    area       TEXT NOT NULL,
    -- When the first mate attached it, RFC3339.
    at         TEXT NOT NULL,
    PRIMARY KEY (session_id, item_id)
) STRICT;
