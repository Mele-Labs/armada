-- A project's tasks become his ideas, and a project gains pages. `docs/practices/protocol/projects.md`, *Ideas* and *Pages*.
-- Additive: every column has a default and every table is new.
--
-- `stage` is the truth of where an idea stands (`idea`, `shaping`, `planned`, `building`, `landed`, `in_your_build`,
-- `done`) and `state` stays beside it, written with it, for the queries that read only the state. **A task kept before this
-- has no stage written ('')**, and one whose stage and state disagree (an older build ticked it) reads as the state says:
-- open is `idea`, held is `building`, asked is `landed`, done is `done`. A subtask is a sub idea the same way, under the
-- same parent. The mapping is made on read, and the first write of a stage keeps it, because an additive migration
-- updates no row.
-- `folded_into` is a JSON list of feature slugs, `page` is 1 where the idea has a page of the row's id, and `added_by` is
-- the session id of the Job that added it from his words, '' where he did.
ALTER TABLE project_rows ADD COLUMN stage TEXT NOT NULL DEFAULT '';
ALTER TABLE project_rows ADD COLUMN folded_into TEXT NOT NULL DEFAULT '[]';
ALTER TABLE project_rows ADD COLUMN page INTEGER NOT NULL DEFAULT 0;
ALTER TABLE project_rows ADD COLUMN added_by TEXT NOT NULL DEFAULT '';

-- Every move of an idea, oldest first by `rowid`. `id` is unique among the idea's moves. `by_kind` is `fleet`, `job` or
-- `person`, and `by_detail` the JSON of the fact (for `fleet`) or the holder (for `job`), '' for `person`. An undone move
-- stays, `undone` 1; for a `fleet` move that holds the idea against the same fact (`by_detail`).
CREATE TABLE idea_moves (
    row_id     TEXT NOT NULL,
    id         TEXT NOT NULL,
    from_stage TEXT NOT NULL,
    to_stage   TEXT NOT NULL,
    by_kind    TEXT NOT NULL,
    by_detail  TEXT NOT NULL DEFAULT '',
    at         TEXT NOT NULL,
    undone     INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (row_id, id)
) STRICT;

-- The stage a Job proposed for an idea and nobody has confirmed: one at a time, a later one replacing it. `by_session` is
-- the Job.
CREATE TABLE idea_proposals (
    row_id     TEXT PRIMARY KEY,
    stage      TEXT NOT NULL,
    by_session TEXT NOT NULL,
    at         TEXT NOT NULL
) STRICT;

-- What an idea links to besides issues and pull requests, in the order linked. `kind` is the link's kind, `link_key` the JSON of
-- the link without its title, which is what two links are the same by, and `title` is as it was when linked.
CREATE TABLE idea_links (
    row_id   TEXT NOT NULL,
    kind     TEXT NOT NULL,
    link_key TEXT NOT NULL,
    title    TEXT NOT NULL DEFAULT '',
    position INTEGER NOT NULL,
    PRIMARY KEY (row_id, kind, link_key)
) STRICT;

-- A page, written once and kept at its newest revision: `revision` counts the writes and `document` is the block document
-- as JSON. `kind` is `idea` (`id` is `row_id`, and the page lists under the row's project), `note` or `sub_project` (`id` is
-- `sub_project`, and the page is titled by the sub project). `title_at` is when the title was last set, in milliseconds.
CREATE TABLE project_pages (
    id          TEXT PRIMARY KEY,
    project     TEXT NOT NULL DEFAULT '',
    kind        TEXT NOT NULL,
    title       TEXT NOT NULL DEFAULT '',
    row_id      TEXT NOT NULL DEFAULT '',
    sub_project TEXT NOT NULL DEFAULT '',
    revision    INTEGER NOT NULL DEFAULT 1,
    edited_at   TEXT NOT NULL,
    title_at    INTEGER,
    document    TEXT NOT NULL
) STRICT;
CREATE INDEX project_pages_by_project ON project_pages (project);

-- The ideas he removed that a Job had added, so the Job does not write them back: the project, the Job's session id and
-- the title lowercased with its spaces collapsed.
CREATE TABLE removed_ideas (
    project  TEXT NOT NULL,
    added_by TEXT NOT NULL,
    title    TEXT NOT NULL,
    PRIMARY KEY (project, added_by, title)
) STRICT;

-- The date a sub project is meant to release, `YYYY-MM-DD`, NULL where he set none.
ALTER TABLE sub_projects ADD COLUMN release TEXT;
