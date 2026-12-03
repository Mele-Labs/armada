//! The errands handed to a project's first mate, kept so a restart or a hand on loses none.

use rusqlite::{params, OptionalExtension};

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One errand of one project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptErrand {
    pub id: String,
    pub project: String,
    pub words: String,
    pub until: Option<String>,
    pub every: Option<String>,
    /// `open` or `ended`.
    pub state: String,
    pub set_at: String,
    pub ended_at: Option<String>,
    pub ended_why: Option<String>,
}

const COLUMNS: &str = "id, project, words, until, every, state, set_at, ended_at, ended_why";

fn kept(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptErrand> {
    Ok(KeptErrand {
        id: row.get(0)?,
        project: row.get(1)?,
        words: row.get(2)?,
        until: row.get(3)?,
        every: row.get(4)?,
        state: row.get(5)?,
        set_at: row.get(6)?,
        ended_at: row.get(7)?,
        ended_why: row.get(8)?,
    })
}

impl Store {
    /// Keep an errand, replacing the one of its id.
    pub fn keep_errand(&mut self, errand: &KeptErrand) -> Result<(), WriteError> {
        self.conn
            .execute(
                &format!("INSERT OR REPLACE INTO first_mate_errands ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"),
                params![errand.id, errand.project, errand.words, errand.until, errand.every, errand.state, errand.set_at, errand.ended_at, errand.ended_why],
            )
            .map(|_| ())
            .map_err(fault("keeping a first mate's errand"))
            .map_err(WriteError::Database)
    }

    /// The errand `id` of `project`, where it keeps one: an errand of another project is not found.
    pub fn errand(&self, project: &str, id: &str) -> Result<Option<KeptErrand>, WriteError> {
        self.conn
            .query_row(&format!("SELECT {COLUMNS} FROM first_mate_errands WHERE project = ?1 AND id = ?2"), params![project, id], kept)
            .optional()
            .map_err(fault("reading a first mate's errand"))
            .map_err(WriteError::Database)
    }

    /// The errands of `project`: the open ones first, oldest first, then the ended ones, the newest ended first.
    pub fn errands(&self, project: &str) -> Result<Vec<KeptErrand>, WriteError> {
        let doing = "reading a first mate's errands";
        let mut statement = self
            .conn
            .prepare(&format!(
                "SELECT {COLUMNS} FROM first_mate_errands WHERE project = ?1 \
                 ORDER BY state = 'ended', CASE WHEN state = 'open' THEN set_at END ASC, CASE WHEN state = 'ended' THEN ended_at END DESC, \
                 CASE WHEN state = 'open' THEN rowid END ASC, CASE WHEN state = 'ended' THEN rowid END DESC"
            ))
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement.query_map([project], kept).map_err(fault(doing)).map_err(WriteError::Database)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(fault(doing)).map_err(WriteError::Database)
    }

    /// End the open errand `id` of `project`. Whether it ended one: an ended errand, or one of another project, is left as it is.
    pub fn end_errand(&mut self, project: &str, id: &str, ended_at: &str, why: &str) -> Result<bool, WriteError> {
        self.conn
            .execute(
                "UPDATE first_mate_errands SET state = 'ended', ended_at = ?3, ended_why = ?4 WHERE project = ?1 AND id = ?2 AND state = 'open'",
                params![project, id, ended_at, why],
            )
            .map(|changed| changed > 0)
            .map_err(fault("ending a first mate's errand"))
            .map_err(WriteError::Database)
    }
}
