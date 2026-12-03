-- The head of each pull request Fleet last read for the review tools a rule runs on a push: a head the
-- pull reading finds that is not this one is a push, and the tools set `on` `push` whose scope it touched run.
-- One row a (repository, pull request). Additive. docs/concepts/pull-review.md, *Agent runs*.
CREATE TABLE check_pull_heads (
    manifest_id TEXT    NOT NULL,
    number      INTEGER NOT NULL,
    head        TEXT    NOT NULL,
    PRIMARY KEY (manifest_id, number)
) STRICT;
