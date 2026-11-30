-- The review tools a rule ran on a Job's pull request when it opened, kept as one set so Fleet can tell
-- the Job once when the last of them ends, across a restart. One set a (Job, repository, pull request,
-- head commit). `told_at` is NULL until the Job was told. The runs themselves are `review_runs`' rows,
-- found by (repository, number, head, name) with kind `tool`; a set holds only which tools it started.
-- `check_set_marks` is what the Job said of each finding once the set ended: `fixed` with the commit,
-- or `for_owner`, and `why` where it gave one. Additive. docs/concepts/pull-review.md, *Agent runs*.
CREATE TABLE check_sets (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id  TEXT    NOT NULL,
    manifest_id TEXT    NOT NULL,
    number      INTEGER NOT NULL,
    head        TEXT    NOT NULL,
    started_at  TEXT    NOT NULL,
    told_at     TEXT,
    UNIQUE (session_id, manifest_id, number, head)
) STRICT;

CREATE TABLE check_set_tools (
    set_id INTEGER NOT NULL,
    tool   TEXT    NOT NULL,
    PRIMARY KEY (set_id, tool)
) STRICT;

CREATE TABLE check_set_marks (
    set_id    INTEGER NOT NULL,
    finding   TEXT    NOT NULL,
    mark      TEXT    NOT NULL,
    commit_id TEXT,
    why       TEXT,
    marked_at TEXT    NOT NULL,
    PRIMARY KEY (set_id, finding)
) STRICT;
