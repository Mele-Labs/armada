//! The follow-ups a Session's agent keeps for itself, from the close of its replies.
//!
//! **One row a sentence.** The same sentence said again is not kept twice, and a settled one is not
//! kept again by a reply read a second time. A row is open until it is settled, and a settled row
//! stays: it is what holds the sentence off.

use rusqlite::{params, OptionalExtension};

use crate::error::{fault, WriteError};
use crate::open::Store;

/// A follow-up that is still open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptLater {
    /// `later-<n>`, which the Session's agent names to settle it.
    pub id: String,
    pub sentence: String,
    /// When the reply that said it ended. RFC3339.
    pub said_at: String,
    /// He confirmed the sentence as deferred (`later_confirmed`).
    pub confirmed: bool,
}

/// A follow-up a Job handed to the Operator, waiting to be linked or filed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptHanded {
    pub session_id: String,
    /// `later-<n>`.
    pub id: String,
    pub sentence: String,
}

/// A follow-up as a retro reads it, open or settled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptLaterSaid {
    /// Its `<n>` in `later-<n>`.
    pub n: i64,
    pub sentence: String,
    pub said_at: String,
    /// `done`, `filed`, `dropped` or `handed`; `None` while it is open.
    pub how: Option<String>,
}

fn id_of(n: i64) -> String {
    format!("later-{n}")
}

impl Store {
    /// Keep `sentence`, said when a reply ended at `said_at`. Whether it was new.
    pub fn keep_later(&mut self, session_id: &str, sentence: &str, said_at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute(
                "INSERT OR IGNORE INTO session_later (session_id, n, sentence, said_at)
                 VALUES (?1, (SELECT COALESCE(MAX(n), 0) + 1 FROM session_later WHERE session_id = ?1), ?2, ?3)",
                params![session_id, sentence, said_at],
            )
            .map(|kept| kept > 0)
            .map_err(fault("keeping a follow-up a job keeps for itself"))
            .map_err(WriteError::Database)
    }

    /// The open follow-ups of `session_id`, oldest first.
    pub fn later_of(&self, session_id: &str) -> Result<Vec<KeptLater>, WriteError> {
        let mut statement = self
            .conn
            .prepare("SELECT n, sentence, said_at, EXISTS (SELECT 1 FROM later_confirmed WHERE later_confirmed.sentence = session_later.sentence)
                 FROM session_later WHERE session_id = ?1 AND how IS NULL ORDER BY n")
            .map_err(fault("reading the follow-ups a job keeps for itself"))
            .map_err(WriteError::Database)?;
        let rows = statement
            .query_map([session_id], |row| Ok(KeptLater { id: id_of(row.get(0)?), sentence: row.get(1)?, said_at: row.get(2)?, confirmed: row.get(3)? }))
            .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
            .map_err(fault("reading the follow-ups a job keeps for itself"))
            .map_err(WriteError::Database)?;
        Ok(rows)
    }

    /// Every follow-up of `session_id`, open or settled, oldest first.
    pub fn laters_said(&self, session_id: &str) -> Result<Vec<KeptLaterSaid>, WriteError> {
        let doing = "reading every follow-up a job kept";
        let mut statement = self
            .conn
            .prepare("SELECT n, sentence, said_at, how FROM session_later WHERE session_id = ?1 ORDER BY n")
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement
            .query_map([session_id], |row| Ok(KeptLaterSaid { n: row.get(0)?, sentence: row.get(1)?, said_at: row.get(2)?, how: row.get(3)? }))
            .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        Ok(rows)
    }

    /// Settle the open follow-up `id` as `how` (`done`, `filed`, `dropped` or `handed`) with `note`: the issue
    /// it was filed as, or the reason it was dropped. The sentence it was, or `None` where `id` names
    /// none open.
    pub fn settle_later(&mut self, session_id: &str, id: &str, how: &str, note: Option<&str>, at: &str) -> Result<Option<String>, WriteError> {
        let Some(n) = id.strip_prefix("later-").and_then(|n| n.parse::<i64>().ok()) else {
            return Ok(None);
        };
        self.conn
            .query_row(
                "UPDATE session_later SET how = ?3, note = ?4, settled_at = ?5
                 WHERE session_id = ?1 AND n = ?2 AND how IS NULL RETURNING sentence",
                params![session_id, n, how, note, at],
                |row| row.get(0),
            )
            .optional()
            .map_err(fault("settling a follow-up a job keeps for itself"))
            .map_err(WriteError::Database)
    }

    /// Every follow-up settled as handed and not filed since, oldest first.
    pub fn later_handed(&self) -> Result<Vec<KeptHanded>, WriteError> {
        let doing = "reading the follow-ups handed to the Operator";
        let mut statement = self
            .conn
            .prepare("SELECT session_id, n, sentence FROM session_later WHERE how = 'handed' ORDER BY settled_at, session_id, n")
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement
            .query_map([], |row| Ok(KeptHanded { session_id: row.get(0)?, id: id_of(row.get(1)?), sentence: row.get(2)? }))
            .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        Ok(rows)
    }

    /// The handed follow-up `id` is filed as `issue`. False where it is not handed, or `id` names none.
    pub fn later_handed_filed(&mut self, session_id: &str, id: &str, issue: &str, at: &str) -> Result<bool, WriteError> {
        let Some(n) = id.strip_prefix("later-").and_then(|n| n.parse::<i64>().ok()) else {
            return Ok(false);
        };
        self.conn
            .execute(
                "UPDATE session_later SET how = 'filed', note = ?3, settled_at = ?4 WHERE session_id = ?1 AND n = ?2 AND how = 'handed'",
                params![session_id, n, issue, at],
            )
            .map(|changed| changed > 0)
            .map_err(fault("filing a follow-up handed to the Operator"))
            .map_err(WriteError::Database)
    }
}
