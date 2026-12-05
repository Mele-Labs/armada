-- A retro's page update drawn in place. `removes` is a JSON list of the section's lines, word for word, the update takes
-- out, '[]' where it only adds. `feature_id` is the feature whose page a `section` lands on, '' for a `pattern` or a `doc`
-- and on every row kept before this. docs/practices/protocol/what-a-job-worked-with.md. Additive.
ALTER TABLE session_retro_worked ADD COLUMN removes TEXT NOT NULL DEFAULT '[]';
ALTER TABLE session_retro_worked ADD COLUMN feature_id TEXT NOT NULL DEFAULT '';

-- The names of the entries a retro was handed and suggested nothing for, in the record's order.
CREATE TABLE session_retro_worked_none (
    retro_id INTEGER NOT NULL REFERENCES session_retros(retro_id),
    ordinal  INTEGER NOT NULL CHECK (ordinal >= 0),
    name     TEXT NOT NULL,
    PRIMARY KEY (retro_id, ordinal)
) STRICT;
