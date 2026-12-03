-- A pause a project's first mate asked for on one of its Jobs: kept from the ask, with `paused_at` empty until the
-- Job's turn ends and Fleet pauses it, then the pause marker it set, as `live_waits` keeps a wait's. **Its Resume lifts
-- only a pause still marked here**; a pause the person made needs his. Any Resume drops the row. One a Job. No foreign
-- key. Additive. docs/concepts/session/pausing-a-job.md.
CREATE TABLE first_mate_pauses (
    session_id TEXT PRIMARY KEY,
    asked_at   TEXT NOT NULL,
    paused_at  TEXT
) STRICT;
