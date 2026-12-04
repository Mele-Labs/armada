//! The ask of each pull request whose review checks set to Ask me wait for the owner's OK, kept as its wire body.
//! `docs/concepts/pull-review.md`, *Ask me*.

use rusqlite::params;

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One Job's ask on one pull request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptCheckAsk {
    pub session_id: String,
    pub manifest_id: String,
    pub number: u64,
    pub ask: String,
    pub raised_at: String,
}

fn failed(doing: &'static str) -> impl Fn(rusqlite::Error) -> WriteError {
    move |why| WriteError::Database(fault(doing)(why))
}

fn number_of(number: u64) -> i64 {
    i64::try_from(number).unwrap_or(i64::MAX)
}

impl Store {
    /// Keep the ask of a pull request, raised at `at` the first time and replaced after.
    pub fn keep_check_ask(&mut self, session: &str, manifest: &str, number: u64, ask: &str, at: &str) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT INTO check_asks (session_id, manifest_id, number, ask, raised_at) VALUES (?1, ?2, ?3, ?4, ?5) \
                 ON CONFLICT (session_id, manifest_id, number) DO UPDATE SET ask = excluded.ask",
                params![session, manifest, number_of(number), ask, at],
            )
            .map(drop)
            .map_err(failed("keeping an ask of review checks"))
    }

    /// Take a pull request's ask down: nothing waits on it.
    pub fn drop_check_ask(&mut self, session: &str, manifest: &str, number: u64) -> Result<(), WriteError> {
        self.conn
            .execute(
                "DELETE FROM check_asks WHERE session_id = ?1 AND manifest_id = ?2 AND number = ?3",
                params![session, manifest, number_of(number)],
            )
            .map(drop)
            .map_err(failed("taking down an ask of review checks"))
    }

    /// The asks a Job holds, oldest raised first.
    pub fn check_asks_of(&self, session: &str) -> Result<Vec<KeptCheckAsk>, WriteError> {
        self.check_asks_where("session_id = ?1", params![session])
    }

    /// Every Job's ask on one pull request, oldest raised first.
    pub fn check_asks_of_pull(&self, manifest: &str, number: u64) -> Result<Vec<KeptCheckAsk>, WriteError> {
        self.check_asks_where("manifest_id = ?1 AND number = ?2", params![manifest, number_of(number)])
    }

    fn check_asks_where(&self, filter: &str, values: impl rusqlite::Params) -> Result<Vec<KeptCheckAsk>, WriteError> {
        let doing = "reading the asks of review checks";
        let sql = format!("SELECT session_id, manifest_id, number, ask, raised_at FROM check_asks WHERE {filter} ORDER BY raised_at, number");
        let mut statement = self.conn.prepare(&sql).map_err(failed(doing))?;
        let rows = statement
            .query_map(values, |row| {
                Ok(KeptCheckAsk {
                    session_id: row.get(0)?,
                    manifest_id: row.get(1)?,
                    number: row.get::<_, i64>(2)?.try_into().unwrap_or_default(),
                    ask: row.get(3)?,
                    raised_at: row.get(4)?,
                })
            })
            .map_err(failed(doing))?;
        rows.collect::<Result<_, _>>().map_err(failed(doing))
    }
}
