-- When each field of a project was last edited, in the editing Mac's milliseconds, so an edit another Mac queued while
-- this one slept is applied only to a field it is newer than: `name`, `members`, `values`, `shared` and `place`, as task
-- fields have it in `project_rows` (armada-1qmm). No row is never edited, older than any edit. Additive.
CREATE TABLE project_field_edits (
    project_id TEXT NOT NULL,
    field      TEXT NOT NULL,
    at         INTEGER NOT NULL,
    PRIMARY KEY (project_id, field)
) STRICT;
