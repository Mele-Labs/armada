-- A time a project's first mate asked Fleet to wake it at, with its own words: once, or daily at a local HH:MM. `next_at` is
-- the next wake as UTC RFC 3339; a once reminder is dropped after it fires and a daily one moves to the next day's time.
-- `at_time` is the local HH:MM of a daily one and empty for a once. No foreign key. Additive.
CREATE TABLE first_mate_reminders (
    id      TEXT PRIMARY KEY,
    project TEXT NOT NULL,
    words   TEXT NOT NULL,
    next_at TEXT NOT NULL,
    daily   INTEGER NOT NULL,
    at_time TEXT,
    set_at  TEXT NOT NULL
) STRICT;

CREATE INDEX first_mate_reminders_by_time ON first_mate_reminders (next_at);
