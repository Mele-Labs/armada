-- The review tools a rule would have run past one pull request's `cap_cents`, kept in their set with no run until
-- the owner lets them go on, and the head at which he last did. A release lasts until the next push: a run at any
-- other head is held again. Additive, new tables only. docs/concepts/pull-review.md, *Agent runs*.
CREATE TABLE check_set_held (
    set_id INTEGER NOT NULL,
    tool   TEXT    NOT NULL,
    PRIMARY KEY (set_id, tool)
) STRICT;

CREATE TABLE check_cap_releases (
    manifest_id TEXT    NOT NULL,
    number      INTEGER NOT NULL,
    head        TEXT    NOT NULL,
    PRIMARY KEY (manifest_id, number)
) STRICT;
