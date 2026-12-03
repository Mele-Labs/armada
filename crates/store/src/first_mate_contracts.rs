//! Each project's first mate contract, kept whole as the wire spells it, with whether it is on beside it so the projects
//! whose first mate runs are read without taking a contract apart. **Only the person's route writes one**
//! (`save_first_mate`). `.armada/documents/first-mate.html`, *Its contract and how it learns*.

use rusqlite::{params, OptionalExtension};

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One project's contract.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptFirstMate {
    pub project: String,
    /// Whether the project's first mate runs.
    pub on: bool,
    /// The contract whole, as `ipc::FirstMateContract` encodes it.
    pub contract: String,
    pub saved_at: String,
}

const COLUMNS: &str = "project, switched_on, contract, saved_at";

fn kept(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptFirstMate> {
    Ok(KeptFirstMate { project: row.get(0)?, on: row.get::<_, i64>(1)? != 0, contract: row.get(2)?, saved_at: row.get(3)? })
}

impl Store {
    /// Keep a project's contract, replacing the one it had.
    pub fn keep_first_mate(&mut self, kept: &KeptFirstMate) -> Result<(), WriteError> {
        self.conn
            .execute(
                &format!("INSERT OR REPLACE INTO first_mate_contracts ({COLUMNS}) VALUES (?1, ?2, ?3, ?4)"),
                params![kept.project, i64::from(kept.on), kept.contract, kept.saved_at],
            )
            .map(|_| ())
            .map_err(fault("keeping a first mate's contract"))
            .map_err(WriteError::Database)
    }

    /// The project's contract, where one was saved.
    pub fn first_mate(&self, project: &str) -> Result<Option<KeptFirstMate>, WriteError> {
        self.conn
            .query_row(&format!("SELECT {COLUMNS} FROM first_mate_contracts WHERE project = ?1"), [project], kept)
            .optional()
            .map_err(fault("reading a first mate's contract"))
            .map_err(WriteError::Database)
    }

    /// The projects whose first mate is on, by id.
    pub fn first_mates_on(&self) -> Result<Vec<String>, WriteError> {
        let doing = "listing the first mates that are on";
        let mut statement = self
            .conn
            .prepare("SELECT project FROM first_mate_contracts WHERE switched_on = 1 ORDER BY project")
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement.query_map([], |row| row.get(0)).map_err(fault(doing)).map_err(WriteError::Database)?;
        rows.collect::<Result<_, _>>().map_err(fault(doing)).map_err(WriteError::Database)
    }
}
