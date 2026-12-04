-- A Job's Judge readings, one a (kind, artifact, judge type), so two judges a rule runs on one pull
-- request keep a reading each and a press on one judge's reading leaves the other's. A reading kept
-- before judge types has no judge and reads as adversarial, so the unique index keys it so.
-- judge_readings cannot change its primary key in place, so its rows are copied here and it is left
-- where it was, read by nothing, which keeps this additive. docs/concepts/judge.md.
CREATE TABLE judge_readings_by_judge (
    session_id  TEXT    NOT NULL,
    id          TEXT    NOT NULL,
    kind        TEXT    NOT NULL,
    artifact_id TEXT    NOT NULL,
    title       TEXT    NOT NULL,
    prompt      TEXT    NOT NULL DEFAULT '',
    state       TEXT    NOT NULL,
    asked_at    TEXT    NOT NULL,
    finished_at TEXT,
    failed      TEXT,
    read        INTEGER NOT NULL DEFAULT 0,
    cost_micros INTEGER,
    judge       TEXT,
    judge_name  TEXT
) STRICT;

CREATE UNIQUE INDEX judge_readings_by_judge_one
    ON judge_readings_by_judge (session_id, kind, artifact_id, IFNULL(judge, 'adversarial'));

CREATE INDEX judge_readings_by_judge_id ON judge_readings_by_judge (session_id, id);

INSERT INTO judge_readings_by_judge
    (session_id, id, kind, artifact_id, title, prompt, state, asked_at, finished_at, failed, read, cost_micros, judge, judge_name)
SELECT session_id, id, kind, artifact_id, title, prompt, state, asked_at, finished_at, failed, read, cost_micros, judge, judge_name
FROM judge_readings;
