//! The retro's *What it worked with* part: each entry a retro suggested an update for, kept with the retro, and when
//! the person handed it to the Job. `docs/concepts/retro.md`, *What it worked with*.
//!
//! **Rows as written**: the words are the wire's own, read back by `fleet_retro`.

use rusqlite::params;

use crate::error::{fault, WriteError};
use crate::open::Store;

fn failed(doing: &'static str) -> impl Fn(rusqlite::Error) -> WriteError {
    move |why| WriteError::Database(fault(doing)(why))
}

/// One entry of a retro's part, with its suggestion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptWorked {
    pub entry_id: String,
    /// `feature` or `design`.
    pub kind: String,
    pub name: String,
    /// `read` or `changed`.
    pub touched: String,
    pub how: String,
    /// `section`, `pattern` or `doc`.
    pub offer: String,
    pub section: Option<String>,
    pub words: String,
    pub place: String,
    /// `armada` or `repository`.
    pub lands: String,
    /// When it was handed to the Job; `None` while it is not.
    pub handed_at: Option<String>,
}

impl Store {
    /// Keep a retro's entries, in the order given.
    pub fn keep_session_retro_worked(&mut self, retro_id: i64, entries: &[KeptWorked]) -> Result<(), WriteError> {
        let doing = "keeping what a Job worked with";
        let tx = self.conn.transaction().map_err(failed(doing))?;
        for (ordinal, one) in entries.iter().enumerate() {
            tx.execute(
                "INSERT INTO session_retro_worked (retro_id, ordinal, entry_id, kind, name, touched, how, offer, section, words, place, lands, handed_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    retro_id,
                    ordinal as i64,
                    one.entry_id,
                    one.kind,
                    one.name,
                    one.touched,
                    one.how,
                    one.offer,
                    one.section,
                    one.words,
                    one.place,
                    one.lands,
                    one.handed_at
                ],
            )
            .map_err(failed(doing))?;
        }
        tx.commit().map_err(failed(doing))
    }

    /// A retro's entries, in the order they were kept.
    pub fn session_retro_worked(&self, retro_id: i64) -> Result<Vec<KeptWorked>, WriteError> {
        let doing = "reading what a Job worked with";
        let mut statement = self
            .conn
            .prepare(
                "SELECT entry_id, kind, name, touched, how, offer, section, words, place, lands, handed_at
                 FROM session_retro_worked WHERE retro_id = ?1 ORDER BY ordinal",
            )
            .map_err(failed(doing))?;
        let rows = statement
            .query_map([retro_id], |row| {
                Ok(KeptWorked {
                    entry_id: row.get(0)?,
                    kind: row.get(1)?,
                    name: row.get(2)?,
                    touched: row.get(3)?,
                    how: row.get(4)?,
                    offer: row.get(5)?,
                    section: row.get(6)?,
                    words: row.get(7)?,
                    place: row.get(8)?,
                    lands: row.get(9)?,
                    handed_at: row.get(10)?,
                })
            })
            .map_err(failed(doing))?;
        rows.collect::<Result<_, _>>().map_err(failed(doing))
    }

    /// Keep the entries `entry_ids` of a retro handed to its Job at `at`. One handed before takes the newer time.
    pub fn hand_session_retro_worked(&mut self, retro_id: i64, entry_ids: &[String], at: &str) -> Result<(), WriteError> {
        let doing = "keeping that a Job was handed its retro's updates";
        let tx = self.conn.transaction().map_err(failed(doing))?;
        for entry in entry_ids {
            tx.execute(
                "UPDATE session_retro_worked SET handed_at = ?3 WHERE retro_id = ?1 AND entry_id = ?2",
                params![retro_id, entry, at],
            )
            .map_err(failed(doing))?;
        }
        tx.commit().map_err(failed(doing))
    }
}
