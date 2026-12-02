-- What a plan group must find out and what it has settled (docs/concepts/session.md, *The plan*). A
-- question is a row, kept whole with the plan as tasks are, with its answer once one is accepted: a
-- verdict, the evidence one line each, the Job that answered (NULL for the plan's own) and when. A
-- group's decisions are one line each, as its sketches are. `next_question` keeps a `q<n>` from being
-- given twice. A plan kept before this reads no questions and no decisions. Additive.
ALTER TABLE session_plan ADD COLUMN next_question INTEGER NOT NULL DEFAULT 1;
ALTER TABLE session_plan_groups ADD COLUMN decisions TEXT NOT NULL DEFAULT '';

CREATE TABLE session_plan_questions (
    session_id  TEXT NOT NULL,
    group_id    TEXT NOT NULL,
    position    INTEGER NOT NULL,
    question_id TEXT NOT NULL,
    text        TEXT NOT NULL,
    proved_when TEXT NOT NULL,
    verdict     TEXT CHECK (verdict IN ('yes', 'no')),
    evidence    TEXT NOT NULL DEFAULT '',
    answered_by TEXT,
    answered_at TEXT,
    PRIMARY KEY (session_id, question_id)
) STRICT;
