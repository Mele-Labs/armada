//! Durable project artifact identity and content. The origin key is an import
//! alias. It stays usable when the originating Job is no longer running.

use std::path::Path;

use rusqlite::{params, Connection, OpenFlags, OptionalExtension, Row};

use crate::error::{fault, WriteError};
use crate::Store;

pub struct ProjectArtifactSource<'a> {
    pub project: &'a str,
    pub job: &'a str,
    pub key: &'a str,
    pub kind: &'a str,
    pub title: &'a str,
    pub revision: &'a str,
    pub at: i64,
    pub text: &'a str,
    pub payload: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectArtifactEntry {
    pub id: String,
    pub job: String,
    pub origin_key: String,
    pub kind: String,
    pub title: String,
    pub updated_at: i64,
    pub archived_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptProjectArtifact {
    pub entry: ProjectArtifactEntry,
    pub sequence: i64,
    pub payload: Vec<u8>,
}

const ENTRY: &str = "a.id, a.origin_job, a.origin_key, a.kind, r.title, a.updated_at, a.archived_at";
const LATEST: &str = "JOIN project_artifact_revisions r ON r.sequence = (
    SELECT sequence FROM project_artifact_revisions
    WHERE project = a.project AND artifact = a.id
    ORDER BY at DESC, sequence DESC LIMIT 1
)";

fn entry(row: &Row<'_>) -> rusqlite::Result<ProjectArtifactEntry> {
    Ok(ProjectArtifactEntry {
        id: row.get(0)?,
        job: row.get(1)?,
        origin_key: row.get(2)?,
        kind: row.get(3)?,
        title: row.get(4)?,
        updated_at: row.get(5)?,
        archived_at: row.get(6)?,
    })
}

fn keeping<T>(result: rusqlite::Result<T>) -> Result<T, WriteError> {
    result.map_err(fault("keeping project artifacts")).map_err(WriteError::Database)
}

impl Store {
    pub fn import_project_artifact(&mut self, source: &ProjectArtifactSource<'_>) -> Result<String, WriteError> {
        keeping((|| {
            let transaction = self.conn.transaction()?;
            transaction.execute(
                "INSERT INTO project_artifacts (project, id, origin_job, origin_key, kind, title, updated_at)
                 VALUES (?1, lower(hex(randomblob(16))), ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (project, origin_job, origin_key) DO NOTHING",
                params![source.project, source.job, source.key, source.kind, source.title, source.at],
            )?;
            let id: String = transaction.query_row(
                "SELECT id FROM project_artifacts WHERE project = ?1 AND origin_job = ?2 AND origin_key = ?3",
                params![source.project, source.job, source.key],
                |row| row.get(0),
            )?;
            let added = transaction.execute(
                "INSERT INTO project_artifact_revisions (project, artifact, source_revision, at, title, words, payload)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT (project, artifact, source_revision) DO NOTHING",
                params![source.project, id, source.revision, source.at, source.title, source.text, source.payload],
            )?;
            if added != 0 {
                transaction.execute(
                    "UPDATE project_artifacts SET title = ?3, updated_at = ?4
                     WHERE project = ?1 AND id = ?2 AND updated_at <= ?4",
                    params![source.project, id, source.title, source.at],
                )?;
            }
            transaction.commit()?;
            Ok(id)
        })())
    }

    /// Return a stamp only when a Job has source changes that still need importing.
    pub fn project_artifact_source_stamp(&self, project: &str, job: &str) -> Result<Option<String>, WriteError> {
        keeping(self.conn.query_row(
            "WITH source(stamp) AS (
                SELECT json_array(
                    (SELECT max(seq) FROM ledger_attachment_versions WHERE holder_kind = 'session' AND holder_id = ?2),
                    (SELECT json_array(version, approved_at, recorded_at) FROM session_plan WHERE session_id = ?2),
                    (SELECT json_group_array(json_array(id, asked_at, answered_at, summary)) FROM quiz_rounds WHERE session_id = ?2),
                    (SELECT json_group_array(json_array(id, shown_at, read_at, live)) FROM job_graphs WHERE session_id = ?2),
                    (SELECT json_group_array(json_array(feed, latest)) FROM (
                        SELECT feed, max(n) AS latest FROM job_graph_rows WHERE session_id = ?2 GROUP BY feed
                    )),
                    (SELECT json_group_array(json_array(name, proposed_at)) FROM component_proposals WHERE session_id = ?2),
                    (SELECT json_group_array(json_array(id, removed_at)) FROM feature_pictures WHERE job = ?2),
                    (SELECT json_group_array(json_array(artifact, archived_at)) FROM artifact_archives WHERE session_id = ?2)
                )
            )
            SELECT stamp FROM source WHERE stamp IS NOT (
                SELECT source_stamp FROM project_artifact_imports WHERE project = ?1 AND origin_job = ?2
            )",
            params![project, job], |row| row.get(0),
        ).optional())
    }

