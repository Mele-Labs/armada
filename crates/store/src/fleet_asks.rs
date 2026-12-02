//! What Fleet asks the person itself, in no Job's list. **A key stands once**: a second raise while one stands is left,
//! an answer takes it off To review, and it leaves when what it asked of is over. Whether to ask is Fleet's to decide.

use rusqlite::params;

use crate::error::{fault, WriteError};
use crate::open::Store;

/// An ask to keep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewFleetAsk {
    /// `red:<manifest>:<commit>`, `disk:<manifest>`, `review:<manifest>:<number>` or `lone:<manifest>`.
    pub key: String,
    /// `red_main`, `short_disk`, `new_pull_request` or `repository_in_no_project`.
    pub kind: String,
    pub manifest_id: String,
    pub text: String,
    pub why: String,
    pub options: Vec<String>,
    pub raised_at: String,
}

/// An ask that stands, answered or not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptFleetAsk {
    pub ask: NewFleetAsk,
    /// Whether he answered it: it stands, and is off To review.
    pub answered: bool,
}

fn database(doing: &'static str) -> impl Fn(rusqlite::Error) -> WriteError {
    move |why| WriteError::Database(fault(doing)(why))
}

fn kept(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptFleetAsk> {
    let options: String = row.get(5)?;
    let answered: String = row.get(7)?;
    Ok(KeptFleetAsk {
        ask: NewFleetAsk {
            key: row.get(0)?,
            kind: row.get(1)?,
            manifest_id: row.get(2)?,
            text: row.get(3)?,
            why: row.get(4)?,
            options: options.lines().map(str::to_string).collect(),
            raised_at: row.get(6)?,
        },
        answered: !answered.is_empty(),
    })
}

impl Store {
    /// Raise `ask`, where no ask of its key stands. Answers whether it was raised.
    pub fn raise_fleet_ask(&mut self, ask: &NewFleetAsk) -> Result<bool, WriteError> {
        let doing = "keeping an ask of Fleet's";
        let tx = self.conn.transaction().map_err(database(doing))?;
        let standing: bool = tx
            .query_row("SELECT EXISTS (SELECT 1 FROM fleet_asks WHERE key = ?1 AND left_at = '')", params![ask.key], |row| row.get(0))
            .map_err(database(doing))?;
        if !standing {
            tx.execute(
                "INSERT INTO fleet_asks (key, kind, manifest_id, text, why, options, raised_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![ask.key, ask.kind, ask.manifest_id, ask.text, ask.why, ask.options.join("\n"), ask.raised_at],
            )
            .map_err(database(doing))?;
        }
        tx.commit().map_err(database(doing))?;
        Ok(!standing)
    }

    /// Every ask that stands, answered or not, oldest first.
    pub fn fleet_asks_standing(&self) -> Result<Vec<KeptFleetAsk>, WriteError> {
        let doing = "reading the asks of Fleet's that stand";
        let mut statement = self
            .conn
            .prepare("SELECT key, kind, manifest_id, text, why, options, raised_at, answered_at FROM fleet_asks WHERE left_at = '' ORDER BY id")
            .map_err(database(doing))?;
        let rows = statement.query_map([], kept).map_err(database(doing))?;
        rows.collect::<Result<_, _>>().map_err(database(doing))
    }

    /// Whether an ask of `key` was ever raised, standing or left: for an ask Fleet makes once and never again.
    pub fn fleet_ask_ever(&self, key: &str) -> Result<bool, WriteError> {
        self.conn
            .query_row("SELECT EXISTS (SELECT 1 FROM fleet_asks WHERE key = ?1)", params![key], |row| row.get(0))
            .map_err(database("reading whether Fleet asked this before"))
    }

    /// His pick of `answer` on the standing, unanswered ask `key`. Answers whether there was one to answer.
    pub fn answer_fleet_ask(&mut self, key: &str, answer: &str, at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute(
                "UPDATE fleet_asks SET answered_at = ?1, answer = ?2 WHERE key = ?3 AND left_at = '' AND answered_at = ''",
                params![at, answer, key],
            )
            .map(|changed| changed > 0)
            .map_err(database("answering an ask of Fleet's"))
    }

    /// The ask `key` no longer stands, answered or not, so it may be raised again. Answers whether one stood.
    pub fn fleet_ask_left(&mut self, key: &str, at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE fleet_asks SET left_at = ?1 WHERE key = ?2 AND left_at = ''", params![at, key])
            .map(|changed| changed > 0)
            .map_err(database("closing an ask of Fleet's"))
    }
}
