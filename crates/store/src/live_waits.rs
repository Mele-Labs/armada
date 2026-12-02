//! A live Job that waits on another Job, until the condition holds or the wait is dropped. One a Job.
//! `docs/concepts/session/pausing-a-job.md`, *A wait on another Job*.
//!
//! The condition is kept as the words the wire spells it in, as `session_waits` keeps a start-after
//! wait's; nothing here knows what one means. `paused_at` is the pause marker the wait set when it
//! paused the Job, so Fleet resumes only a pause that is still the wait's.

use rusqlite::{params, OptionalExtension};

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One live Job's wait.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptLiveWait {
    /// The Job that waits.
    pub session_id: String,
    /// The Job it waits on.
    pub on_session: String,
    /// `ends`, `group_done`, `task_done`, `pr_pushed` or `pr_lands`.
    pub condition: String,
    /// The plan group or task id a `group_done` or `task_done` names. Empty otherwise.
    pub part: String,
    /// `you` or `agent`: who set it.
    pub by: String,
    pub pull_number: Option<String>,
    pub pull_branch: Option<String>,
    pub created_at: String,
    /// The pause marker the wait set, once it paused the Job.
    pub paused_at: Option<String>,
    /// A turn ended with a walk of the Job open, so the pause waits until the walk ends.
    pub held_for_walk: bool,
}

const COLUMNS: &str = "session_id, on_session, condition, part, by, pull_number, pull_branch, created_at, paused_at, held_for_walk";

fn kept(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptLiveWait> {
    Ok(KeptLiveWait {
        session_id: row.get(0)?,
        on_session: row.get(1)?,
        condition: row.get(2)?,
        part: row.get(3)?,
        by: row.get(4)?,
        pull_number: row.get(5)?,
        pull_branch: row.get(6)?,
        created_at: row.get(7)?,
        paused_at: row.get(8)?,
        held_for_walk: row.get::<_, i64>(9)? != 0,
    })
}

impl Store {
    /// Keep a live Job's wait, replacing the one it had.
    pub fn keep_live_wait(&mut self, wait: &KeptLiveWait) -> Result<(), WriteError> {
        self.conn
            .execute(
                &format!("INSERT OR REPLACE INTO live_waits ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"),
                params![
                    wait.session_id,
                    wait.on_session,
                    wait.condition,
                    wait.part,
                    wait.by,
                    wait.pull_number,
                    wait.pull_branch,
                    wait.created_at,
                    wait.paused_at,
                    i64::from(wait.held_for_walk),
                ],
            )
            .map(|_| ())
            .map_err(fault("keeping a live job's wait"))
            .map_err(WriteError::Database)
    }

    /// The live Job's wait, if it has one.
    pub fn live_wait(&self, session_id: &str) -> Result<Option<KeptLiveWait>, WriteError> {
        self.conn
            .query_row(&format!("SELECT {COLUMNS} FROM live_waits WHERE session_id = ?1"), [session_id], kept)
            .optional()
            .map_err(fault("reading a live job's wait"))
            .map_err(WriteError::Database)
    }

    /// Drop the live Job's wait. Whether it had one.
    pub fn drop_live_wait(&mut self, session_id: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("DELETE FROM live_waits WHERE session_id = ?1", [session_id])
            .map(|dropped| dropped > 0)
            .map_err(fault("dropping a live job's wait"))
            .map_err(WriteError::Database)
    }

    /// Every live wait, oldest first.
    pub fn live_waits(&self) -> Result<Vec<KeptLiveWait>, WriteError> {
        self.live_waits_where("1 = 1", "")
    }

    /// Every live wait on `on`, oldest first.
    pub fn live_waits_on(&self, on: &str) -> Result<Vec<KeptLiveWait>, WriteError> {
        self.live_waits_where("on_session = ?1", on)
    }

    fn live_waits_where(&self, filter: &str, on: &str) -> Result<Vec<KeptLiveWait>, WriteError> {
        let doing = "listing live jobs' waits";
        let mut statement = self
            .conn
            .prepare(&format!("SELECT {COLUMNS} FROM live_waits WHERE {filter} ORDER BY created_at, session_id"))
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = if on.is_empty() { statement.query_map([], kept) } else { statement.query_map([on], kept) }
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        rows.collect::<Result<_, _>>().map_err(fault(doing)).map_err(WriteError::Database)
    }
}