    pub fn finish_project_artifact_import(&self, project: &str, job: &str, stamp: &str) -> Result<(), WriteError> {
        keeping(self.conn.execute(
            "INSERT INTO project_artifact_imports (project, origin_job, source_stamp) VALUES (?1, ?2, ?3)
             ON CONFLICT (project, origin_job) DO UPDATE SET source_stamp = excluded.source_stamp",
            params![project, job, stamp],
        )).map(|_| ())
    }

    pub fn project_artifact_id(&self, project: &str, job: &str, origin: &str) -> Result<Option<String>, WriteError> {
        keeping(self.conn.query_row(
            "SELECT id FROM project_artifacts WHERE project = ?1 AND origin_job = ?2 AND origin_key = ?3",
            params![project, job, origin],
            |row| row.get(0),
        ).optional())
    }

    pub fn project_artifact(&self, project: &str, id: &str) -> Result<Option<KeptProjectArtifact>, WriteError> {
        keeping(self.conn.query_row(
            &format!("SELECT {ENTRY}, r.sequence, r.payload FROM project_artifacts a {LATEST} WHERE a.project = ?1 AND a.id = ?2"),
            params![project, id],
            |row| Ok(KeptProjectArtifact { entry: entry(row)?, sequence: row.get(7)?, payload: row.get(8)? }),
        ).optional())
    }

    pub fn search_project_artifacts(
        &self,
        project: &str,
        words: &str,
        kind: Option<&str>,
        tags: &[String],
    ) -> Result<Vec<ProjectArtifactEntry>, WriteError> {
        keeping((|| {
            let words = serde_json::json!(words.split_whitespace().map(str::to_lowercase).collect::<Vec<_>>());
            let tags = serde_json::json!(tags);
            let mut statement = self.conn.prepare(&format!(
                "SELECT {ENTRY} FROM project_artifacts a {LATEST}
                 WHERE a.project = ?1 AND a.archived_at IS NULL AND (?2 IS NULL OR a.kind = ?2)
                   AND NOT EXISTS (SELECT 1 FROM json_each(?3) word
                       WHERE instr(lower(r.title || ' ' || r.words), word.value) = 0)
                   AND NOT EXISTS (SELECT 1 FROM json_each(?4) wanted WHERE wanted.value <> 'job:' || a.origin_job AND NOT EXISTS (
                       SELECT 1 FROM project_artifact_tags tag
                       WHERE tag.project = a.project AND tag.artifact = a.id AND tag.tag = wanted.value
                   ))
                 ORDER BY a.updated_at DESC, a.id"
            ))?;
            let rows = statement.query_map(params![project, kind, words.to_string(), tags.to_string()], entry)?;
            rows.collect()
        })())
    }

    pub fn add_project_artifact_tag(&self, project: &str, id: &str, tag: &str) -> Result<bool, WriteError> {
        keeping(self.conn.execute(
            "INSERT OR IGNORE INTO project_artifact_tags (project, artifact, tag)
             SELECT project, id, ?3 FROM project_artifacts WHERE project = ?1 AND id = ?2",
            params![project, id, tag],
        )).map(|changed| changed != 0)
    }

    pub fn project_artifact_tags(&self, project: &str, id: &str) -> Result<Vec<String>, WriteError> {
        keeping((|| {
            let mut query = self.conn.prepare(
                "SELECT tag FROM project_artifact_tags WHERE project = ?1 AND artifact = ?2 ORDER BY tag"
            )?;
            let rows = query.query_map(params![project, id], |row| row.get(0))?;
            rows.collect()
        })())
    }

    pub fn remove_project_artifact_tag(&mut self, project: &str, id: &str, tag: &str, at: i64) -> Result<bool, WriteError> {
        keeping((|| {
            let transaction = self.conn.transaction()?;
            let changed = transaction.execute(
                "DELETE FROM project_artifact_tags WHERE project = ?1 AND artifact = ?2 AND tag = ?3",
                params![project, id, tag],
            )?;
            if changed != 0 {
                transaction.execute(
                    "UPDATE project_artifacts SET reference_removed_at = ?3 WHERE project = ?1 AND id = ?2",
                    params![project, id, at],
                )?;
            }
            transaction.commit()?;
            Ok(changed != 0)
        })())
    }

