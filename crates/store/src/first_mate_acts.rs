//! The acts a project's first mate made through Fleet's door, each kept as it was made. The first mate reads them for a
//! catch-up or a retro, and he undoes one by its id. `.armada/documents/first-mate.html`, *The record*.

use rusqlite::{params, OptionalExtension};

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One act of a project's first mate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptFirstMateAct {
    pub id: String,
    pub project: String,
    pub at: String,
    /// The operation it called, such as `pause_session`.
    pub operation: String,
    /// The Job it named, where it named one.
    pub job: Option<String>,
    /// What it said or asked.
    pub words: String,
    /// `done`, or `refused` where Fleet or the project's gate would not do it.
    pub outcome: String,
    /// Why it was refused.
    pub why: Option<String>,
    /// What Fleet keeps to reverse it, or the kind of act it was.
    pub detail: Option<String>,
    /// The held start a `settle_start` settled, by id, which its Undo holds again.
    pub start: Option<String>,
    /// When he undid it, none until then.
    pub undone_at: Option<String>,
}

const COLUMNS: &str = "id, project, at, operation, job, words, outcome, why, detail, undone_at, start";

fn kept(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptFirstMateAct> {
    Ok(KeptFirstMateAct {
        id: row.get(0)?,
        project: row.get(1)?,
        at: row.get(2)?,
        operation: row.get(3)?,
        job: row.get(4)?,
        words: row.get(5)?,
        outcome: row.get(6)?,
        why: row.get(7)?,
        detail: row.get(8)?,
        undone_at: row.get(9)?,
        start: row.get(10)?,
    })
}

impl Store {
    /// Keep an act of the first mate, replacing the one of its id.
    pub fn keep_first_mate_act(&mut self, act: &KeptFirstMateAct) -> Result<(), WriteError> {
        self.conn
            .execute(
                &format!("INSERT OR REPLACE INTO first_mate_acts ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)"),
                params![act.id, act.project, act.at, act.operation, act.job, act.words, act.outcome, act.why, act.detail, act.undone_at, act.start],
            )
            .map(|_| ())
            .map_err(fault("keeping an act of a first mate"))
            .map_err(WriteError::Database)
    }

    /// The acts of `project`'s first mate, the oldest first: those made after `since` (RFC 3339) where it is given.
    pub fn first_mate_acts(&self, project: &str, since: Option<&str>) -> Result<Vec<KeptFirstMateAct>, WriteError> {
        let doing = "reading the acts of a first mate";
        let mut statement = self
            .conn
            .prepare(&format!("SELECT {COLUMNS} FROM first_mate_acts WHERE project = ?1 AND (?2 IS NULL OR at > ?2) ORDER BY at, rowid"))
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement.query_map(params![project, since], kept).map_err(fault(doing)).map_err(WriteError::Database)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(fault(doing)).map_err(WriteError::Database)
    }

    /// One act of the first mate, by its id.
    pub fn first_mate_act(&self, id: &str) -> Result<Option<KeptFirstMateAct>, WriteError> {
        self.conn
            .query_row(&format!("SELECT {COLUMNS} FROM first_mate_acts WHERE id = ?1"), [id], kept)
            .optional()
            .map_err(fault("reading an act of a first mate"))
            .map_err(WriteError::Database)
    }

    /// Mark an act undone at `at`. Whether there was one to mark.
    pub fn first_mate_act_undone(&mut self, id: &str, at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE first_mate_acts SET undone_at = ?2 WHERE id = ?1", params![id, at])
            .map(|marked| marked > 0)
            .map_err(fault("marking an act of a first mate undone"))
            .map_err(WriteError::Database)
    }
}
