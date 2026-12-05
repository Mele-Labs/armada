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
    /// The section's lines, word for word, the update takes out. Empty where it only adds.
    pub removes: Vec<String>,
    /// The feature whose page a `section` lands on; empty for a `pattern` or a `doc`, and on a row kept before it was.
    pub feature_id: String,
}

impl Store {
    /// Keep a retro's entries, in the order given, and the names of those it suggested nothing for.
    pub fn keep_session_retro_worked(&mut self, retro_id: i64, entries: &[KeptWorked], nothing_to_add: &[String]) -> Result<(), WriteError> {
        let doing = "keeping what a Job worked with";
        let tx = self.conn.transaction().map_err(failed(doing))?;
        for (ordinal, one) in entries.iter().enumerate() {
            tx.execute(
                "INSERT INTO session_retro_worked (retro_id, ordinal, entry_id, kind, name, touched, how, offer, section, words, place, lands, handed_at, removes, feature_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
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
                    one.handed_at,
                    lines_json(&one.removes),
                    one.feature_id
                ],
            )
            .map_err(failed(doing))?;
        }
        for (ordinal, name) in nothing_to_add.iter().enumerate() {
            tx.execute(
                "INSERT INTO session_retro_worked_none (retro_id, ordinal, name) VALUES (?1, ?2, ?3)",
                params![retro_id, ordinal as i64, name],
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
                "SELECT entry_id, kind, name, touched, how, offer, section, words, place, lands, handed_at, removes, feature_id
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
                    removes: lines_of(&row.get::<_, String>(11)?),
                    feature_id: row.get(12)?,
                })
            })
            .map_err(failed(doing))?;
        rows.collect::<Result<_, _>>().map_err(failed(doing))
    }

    /// The names of the entries a retro suggested nothing for, in the order they were kept.
    pub fn session_retro_worked_none(&self, retro_id: i64) -> Result<Vec<String>, WriteError> {
        let doing = "reading what a Job worked with and had nothing to add to";
        let mut statement = self
            .conn
            .prepare("SELECT name FROM session_retro_worked_none WHERE retro_id = ?1 ORDER BY ordinal")
            .map_err(failed(doing))?;
        let rows = statement.query_map([retro_id], |row| row.get(0)).map_err(failed(doing))?;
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

/// The lines a `removes` column holds; none where it will not read.
fn lines_of(written: &str) -> Vec<String> {
    serde_json::from_str(written).unwrap_or_default()
}

fn lines_json(lines: &[String]) -> String {
    serde_json::to_string(lines).unwrap_or_else(|_| String::from("[]"))
}