    pub fn project_artifact_tree(&self, project: &str) -> Result<Vec<(String, Option<String>, i64)>, WriteError> {
        keeping((|| {
            let mut query = self.conn.prepare(
                "SELECT artifact, parent, position FROM project_artifact_tree WHERE project = ?1 ORDER BY parent, position, artifact"
            )?;
            let rows = query.query_map([project], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
            rows.collect()
        })())
    }

    /// Place or move a page at its requested sibling position. Reject a missing
    /// parent or a move beneath a descendant before changing the existing tree.
    pub fn place_project_artifact(
        &mut self, project: &str, id: &str, parent: Option<&str>, position: i64,
    ) -> Result<bool, WriteError> {
        keeping((|| {
            let transaction = self.conn.transaction()?;
            let valid: bool = transaction.query_row(
                "WITH RECURSIVE descendants(id) AS (
                     SELECT ?2 UNION ALL
                     SELECT t.artifact FROM project_artifact_tree t JOIN descendants d ON t.parent = d.id
                     WHERE t.project = ?1
                 )
                 SELECT EXISTS (SELECT 1 FROM project_artifacts WHERE project = ?1 AND id = ?2 AND kind = 'page' AND archived_at IS NULL)
                 AND (?3 IS NULL OR (
                     EXISTS (SELECT 1 FROM project_artifact_tree WHERE project = ?1 AND artifact = ?3)
                     AND NOT EXISTS (SELECT 1 FROM descendants WHERE id = ?3)
                 ))",
                params![project, id, parent],
                |row| row.get(0),
            )?;
            if !valid {
                return Ok(false);
            }
            transaction.execute(
                "UPDATE project_artifact_tree SET position = position - 1
                 WHERE project = ?1 AND parent IS (SELECT parent FROM project_artifact_tree WHERE project = ?1 AND artifact = ?2)
                 AND position > (SELECT position FROM project_artifact_tree WHERE project = ?1 AND artifact = ?2)",
                params![project, id],
            )?;
            let count: i64 = transaction.query_row(
                "SELECT count(*) FROM project_artifact_tree WHERE project = ?1 AND parent IS ?2 AND artifact <> ?3",
                params![project, parent, id], |row| row.get(0),
            )?;
            let position = position.clamp(0, count);
            transaction.execute(
                "UPDATE project_artifact_tree SET position = position + 1 WHERE project = ?1 AND parent IS ?2 AND artifact <> ?3 AND position >= ?4",
                params![project, parent, id, position],
            )?;
            transaction.execute(
                "INSERT INTO project_artifact_tree (project, artifact, parent, position) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (project, artifact) DO UPDATE SET parent = excluded.parent, position = excluded.position",
                params![project, id, parent, position],
            )?;
            transaction.commit()?;
            Ok(true)
        })())
    }

