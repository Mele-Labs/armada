//! The turn a hosted Job has open, one row a Job, so a Fleet that comes back finds the turn a dead
//! process cut off. `docs/concepts/session/a-job-fleet-hosts.md`, *What a restart does to a job*.

use rusqlite::{params, OptionalExtension};

use crate::error::{fault, WriteError};
use crate::open::Store;

/// A turn open when it was last heard of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptOpenTurn {
    pub session_id: String,
    /// When the turn was first heard to begin. RFC3339.
    pub since: String,
    /// When the process was found dead with the turn open. RFC3339.
    pub ended_at: Option<String>,
    /// How many times Fleet started the process again for this turn.
    pub started_again: u32,
    /// When Fleet started it again, oldest first. RFC3339.
    pub restarts: Vec<String>,
    /// When Fleet stopped starting it again, its chain of restarts spent. RFC3339.
    pub stopped_at: Option<String>,
}

const COLUMNS: &str = "session_id, since, ended_at, started_again, restarts, stopped_at";

fn kept(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptOpenTurn> {
    let restarts: String = row.get(4)?;
    Ok(KeptOpenTurn {
        session_id: row.get(0)?,
        since: row.get(1)?,
        ended_at: row.get(2)?,
        started_again: row.get(3)?,
        restarts: restarts.split_whitespace().map(str::to_string).collect(),
        stopped_at: row.get(5)?,
    })
}

impl Store {
    /// The turn this Job has open, if it has one.
    pub fn open_turn(&self, session_id: &str) -> Result<Option<KeptOpenTurn>, WriteError> {
        self.conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM session_open_turn WHERE session_id = ?1"),
                [session_id],
                kept,
            )
            .optional()
            .map_err(fault("reading a job's open turn"))
            .map_err(WriteError::Database)
    }

    /// Every Job with a turn open, oldest first.
    pub fn open_turns(&self) -> Result<Vec<KeptOpenTurn>, WriteError> {
        let doing = "listing the jobs with a turn open";
        let mut statement = self
            .conn
            .prepare(&format!("SELECT {COLUMNS} FROM session_open_turn ORDER BY since, session_id"))
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement
            .query_map([], kept)
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        rows.collect::<Result<_, _>>()
            .map_err(fault(doing))
            .map_err(WriteError::Database)
    }

    /// A turn began at `at`. One already open keeps its `since` and its count, and is no longer
    /// ended: the process speaking is what lets a dead one's row go. One Fleet had stopped starting
    /// was started by the person, so its chain of restarts begins again.
    pub fn turn_opened(&mut self, session_id: &str, at: &str) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT INTO session_open_turn (session_id, since) VALUES (?1, ?2) \
                 ON CONFLICT (session_id) DO UPDATE SET ended_at = NULL, stopped_at = NULL, \
                 started_again = CASE WHEN stopped_at IS NULL THEN started_again ELSE 0 END, \
                 restarts = CASE WHEN stopped_at IS NULL THEN restarts ELSE '' END",
                params![session_id, at],
            )
            .map(|_| ())
            .map_err(fault("keeping a job's turn open"))
            .map_err(WriteError::Database)
    }

    /// The turn stopped counting as open without a death. Whether there was one.
    pub fn turn_closed(&mut self, session_id: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("DELETE FROM session_open_turn WHERE session_id = ?1", [session_id])
            .map(|gone| gone > 0)
            .map_err(fault("closing a job's open turn"))
            .map_err(WriteError::Database)
    }

    /// The process was found dead with the turn open, at `at`. The turn as it now stands, with the
    /// restarts it has had.
    pub fn turn_ended_dead(&mut self, session_id: &str, at: &str) -> Result<KeptOpenTurn, WriteError> {
        let doing = "keeping that a job's process ended in a turn";
        self.conn
            .query_row(
                &format!(
                    "INSERT INTO session_open_turn (session_id, since, ended_at) VALUES (?1, ?2, ?2) \
                     ON CONFLICT (session_id) DO UPDATE SET ended_at = ?2 \
                     RETURNING {COLUMNS}"
                ),
                params![session_id, at],
                kept,
            )
            .map_err(fault(doing))
            .map_err(WriteError::Database)
    }

    /// Fleet started the process again for this turn, at `at`.
    pub fn turn_started_again(&mut self, session_id: &str, at: &str) -> Result<(), WriteError> {
        self.conn
            .execute(
                "UPDATE session_open_turn SET started_again = started_again + 1, \
                 restarts = ltrim(restarts || ' ' || ?2) WHERE session_id = ?1",
                params![session_id, at],
            )
            .map(|_| ())
            .map_err(fault("counting a job's start again"))
            .map_err(WriteError::Database)
    }

    /// Fleet stopped starting the process again for this turn, at `at`.
    pub fn turn_stopped(&mut self, session_id: &str, at: &str) -> Result<(), WriteError> {
        self.conn
            .execute(
                "UPDATE session_open_turn SET stopped_at = ?2 WHERE session_id = ?1",
                params![session_id, at],
            )
            .map(|_| ())
            .map_err(fault("keeping that fleet stopped starting a job"))
            .map_err(WriteError::Database)
    }
}
