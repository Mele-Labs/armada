//! The examples a project's first mate wrote under the lines of what it brings the person. Its reading of his lines, kept
//! apart from his contract.

use rusqlite::params;

use crate::error::{fault, WriteError};
use crate::open::Store;

/// The two examples under one line of one project's contract.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptBringsExample {
    pub project: String,
    pub line: String,
    pub would_bring: String,
    pub would_not: String,
    pub written_at: String,
}

fn kept(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptBringsExample> {
    Ok(KeptBringsExample { project: row.get(0)?, line: row.get(1)?, would_bring: row.get(2)?, would_not: row.get(3)?, written_at: row.get(4)? })
}

impl Store {
    /// Keep the examples under a line, replacing the ones it had.
    pub fn keep_brings_example(&mut self, example: &KeptBringsExample) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO first_mate_brings_examples (project, line, would_bring, would_not, written_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![example.project, example.line, example.would_bring, example.would_not, example.written_at],
            )
            .map(|_| ())
            .map_err(fault("keeping a first mate's brings example"))
            .map_err(WriteError::Database)
    }

    /// Every example kept for `project`, the oldest first.
    pub fn brings_examples(&self, project: &str) -> Result<Vec<KeptBringsExample>, WriteError> {
        let doing = "reading a first mate's brings examples";
        let mut statement = self
            .conn
            .prepare("SELECT project, line, would_bring, would_not, written_at FROM first_mate_brings_examples WHERE project = ?1 ORDER BY written_at, line")
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement.query_map([project], kept).map_err(fault(doing)).map_err(WriteError::Database)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(fault(doing)).map_err(WriteError::Database)
    }
}
