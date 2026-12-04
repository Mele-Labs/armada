-- The ask of one pull request whose review checks set to Ask me matched a moment and wait for the owner's OK, as its
-- wire body, one a (Job, repository, pull request). Another moment that matches adds to it; his run or skip shrinks or
-- drops it. Additive, a new table only. docs/concepts/pull-review.md, *Ask me*.
CREATE TABLE check_asks (
    session_id  TEXT    NOT NULL,
    manifest_id TEXT    NOT NULL,
    number      INTEGER NOT NULL,
    ask         TEXT    NOT NULL,
    raised_at   TEXT    NOT NULL,
    PRIMARY KEY (session_id, manifest_id, number)
) STRICT;
