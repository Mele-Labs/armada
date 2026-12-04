-- A change a Job proposed for its project's board, as its wire body, held until the owner approves or dismisses
-- it. One a Job for the layout and one a Job for each recipe or command id, replaced as the Job proposes again.
-- Additive, a new table only. docs/practices/protocol/projects.md, *What a Job proposes*.
CREATE TABLE board_proposals (
    id          TEXT NOT NULL PRIMARY KEY,
    project     TEXT NOT NULL,
    session_id  TEXT NOT NULL,
    slot        TEXT NOT NULL,
    proposal    TEXT NOT NULL,
    proposed_at TEXT NOT NULL,
    UNIQUE (project, session_id, slot)
) STRICT;
