//! The starts a Job asked for that wait on its project's first mate. The first mate settles each; one it leaves past the
//! hold, or queues and then stops running, starts as it would have with no first mate.

use rusqlite::params;

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One held start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptFirstMateStart {
    pub id: String,
    pub project: String,
    /// The Job that asked for it.
    pub job: String,
    pub title: String,
    pub message: String,
    /// The start whole as the Job asked it, as JSON.
    pub start: String,
    pub held_at: String,
    /// `held`, `queued`, `settled` or `lapsed`.
    pub state: String,
    /// How the first mate settled it, as JSON.
    pub outcome: Option<String>,
    pub settled_at: Option<String>,
}

const COLUMNS: &str = "id, project, job, title, message, start, held_at, state, outcome, settled_at";

/// The states a start is still open in, which a settle or a lapse moves it from.
const OPEN: &str = "state IN ('held', 'queued')";

fn kept(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptFirstMateStart> {
    Ok(KeptFirstMateStart {
        id: row.get(0)?,
        project: row.get(1)?,
        job: row.get(2)?,
        title: row.get(3)?,
        message: row.get(4)?,
        start: row.get(5)?,
        held_at: row.get(6)?,
        state: row.get(7)?,
        outcome: row.get(8)?,
        settled_at: row.get(9)?,
    })
}

impl Store {
    /// Keep a held start, replacing the one of its id.
    pub fn keep_first_mate_start(&mut self, start: &KeptFirstMateStart) -> Result<(), WriteError> {
        self.conn
            .execute(
                &format!("INSERT OR REPLACE INTO first_mate_starts ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"),
                params![
                    start.id,
                    start.project,
                    start.job,
                    start.title,
                    start.message,
                    start.start,
                    start.held_at,
                    start.state,
                    start.outcome,
                    start.settled_at
                ],
            )
            .map(|_| ())
            .map_err(fault("keeping a start held for a first mate"))
            .map_err(WriteError::Database)
    }

    /// `project`'s starts, the oldest first.
    pub fn first_mate_starts_of(&self, project: &str) -> Result<Vec<KeptFirstMateStart>, WriteError> {
        self.starts_where("WHERE project = ?1", params![project], "reading a first mate's starts")
    }

    /// The start `id`, where one is kept.
    pub fn first_mate_start(&self, id: &str) -> Result<Option<KeptFirstMateStart>, WriteError> {
        Ok(self.starts_where("WHERE id = ?1", params![id], "reading a start held for a first mate")?.into_iter().next())
    }

    /// Every project's starts still held or queued, the oldest first.
    pub fn first_mate_starts_open(&self) -> Result<Vec<KeptFirstMateStart>, WriteError> {
        self.starts_where(&format!("WHERE {OPEN}"), params![], "reading the starts held for first mates")
    }

    fn starts_where(&self, clause: &str, args: &[&dyn rusqlite::ToSql], doing: &'static str) -> Result<Vec<KeptFirstMateStart>, WriteError> {
        let mut statement = self
            .conn
            .prepare(&format!("SELECT {COLUMNS} FROM first_mate_starts {clause} ORDER BY held_at, id"))
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement.query_map(args, kept).map_err(fault(doing)).map_err(WriteError::Database)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(fault(doing)).map_err(WriteError::Database)
    }

    /// Move the start `id` from held or queued to `state`, with how it was settled where it was. **Whether it moved**: one
    /// settled or lapsed already is left as it is, so two settles never both land.
    pub fn move_first_mate_start(&mut self, id: &str, state: &str, outcome: Option<&str>, at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute(
                &format!("UPDATE first_mate_starts SET state = ?2, outcome = COALESCE(?3, outcome), settled_at = ?4 WHERE id = ?1 AND {OPEN}"),
                params![id, state, outcome, at],
            )
            .map(|moved| moved > 0)
            .map_err(fault("settling a start held for a first mate"))
            .map_err(WriteError::Database)
    }

    /// Move the start `id` back to held, its outcome cleared and held again from `at`, where it is still in `state` with
    /// `outcome`, as his Undo of a settle does. **Whether it moved**: one the first mate settled again since, or that
    /// lapsed, is left as it is.
    pub fn reopen_first_mate_start(&mut self, id: &str, state: &str, outcome: Option<&str>, at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute(
                "UPDATE first_mate_starts SET state = 'held', outcome = NULL, settled_at = NULL, held_at = ?4 WHERE id = ?1 AND state = ?2 AND outcome IS ?3",
                params![id, state, outcome, at],
            )
            .map(|moved| moved > 0)
            .map_err(fault("holding a start for a first mate again"))
            .map_err(WriteError::Database)
    }
}
