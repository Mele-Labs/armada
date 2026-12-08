CREATE TABLE project_artifacts (
    project TEXT NOT NULL,
    id TEXT NOT NULL,
    origin_job TEXT NOT NULL,
    origin_key TEXT NOT NULL,
    kind TEXT NOT NULL,
    title TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    archived_at INTEGER,
    reference_removed_at INTEGER,
    PRIMARY KEY (project, id),
    UNIQUE (project, origin_job, origin_key)
) STRICT;

CREATE TABLE project_artifact_revisions (
    sequence INTEGER PRIMARY KEY,
    project TEXT NOT NULL,
    artifact TEXT NOT NULL,
    source_revision TEXT,
    at INTEGER NOT NULL,
    title TEXT NOT NULL,
    words TEXT NOT NULL,
    payload BLOB NOT NULL,
    UNIQUE (project, artifact, source_revision),
    FOREIGN KEY (project, artifact) REFERENCES project_artifacts (project, id)
) STRICT;

CREATE INDEX project_artifact_revision_order
    ON project_artifact_revisions (project, artifact, at DESC, sequence DESC);

CREATE TABLE project_artifact_tags (
    project TEXT NOT NULL,
    artifact TEXT NOT NULL,
    tag TEXT NOT NULL,
    PRIMARY KEY (project, artifact, tag),
    FOREIGN KEY (project, artifact) REFERENCES project_artifacts (project, id)
) STRICT;

CREATE TABLE project_artifact_tree (
    project TEXT NOT NULL,
    artifact TEXT NOT NULL,
    parent TEXT,
    position INTEGER NOT NULL,
    PRIMARY KEY (project, artifact),
    FOREIGN KEY (project, artifact) REFERENCES project_artifacts (project, id),
    FOREIGN KEY (project, parent) REFERENCES project_artifact_tree (project, artifact)
) STRICT;

CREATE TABLE project_artifact_imports (
    project TEXT NOT NULL,
    origin_job TEXT NOT NULL,
    source_stamp TEXT NOT NULL,
    PRIMARY KEY (project, origin_job)
) STRICT;
