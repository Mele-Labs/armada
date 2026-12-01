-- The rounds of the quizzes a Job runs through Fleet, one row a round. `questions`, `left_over`, `answers` and `ending`
-- are the JSON Fleet wrote; the store does not read them. A round is open while `answered_at` is null. `number` counts
-- the rounds of one quiz title in one Job, from 1. No foreign key. Additive. docs/concepts/quiz.md.
CREATE TABLE quiz_rounds (
    session_id  TEXT NOT NULL,
    id          TEXT NOT NULL,
    quiz        TEXT NOT NULL,
    number      INTEGER NOT NULL,
    questions   TEXT NOT NULL,
    left_over   TEXT NOT NULL,
    wrap_pick   INTEGER NOT NULL DEFAULT 0,
    summary     TEXT,
    asked_at    TEXT NOT NULL,
    answered_at TEXT,
    answers     TEXT,
    ending      TEXT,
    PRIMARY KEY (session_id, id)
) STRICT;
