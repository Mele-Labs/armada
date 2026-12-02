-- What Fleet asks the person itself, in no Job's list: a red main nobody is on, a short disk, a new pull request.
-- One row each time an ask is raised. It stands until it leaves (`left_at`), and an answer (`answered_at`) takes it off
-- To review while it stands, so a disk he answered is not asked again until it has been over the hold. Additive.
-- docs/practices/protocol/fleet-asks-in-to-review.md.
CREATE TABLE fleet_asks (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    -- `red:<manifest>:<commit>`, `disk:<manifest>` or `review:<manifest>:<number>`: one standing row a key.
    key         TEXT NOT NULL,
    -- `red_main`, `short_disk` or `new_pull_request`.
    kind        TEXT NOT NULL,
    manifest_id TEXT NOT NULL,
    text        TEXT NOT NULL,
    why         TEXT NOT NULL DEFAULT '',
    -- The labels he picks from, one a line.
    options     TEXT NOT NULL,
    raised_at   TEXT NOT NULL,
    answered_at TEXT NOT NULL DEFAULT '',
    -- The label he picked.
    answer      TEXT NOT NULL DEFAULT '',
    left_at     TEXT NOT NULL DEFAULT ''
) STRICT;

CREATE INDEX fleet_asks_standing ON fleet_asks (key, left_at);
