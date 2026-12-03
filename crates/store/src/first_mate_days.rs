//! What a project's first mate's day holds: the marks of what Fleet did for it today, so each is done once a day, and
//! what it has spent, which its daily token cap is read against.

use rusqlite::{params, OptionalExtension};

use crate::error::{fault, WriteError};
use crate::open::Store;

impl Store {
    /// The local day, `YYYY-MM-DD`, that `kind` was last done for `project`, where it ever was.
    pub fn first_mate_day_marked(&self, project: &str, kind: &str) -> Result<Option<String>, WriteError> {
        self.conn
            .query_row("SELECT day FROM first_mate_day_marks WHERE project = ?1 AND kind = ?2", params![project, kind], |row| row.get(0))
            .optional()
            .map_err(fault("reading a first mate's day mark"))
            .map_err(WriteError::Database)
    }

    /// Mark `kind` done for `project` on `day`, replacing the day it was marked for.
    pub fn mark_first_mate_day(&mut self, project: &str, kind: &str, day: &str) -> Result<(), WriteError> {
        self.conn
            .execute("INSERT OR REPLACE INTO first_mate_day_marks (project, kind, day) VALUES (?1, ?2, ?3)", params![project, kind, day])
            .map(|_| ())
            .map_err(fault("marking a first mate's day"))
            .map_err(WriteError::Database)
    }

    /// The tokens `project`'s first mate sessions spent in turns from `since` (UTC RFC 3339) on: **input, cache writes and
    /// output**. A cache read is left out, since it only reads again a context already paid for and every turn has one.
    /// Every session the project's first mate has been, so a hand on at the context limit does not start the sum again.
    pub fn first_mate_tokens_since(&self, project: &str, since: &str) -> Result<u64, WriteError> {
        let spent: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(u.input_tokens + u.cache_creation_tokens + u.output_tokens), 0)
                   FROM session_turn_usage u JOIN hosted_sessions h ON h.session_id = u.session_id
                  WHERE h.operator = 1 AND h.project = ?1 AND u.at >= ?2",
                params![project, since],
                |row| row.get(0),
            )
            .map_err(fault("reading what a first mate spent"))
            .map_err(WriteError::Database)?;
        Ok(u64::try_from(spent).unwrap_or(0))
    }
}
