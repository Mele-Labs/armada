//! The notices Fleet held for a Job the plan's limit stopped, told when the Job is back.
//! `docs/concepts/session/a-job-that-hit-the-plans-limit.md`.

use rusqlite::params;

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One notice held for a Job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptHeldNotice {
    /// The notice's word, as a thread row carries it.
    pub notice: String,
    pub text: String,
    /// News that asks the agent for nothing.
    pub news: bool,
}

impl Store {
    /// Hold `held` for `session_id` until it is back. **`false` where the same words were held already.**
    pub fn hold_notice(&mut self, session_id: &str, held: &KeptHeldNotice, at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute(
                "INSERT INTO held_notices (session_id, notice, text, news, held_at) VALUES (?1, ?2, ?3, ?4, ?5) \
                 ON CONFLICT DO NOTHING",
                params![session_id, held.notice, held.text, held.news as i64, at],
            )
            .map(|kept| kept == 1)
            .map_err(fault("holding a notice for a job"))
            .map_err(WriteError::Database)
    }

    /// The Jobs a notice is held for.
    pub fn sessions_holding_notices(&self) -> Result<Vec<String>, WriteError> {
        let doing = "listing the jobs notices are held for";
        let mut statement = self
            .conn
            .prepare("SELECT DISTINCT session_id FROM held_notices ORDER BY session_id")
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(fault(doing))
            .map_err(WriteError::Database)
    }

    /// Whether any notice is held for `session_id`.
    pub fn holds_notices(&self, session_id: &str) -> Result<bool, WriteError> {
        self.conn
            .query_row("SELECT EXISTS (SELECT 1 FROM held_notices WHERE session_id = ?1)", [session_id], |row| row.get::<_, i64>(0))
            .map(|held| held != 0)
            .map_err(fault("asking whether notices are held for a job"))
            .map_err(WriteError::Database)
    }

    /// Take what is held for `session_id`, the first held first, and keep none of it.
    pub fn take_held_notices(&mut self, session_id: &str) -> Result<Vec<KeptHeldNotice>, WriteError> {
        let doing = "taking the notices held for a job";
        let tx = self
            .conn
            .transaction()
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let held = {
            let mut statement = tx
                .prepare("SELECT notice, text, news FROM held_notices WHERE session_id = ?1 ORDER BY id")
                .map_err(fault(doing))
                .map_err(WriteError::Database)?;
            let rows = statement
                .query_map([session_id], |row| {
                    Ok(KeptHeldNotice {
                        notice: row.get(0)?,
                        text: row.get(1)?,
                        news: row.get::<_, i64>(2)? != 0,
                    })
                })
                .map_err(fault(doing))
                .map_err(WriteError::Database)?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(fault(doing))
                .map_err(WriteError::Database)?
        };
        tx.execute("DELETE FROM held_notices WHERE session_id = ?1", [session_id])
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        tx.commit()
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        Ok(held)
    }
}
