-- The Job's one fix round on what a set of review tools found, and the card of what it left. `rerun` marks a set
-- that re-ran the tools a fix round touched: it ends the round and is told to nobody. `round_ended_at` is when the
-- round on a told set ended. On a mark, `reason` is the owner's line where he waived it, and `sent_back_at` stands
-- while a finding he sent back waits on its one more round. `check_cards` holds the Needs you card of each pull
-- request a round left something on, as its wire body, one a (Job, repository, pull request). Additive.
-- docs/concepts/pull-review.md, *Agent runs*.
ALTER TABLE check_sets ADD COLUMN rerun INTEGER NOT NULL DEFAULT 0;
ALTER TABLE check_sets ADD COLUMN round_ended_at TEXT;
ALTER TABLE check_set_marks ADD COLUMN reason TEXT;
ALTER TABLE check_set_marks ADD COLUMN sent_back_at TEXT;

CREATE TABLE check_cards (
    session_id  TEXT    NOT NULL,
    manifest_id TEXT    NOT NULL,
    number      INTEGER NOT NULL,
    card        TEXT    NOT NULL,
    raised_at   TEXT    NOT NULL,
    PRIMARY KEY (session_id, manifest_id, number)
) STRICT;
