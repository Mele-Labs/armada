-- A feature's test cases, and a sub project goal's. Additive. docs/concepts/feature-catalog.md, *Test cases*.
--
-- `test_cases` is one row a case: the suite it belongs to, `feature_id` or `sub_project` with the other empty, and its
-- number within that suite, never reused. `test_case_versions` is one row a version of its words: a confirmed case edited
-- gains a row and the old one stays as it was. `steps` is a JSON list of `{does, checked_by, check}`. `source` is
-- `drafted`, `imported` or `written`; `from_where` is what an import came from; `job` the Job that wrote it, empty for
-- his own. `confirmed_at` is his confirm, absent until then; a case runs at its newest confirmed version.
CREATE TABLE test_cases (
    id          TEXT PRIMARY KEY,
    project     TEXT NOT NULL,
    feature_id  TEXT NOT NULL DEFAULT '',
    sub_project TEXT NOT NULL DEFAULT '',
    number      INTEGER NOT NULL,
    made_at     TEXT NOT NULL,
    UNIQUE (project, feature_id, sub_project, number)
) STRICT;

CREATE TABLE test_case_versions (
    case_id       TEXT NOT NULL,
    version       INTEGER NOT NULL,
    title         TEXT NOT NULL,
    preconditions TEXT NOT NULL DEFAULT '',
    steps         TEXT NOT NULL,
    expected      TEXT NOT NULL,
    source        TEXT NOT NULL,
    from_where    TEXT NOT NULL DEFAULT '',
    job           TEXT NOT NULL DEFAULT '',
    written_at    TEXT NOT NULL,
    confirmed_at  TEXT,
    PRIMARY KEY (case_id, version)
) STRICT;
