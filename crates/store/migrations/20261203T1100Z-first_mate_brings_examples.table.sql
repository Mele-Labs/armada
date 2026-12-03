-- The two examples a project's first mate writes under each line of what it brings the person: one it would bring him, one
-- it would not. Its own reading of his line, so kept apart from the contract, which only he writes. One row a line, per
-- project. No foreign key. Additive.
CREATE TABLE first_mate_brings_examples (
    project     TEXT NOT NULL,
    line        TEXT NOT NULL,
    would_bring TEXT NOT NULL,
    would_not   TEXT NOT NULL,
    written_at  TEXT NOT NULL,
    PRIMARY KEY (project, line)
) STRICT;
