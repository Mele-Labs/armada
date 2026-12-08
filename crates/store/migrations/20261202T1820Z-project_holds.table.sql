-- A rule the person gave a project's first mate to hold every Job of the project to until he lifts it, such as "no local
-- builds, CI only". One row a hold, kept per project. Fleet puts the live ones into each Job's start note and every
-- helper's brief, and tells the running Jobs once when one is set or lifted. No foreign key. Additive.
CREATE TABLE project_holds (
    id      TEXT PRIMARY KEY,
    project TEXT NOT NULL,
    rule    TEXT NOT NULL,
    set_at  TEXT NOT NULL,
    set_by  TEXT NOT NULL
) STRICT;
