-- Rules the owner or a Job set for every Job: Fleet hands each one to a live Job once, on its next turn, and the
-- whole active list to a Job as it starts. `retired_at` is NULL while a rule is active; a retired rule is never told.
-- `standing_rules_told` keeps each (rule, Job) it was told, so a restart tells nothing twice. Additive.
CREATE TABLE standing_rules (
    id         TEXT NOT NULL PRIMARY KEY,
    text       TEXT NOT NULL,
    added_by   TEXT NOT NULL,
    added_at   TEXT NOT NULL,
    retired_at TEXT
) STRICT;
CREATE TABLE standing_rules_told (
    rule_id    TEXT NOT NULL,
    session_id TEXT NOT NULL,
    told_at    TEXT NOT NULL,
    PRIMARY KEY (rule_id, session_id)
) STRICT;
-- The first rule held: a fault found outside the brief goes to beads, and nobody is asked who fixes it.
INSERT INTO standing_rules (id, text, added_by, added_at, retired_at) VALUES (
    'standing-beads-first',
    'Before you report a fault in Armada or in the repository, search beads (`bd search`), then comment on a match or file a new issue, then call `report_bug`. Never ask the person who fixes it.',
    'person',
    '2026-12-05T00:00:00Z',
    NULL
);
