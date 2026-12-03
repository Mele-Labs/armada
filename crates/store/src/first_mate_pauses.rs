//! The pauses a project's first mate asked for, each with the pause marker it set once the Job's turn ended. **Its
//! Resume lifts only a pause still marked here**: one the person made needs his. `docs/concepts/session/pausing-a-job.md`.

use rusqlite::{params, OptionalExtension};

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One Job's pause, as the first mate asked for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptFirstMatePause {
    pub session_id: String,
    pub asked_at: String,
    /// The pause marker Fleet set when the turn ended and it paused the Job. None while the pause waits for that.
    pub paused_at: Option<String>,
}

fn kept(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptFirstMatePause> {
    Ok(KeptFirstMatePause { session_id: row.get(0)?, asked_at: row.get(1)?, paused_at: row.get(2)? })
}

impl Store {
    /// Keep the first mate's pause of a Job, replacing the one it had.
    pub fn keep_first_mate_pause(&mut self, pause: &KeptFirstMatePause) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO first_mate_pauses (session_id, asked_at, paused_at) VALUES (?1, ?2, ?3)",
                params![pause.session_id, pause.asked_at, pause.paused_at],
            )
            .map(|_| ())
            .map_err(fault("keeping a first mate's pause"))
            .map_err(WriteError::Database)
    }

    /// The first mate's pause of a Job, where it asked for one.
    pub fn first_mate_pause(&self, session_id: &str) -> Result<Option<KeptFirstMatePause>, WriteError> {
        self.conn
            .query_row("SELECT session_id, asked_at, paused_at FROM first_mate_pauses WHERE session_id = ?1", [session_id], kept)
            .optional()
            .map_err(fault("reading a first mate's pause"))
            .map_err(WriteError::Database)
    }

    /// Drop the first mate's pause of a Job. Whether it had one.
    pub fn drop_first_mate_pause(&mut self, session_id: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("DELETE FROM first_mate_pauses WHERE session_id = ?1", [session_id])
            .map(|dropped| dropped > 0)
            .map_err(fault("dropping a first mate's pause"))
            .map_err(WriteError::Database)
    }
}