    /// Return a page and its descendants to the Inbox.
    pub fn remove_project_artifact_placement(&mut self, project: &str, id: &str, at: i64) -> Result<bool, WriteError> {
        keeping((|| {
            let transaction = self.conn.transaction()?;
            transaction.execute(
                "UPDATE project_artifact_tree SET position = position - 1
                 WHERE project = ?1 AND parent IS (SELECT parent FROM project_artifact_tree WHERE project = ?1 AND artifact = ?2)
                 AND position > (SELECT position FROM project_artifact_tree WHERE project = ?1 AND artifact = ?2)",
                params![project, id],
            )?;
            transaction.execute(
                "WITH RECURSIVE descendants(id) AS (
                     SELECT artifact FROM project_artifact_tree WHERE project = ?1 AND artifact = ?2
                     UNION ALL
                     SELECT t.artifact FROM project_artifact_tree t JOIN descendants d ON t.parent = d.id
                     WHERE t.project = ?1
                 )
                 UPDATE project_artifacts SET reference_removed_at = ?3 WHERE project = ?1 AND id IN descendants",
                params![project, id, at],
            )?;
            let changed = transaction.execute(
                "WITH RECURSIVE descendants(id) AS (
                     SELECT ?2 UNION ALL
                     SELECT t.artifact FROM project_artifact_tree t JOIN descendants d ON t.parent = d.id
                     WHERE t.project = ?1
                 )
                 DELETE FROM project_artifact_tree WHERE project = ?1 AND artifact IN descendants",
                params![project, id],
            )?;
            transaction.commit()?;
            Ok(changed != 0)
        })())
    }

    pub fn save_project_artifact_revision(
        &mut self, project: &str, id: &str, title: &str, words: &str, payload: &[u8], at: i64,
    ) -> Result<(), WriteError> {
        keeping((|| {
            let transaction = self.conn.transaction()?;
            let at: i64 = transaction.query_row(
                "UPDATE project_artifacts SET updated_at = max(updated_at, ?3), title = ?4
                 WHERE project = ?1 AND id = ?2 RETURNING updated_at",
                params![project, id, at, title], |row| row.get(0),
            )?;
            transaction.execute(
                "INSERT INTO project_artifact_revisions (project, artifact, at, title, words, payload)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![project, id, at, title, words, payload],
            )?;
            transaction.commit()
        })())
    }

    /// Keep one payload per old day and the latest payload for every artifact.
    /// The source markers stay so backfill never resurrects a thinned revision.
    pub fn thin_project_artifact_revisions(&self, before: i64) -> Result<usize, WriteError> {
        keeping(self.conn.execute(
            "WITH ordered AS (
                 SELECT sequence, at,
                     row_number() OVER (PARTITION BY project, artifact, at / 86400000 ORDER BY at DESC, sequence DESC) AS daily
                 FROM project_artifact_revisions
             )
             UPDATE project_artifact_revisions SET thinned = 1, words = '', payload = X''
             WHERE thinned = 0 AND sequence IN (SELECT sequence FROM ordered WHERE at < ?1 AND daily > 1)",
            [before],
        ))
    }

    /// Export a consistent SQLite snapshot of just the project artifact tables.
    /// The caller publishes the newly created file after this returns.
    pub fn backup_project_artifacts(&self, target: &Path) -> Result<(), WriteError> {
        keeping((|| {
            let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE;
            let mut backup = Connection::open_with_flags(target, flags)?;
            backup.execute("ATTACH DATABASE ?1 AS source", [&self.path])?;
            let transaction = backup.transaction()?;
            transaction.execute_batch(include_str!("../migrations/20261207T0200Z-project_artifacts.tables.sql"))?;
            transaction.execute_batch(include_str!("../migrations/20261207T0210Z-project_artifact_revisions.retention.sql"))?;
            for table in ["project_artifacts", "project_artifact_revisions", "project_artifact_tags", "project_artifact_tree", "project_artifact_imports"] {
                transaction.execute(&format!("INSERT INTO main.{table} SELECT * FROM source.{table}"), [])?;
            }
            transaction.commit()
        })())
    }

    pub fn archive_project_artifact(&self, project: &str, artifact: &str, at: i64) -> Result<bool, WriteError> {
        keeping(self.conn.execute(
            "UPDATE project_artifacts SET archived_at = ?3 WHERE project = ?1 AND id = ?2",
            params![project, artifact, at],
        )).map(|changed| changed != 0)
    }

    pub fn restore_project_artifact(&self, project: &str, artifact: &str, at: i64) -> Result<bool, WriteError> {
        keeping(self.conn.execute(
            "UPDATE project_artifacts SET archived_at = NULL, reference_removed_at = ?3
             WHERE project = ?1 AND id = ?2 AND archived_at IS NOT NULL",
            params![project, artifact, at],
        )).map(|changed| changed != 0)
    }

    pub fn restore_project_artifact_by_origin(&self, job: &str, origin: &str, at: i64) -> Result<(), WriteError> {
        keeping(self.conn.execute(
            "UPDATE project_artifacts SET archived_at = NULL, reference_removed_at = ?3 WHERE origin_job = ?1 AND origin_key = ?2",
            params![job, origin, at],
        )).map(|_| ())
    }

    pub fn archive_unreferenced_project_artifacts(&self, before: i64, now: i64) -> Result<usize, WriteError> {
        keeping(self.conn.execute(
            "UPDATE project_artifacts AS a SET archived_at = ?2 WHERE archived_at IS NULL
             AND max(updated_at, coalesce(reference_removed_at, 0),
                 coalesce((SELECT unixepoch(ended_at) * 1000 FROM sessions WHERE id = a.origin_job), 0)) < ?1
             AND NOT EXISTS (SELECT 1 FROM sessions WHERE id = a.origin_job AND state = 'live')
             AND NOT EXISTS (SELECT 1 FROM project_artifact_tags t WHERE t.project = a.project AND t.artifact = a.id)
             AND NOT EXISTS (SELECT 1 FROM project_artifact_tree t WHERE t.project = a.project AND t.artifact = a.id)",
            params![before, now],
        ))
    }
}

#[cfg(test)]
#[path = "project_artifact_tests.rs"]
mod tests;
