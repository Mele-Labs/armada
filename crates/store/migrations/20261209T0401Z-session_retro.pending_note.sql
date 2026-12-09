CREATE TABLE session_retro_pending_notes (
    session_id TEXT PRIMARY KEY NOT NULL,
    covers_from TEXT,
    answered_at TEXT NOT NULL,
    note TEXT NOT NULL
) STRICT;
