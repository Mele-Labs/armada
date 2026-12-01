//! What a UAT session asked the person before it changed its round's environment: one run of an allowed command, or a
//! request that writes, for the rest of the session. **Asked on the session Job's Needs you**; whether to ask is
//! Fleet's to decide, and this keeps what was asked and how he answered.

use rusqlite::{params, OptionalExtension};

use crate::error::{fault, WriteError};
use crate::open::Store;

/// Where an ask stands, and what it asks. **Spelled as the table keeps them.**
pub mod uat_ask_standing {
    pub const ASKED: &str = "asked";
    pub const ALLOWED: &str = "allowed";
    pub const REFUSED: &str = "refused";
    /// One run of an allowed command.
    pub const COMMAND: &str = "command";
    /// A request that writes, for the rest of the session.
    pub const WRITE: &str = "write";
}

use uat_ask_standing as standing;

/// An ask to keep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewUatAsk {
    pub round: String,
    pub session_id: String,
    /// [`uat_ask_standing::COMMAND`] or [`uat_ask_standing::WRITE`].
    pub kind: String,
    /// The command's name, or the request's key.
    pub key: String,
    /// What he is shown.
    pub what: String,
    /// The allowed command's or the saved request's name, empty for a request of the session's own.
    pub ran: String,
    pub environment: String,
    pub raised_at: String,
}

/// An ask, as kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptUatAsk {
    /// What the Needs you item is named by.
    pub id: i64,
    pub ask: NewUatAsk,
    pub state: String,
}

fn database(doing: &'static str) -> impl Fn(rusqlite::Error) -> WriteError {
    move |why| WriteError::Database(fault(doing)(why))
}

const COLUMNS: &str = "id, round, session_id, kind, key, what, ran, environment, raised_at, state";

fn kept(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptUatAsk> {
    Ok(KeptUatAsk {
        id: row.get(0)?,
        ask: NewUatAsk {
            round: row.get(1)?,
            session_id: row.get(2)?,
            kind: row.get(3)?,
            key: row.get(4)?,
            what: row.get(5)?,
            ran: row.get(6)?,
            environment: row.get(7)?,
            raised_at: row.get(8)?,
        },
        state: row.get(9)?,
    })
}

impl Store {
    /// Ask the person, on the session's Needs you. **An ask of the same kind and key still standing on that session is
    /// left as it is**: answers its id and false; a new ask answers its id and true.
    pub fn ask_uat(&mut self, ask: &NewUatAsk) -> Result<(i64, bool), WriteError> {
        let doing = "asking before a UAT session changes its environment";
        let standing: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM uat_asks WHERE session_id = ?1 AND kind = ?2 AND key = ?3 AND state = ?4",
                params![ask.session_id, ask.kind, ask.key, standing::ASKED],
                |row| row.get(0),
            )
            .optional()
            .map_err(database(doing))?;
        if let Some(id) = standing {
            return Ok((id, false));
        }
        self.conn
            .execute(
                "INSERT INTO uat_asks (round, session_id, kind, key, what, ran, environment, state, raised_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![ask.round, ask.session_id, ask.kind, ask.key, ask.what, ask.ran, ask.environment, standing::ASKED, ask.raised_at],
            )
            .map_err(database(doing))?;
        Ok((self.conn.last_insert_rowid(), true))
    }

    /// The asks standing on `session`'s Needs you, oldest first.
    pub fn uat_asks_of(&self, session: &str) -> Result<Vec<KeptUatAsk>, WriteError> {
        let doing = "reading a session's UAT asks";
        let mut statement = self
            .conn
            .prepare(&format!("SELECT {COLUMNS} FROM uat_asks WHERE session_id = ?1 AND state = ?2 ORDER BY id"))
            .map_err(database(doing))?;
        let rows = statement.query_map(params![session, standing::ASKED], kept).map_err(database(doing))?;
        rows.collect::<Result<_, _>>().map_err(database(doing))
    }

    /// The ask `id`, whatever it stands at.
    pub fn uat_ask(&self, id: i64) -> Result<Option<KeptUatAsk>, WriteError> {
        self.conn
            .query_row(&format!("SELECT {COLUMNS} FROM uat_asks WHERE id = ?1"), params![id], kept)
            .optional()
            .map_err(database("reading a UAT ask"))
    }

    /// His answer to the ask `id`: [`uat_ask_standing::ALLOWED`] or [`uat_ask_standing::REFUSED`]. Answers whether it
    /// was still asked, so a second answer finds it settled.
    pub fn answer_uat_ask(&mut self, id: i64, state: &str, at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute(
                "UPDATE uat_asks SET state = ?1, answered_at = ?2 WHERE id = ?3 AND state = ?4",
                params![state, at, id, standing::ASKED],
            )
            .map(|changed| changed > 0)
            .map_err(database("answering a UAT ask"))
    }

    /// The requests he allowed `session` to write, by key.
    pub fn uat_writes_allowed(&self, session: &str) -> Result<Vec<String>, WriteError> {
        let doing = "reading the writes a session may send";
        let mut statement = self
            .conn
            .prepare("SELECT key FROM uat_asks WHERE session_id = ?1 AND kind = ?2 AND state = ?3")
            .map_err(database(doing))?;
        let rows = statement.query_map(params![session, standing::WRITE, standing::ALLOWED], |row| row.get(0)).map_err(database(doing))?;
        rows.collect::<Result<_, _>>().map_err(database(doing))
    }
}
