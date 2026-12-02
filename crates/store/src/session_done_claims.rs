//! What Fleet keeps of a Job's done claim beside `session_done`'s instant and summary: where the retro the
//! claim started stands, and that the person answered Yes while a pull request was still open.
//! `docs/concepts/session/waiting-on-the-person.md`.
//!
//! **Each write names the claim by its instant**, so a retro that finishes after the claim was taken back,
//! and another made, marks nothing of the new one.

use rusqlite::{params, OptionalExtension, Row};

use crate::error::{fault, WriteError};
use crate::open::Store;

/// A done claim that stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptDoneClaim {
    pub session_id: String,
    pub since: String,
    /// `pending`, `written` or `failed`. `None` on a claim kept before a claim asked for a retro.
    pub retro: Option<String>,
    /// When the person answered Yes while a pull request was open. RFC3339.
    pub ending: Option<String>,
}

fn claim_of(row: &Row) -> rusqlite::Result<KeptDoneClaim> {
    Ok(KeptDoneClaim { session_id: row.get(0)?, since: row.get(1)?, retro: row.get(2)?, ending: row.get(3)? })
}

impl Store {
    /// The Job's done claim, while it stands.
    pub fn done_claim(&self, session_id: &str) -> Result<Option<KeptDoneClaim>, WriteError> {
        self.conn
            .query_row("SELECT session_id, since, retro, ending FROM session_done WHERE session_id = ?1", [session_id], claim_of)
            .optional()
            .map_err(fault("reading a job's done claim"))
            .map_err(WriteError::Database)
    }

    /// Every done claim that stands, for the sweep a Fleet starting again makes.
    pub fn done_claims(&self) -> Result<Vec<KeptDoneClaim>, WriteError> {
        let doing = "reading the done claims that stand";
        let mut statement = self
            .conn
            .prepare("SELECT session_id, since, retro, ending FROM session_done ORDER BY since")
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement.query_map([], claim_of).map_err(fault(doing)).map_err(WriteError::Database)?;
        rows.collect::<Result<_, _>>().map_err(fault(doing)).map_err(WriteError::Database)
    }

    /// Keep where the retro of the claim made at `since` stands. Whether that claim still stood to keep it on.
    pub fn keep_done_retro(&mut self, session_id: &str, since: &str, retro: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE session_done SET retro = ?3 WHERE session_id = ?1 AND since = ?2", params![session_id, since, retro])
            .map(|kept| kept > 0)
            .map_err(fault("keeping where a done claim's retro stands"))
            .map_err(WriteError::Database)
    }

    /// Keep that the person answered Yes to the claim made at `since`, at `at`, while a pull request was open.
    /// Whether that claim still stood to keep it on.
    pub fn keep_done_ending(&mut self, session_id: &str, since: &str, at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE session_done SET ending = ?3 WHERE session_id = ?1 AND since = ?2", params![session_id, since, at])
            .map(|kept| kept > 0)
            .map_err(fault("keeping that a job ends when its pull request merges"))
            .map_err(WriteError::Database)
    }
}
