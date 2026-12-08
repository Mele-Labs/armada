//! Each test-account sign-in a Job made or asked for, for Review. Names and outcomes only, never a
//! secret. `docs/concepts/requests.md`, *Signing in*.

use rusqlite::{params, OptionalExtension};

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One sign-in, as kept. `by` and `outcome` are spelled as the wire spells them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptSignIn {
    /// The row's id: what an `asked` one's Needs you item is named by. Ignored when kept.
    pub id: i64,
    pub session_id: String,
    pub environment: String,
    pub account: String,
    pub by: String,
    pub outcome: String,
    pub again: bool,
    /// Empty where it signed in.
    pub why: String,
    pub at: String,
}

fn database(doing: &'static str) -> impl Fn(rusqlite::Error) -> WriteError {
    move |why| WriteError::Database(fault(doing)(why))
}

const COLUMNS: &str = "rowid, session_id, environment, account, by, outcome, again, why, at";

fn kept(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptSignIn> {
    Ok(KeptSignIn {
        id: row.get(0)?,
        session_id: row.get(1)?,
        environment: row.get(2)?,
        account: row.get(3)?,
        by: row.get(4)?,
        outcome: row.get(5)?,
        again: row.get(6)?,
        why: row.get(7)?,
        at: row.get(8)?,
    })
}

impl Store {
    /// Keep `sign_in`, answering its row's id.
    pub fn keep_sign_in(&mut self, sign_in: &KeptSignIn) -> Result<i64, WriteError> {
        self.conn
            .execute(
                "INSERT INTO sign_ins (session_id, environment, account, by, outcome, again, why, at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    sign_in.session_id,
                    sign_in.environment,
                    sign_in.account,
                    sign_in.by,
                    sign_in.outcome,
                    sign_in.again,
                    sign_in.why,
                    sign_in.at
                ],
            )
            .map(|_| self.conn.last_insert_rowid())
            .map_err(database("keeping a sign-in"))
    }

    /// `session`'s sign-ins, oldest first.
    pub fn sign_ins(&self, session: &str) -> Result<Vec<KeptSignIn>, WriteError> {
        let doing = "reading the sign-ins";
        let mut statement = self
            .conn
            .prepare(
                &format!("SELECT {COLUMNS} FROM sign_ins WHERE session_id = ?1 ORDER BY at, rowid"),
            )
            .map_err(database(doing))?;
        let rows = statement
            .query_map(params![session], |row| {
                kept(row)
            })
            .map_err(database(doing))?;
        rows.collect::<Result<_, _>>().map_err(database(doing))
    }

    /// `session`'s asks the person has not answered, oldest first.
    pub fn sign_in_asks(&self, session: &str) -> Result<Vec<KeptSignIn>, WriteError> {
        let doing = "reading the sign-ins asked";
        let mut statement = self
            .conn
            .prepare(&format!(
                "SELECT {COLUMNS} FROM sign_ins WHERE session_id = ?1 AND outcome = 'asked' AND settled_at = '' \
                 ORDER BY at, rowid"
            ))
            .map_err(database(doing))?;
        let rows = statement.query_map(params![session], kept).map_err(database(doing))?;
        rows.collect::<Result<_, _>>().map_err(database(doing))
    }

    /// Settle `session`'s ask `id`. Answers the ask where it was still standing, so a second answer finds none.
    pub fn settle_sign_in_ask(&mut self, session: &str, id: i64, at: &str) -> Result<Option<KeptSignIn>, WriteError> {
        let doing = "settling a sign-in asked";
        let ask = self
            .conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM sign_ins WHERE rowid = ?1 AND session_id = ?2 AND outcome = 'asked' AND settled_at = ''"),
                params![id, session],
                kept,
            )
            .optional()
            .map_err(database(doing))?;
        if ask.is_some() {
            self.conn
                .execute("UPDATE sign_ins SET settled_at = ?1 WHERE rowid = ?2", params![at, id])
                .map_err(database(doing))?;
        }
        Ok(ask)
    }
}
