//! How many Jobs run at once below a Job that started Jobs, where that Job set its own number.
//! `docs/concepts/session/a-job-that-started-jobs.md`, *Places*. **A row is absent for a Job that never
//! did**, and Fleet reads the machine's setting then.

use rusqlite::{params, OptionalExtension};

use crate::error::{fault, WriteError};
use crate::open::Store;

impl Store {
    /// The number `session_id` set for the Jobs below it, if it did.
    pub fn started_places(&self, session_id: &str) -> Result<Option<u8>, WriteError> {
        self.conn
            .query_row("SELECT places FROM started_places WHERE session_id = ?1", [session_id], |row| row.get::<_, i64>(0))
            .optional()
            .map(|places| places.map(|one| one.clamp(0, i64::from(u8::MAX)) as u8))
            .map_err(fault("reading the places of a job"))
            .map_err(WriteError::Database)
    }

    /// Keep `places` as the number `session_id` lets run at once below it.
    pub fn keep_started_places(&mut self, session_id: &str, places: u8, at: &str) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO started_places (session_id, places, set_at) VALUES (?1, ?2, ?3)",
                params![session_id, i64::from(places), at],
            )
            .map(|_| ())
            .map_err(fault("keeping the places of a job"))
            .map_err(WriteError::Database)
    }
}
