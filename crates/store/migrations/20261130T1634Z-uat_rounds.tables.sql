-- UAT rounds: one suite run toward a release against an environment, its sessions and every case's runs. Additive.
-- docs/practices/protocol/uat-rounds.md.
--
-- `uat_rounds` is one row a round: its suite, `feature_id` or `sub_project` with the other empty; `started_by` the Job
-- that started it, empty where he did from Bridge; `signed_off_at` his sign-off, after which nothing of the round changes.
-- `uat_round_cases` is each case the round pinned, at the `version` he had confirmed, with the feature's slug, empty for a
-- sub project's own case; `waiver` is his reason, empty until he waives it. `uat_round_sessions` is one row a session Job,
-- `kind` `full` or `retest`, `cases` a JSON list of case ids. `uat_case_runs` keeps **every** run, so a case's history
-- across rounds stays; the round's is the newest of each case. `steps` is the evidence, as the wire writes it.
-- `uat_environment_changes` is what a session changed in the environment and how it was put back.
CREATE TABLE uat_rounds (
    id               TEXT PRIMARY KEY,
    project          TEXT NOT NULL,
    feature_id       TEXT NOT NULL DEFAULT '',
    sub_project      TEXT NOT NULL DEFAULT '',
    release          TEXT NOT NULL,
    expected_version TEXT NOT NULL,
    repository       TEXT NOT NULL,
    environment      TEXT NOT NULL,
    started_at       TEXT NOT NULL,
    started_by       TEXT NOT NULL DEFAULT '',
    signed_off_at    TEXT
) STRICT;

CREATE INDEX uat_rounds_suite ON uat_rounds (project, feature_id, sub_project);

CREATE TABLE uat_round_cases (
    round     TEXT NOT NULL,
    case_id   TEXT NOT NULL,
    number    INTEGER NOT NULL,
    feature   TEXT NOT NULL DEFAULT '',
    title     TEXT NOT NULL,
    version   INTEGER NOT NULL,
    trimmed   INTEGER NOT NULL DEFAULT 0,
    waiver    TEXT NOT NULL DEFAULT '',
    waived_at TEXT,
    PRIMARY KEY (round, case_id)
) STRICT;

CREATE TABLE uat_round_sessions (
    round      TEXT NOT NULL,
    session_id TEXT NOT NULL,
    kind       TEXT NOT NULL,
    cases      TEXT NOT NULL,
    started_at TEXT NOT NULL,
    PRIMARY KEY (round, session_id)
) STRICT;

CREATE TABLE uat_case_runs (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    round      TEXT NOT NULL,
    case_id    TEXT NOT NULL,
    session_id TEXT NOT NULL,
    result     TEXT NOT NULL,
    note       TEXT NOT NULL DEFAULT '',
    steps      TEXT NOT NULL,
    at         TEXT NOT NULL
) STRICT;

CREATE INDEX uat_case_runs_case ON uat_case_runs (case_id);
CREATE INDEX uat_case_runs_round ON uat_case_runs (round);

CREATE TABLE uat_environment_changes (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    round      TEXT NOT NULL,
    session_id TEXT NOT NULL,
    what       TEXT NOT NULL,
    ran        TEXT NOT NULL DEFAULT '',
    put_back   TEXT NOT NULL DEFAULT '',
    at         TEXT NOT NULL
) STRICT;

CREATE INDEX uat_environment_changes_round ON uat_environment_changes (round);
