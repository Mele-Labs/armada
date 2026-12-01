//! The Jobs a Job started that no place was free for, and that wait on no other Job.
//! `docs/concepts/session/a-job-that-started-jobs.md`, *The queue*. **A row is the brief a Job is sent
//! when it begins**, and it goes when Fleet claims it, so a Job begins once.

use rusqlite::{params, OptionalExtension};

use crate::error::{fault, WriteError};
use crate::open::Store;

impl Store {
    /// Keep `session_id` queued for a place, to begin with `brief`.
    pub fn keep_started_queued(&mut self, session_id: &str, brief: &str, at: &str) -> Result<(), WriteError> {
        self.conn
            .execute("INSERT OR REPLACE INTO started_queue (session_id, brief, queued_at) VALUES (?1, ?2, ?3)", params![session_id, brief, at])
            .map(|_| ())
            .map_err(fault("keeping a job queued for a place"))
            .map_err(WriteError::Database)
    }

    /// The brief `session_id` begins with, where it is queued for a place.
    pub fn started_queued(&self, session_id: &str) -> Result<Option<String>, WriteError> {
        self.conn
            .query_row("SELECT brief FROM started_queue WHERE session_id = ?1", [session_id], |row| row.get::<_, String>(0))
            .optional()
            .map_err(fault("reading a job queued for a place"))
            .map_err(WriteError::Database)
    }

    /// Take `session_id` off the queue. **`true` only for the call that did it**, so two readers cannot begin one Job.
    pub fn claim_started_queued(&mut self, session_id: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("DELETE FROM started_queue WHERE session_id = ?1", [session_id])
            .map(|changed| changed == 1)
            .map_err(fault("taking a job off the queue for a place"))
            .map_err(WriteError::Database)
    }
}
