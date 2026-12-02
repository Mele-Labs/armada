//! A Session dispatched to wait on another, until its condition is met. `docs/concepts/session.md`,
//! *A Session that waits on another*.
//!
//! **The row stays once the Session has started** (`started_at`), so a restart cannot start it twice.
//! The condition is kept as the words the wire spells it in and read back by Fleet; nothing here
//! knows what one means.
//!
//! **A Session may wait on several.** The first wait is the row of `session_waits`, which also holds
//! what the Session starts on and when it started; the others are rows of `session_wait_also`, each
//! with a `slot` from 1. Every wait reads as a [`KeptWait`], its `slot` saying which, and the brief,
//! the approval and `started_at` of an additional one are the first wait's.

use rusqlite::{params, OptionalExtension};

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One waiting Session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptWait {
    /// The Session that waits.
    pub session_id: String,
    /// The Session it waits on.
    pub on_session: String,
    /// `ends`, `group_done`, `task_done`, `pr_pushed` or `pr_lands`.
    pub condition: String,
    /// The plan group or task id a `group_done` or `task_done` names. Empty otherwise.
    pub part: String,
    /// `main` or `branch`.
    pub base: String,
    pub needs: String,
    pub brief: String,
    /// An agent started it: once the condition is met its first message is held for the person.
    pub held: bool,
    /// The Session waited on has been told of the wait.
    pub told: bool,
    /// `you` or `agent`: who last set the condition.
    pub by: String,
    pub pull_number: Option<String>,
    pub pull_branch: Option<String>,
    pub created_at: String,
    pub started_at: Option<String>,
    /// 0 for the Session's first wait, then 1, 2 and so on for the others, in the order they were made.
    pub slot: u32,
}

const COLUMNS: &str = "session_id, on_session, condition, part, base, needs, brief, held, told, by, pull_number, pull_branch, created_at, started_at";

fn kept(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptWait> {
    Ok(KeptWait {
        session_id: row.get(0)?,
        on_session: row.get(1)?,
        condition: row.get(2)?,
        part: row.get(3)?,
        base: row.get(4)?,
        needs: row.get(5)?,
        brief: row.get(6)?,
        held: row.get::<_, i64>(7)? != 0,
        told: row.get::<_, i64>(8)? != 0,
        by: row.get(9)?,
        pull_number: row.get(10)?,
        pull_branch: row.get(11)?,
        created_at: row.get(12)?,
        started_at: row.get(13)?,
        slot: 0,
    })
}

/// A wait of `session_wait_also` joined to its Session's first: the columns are in [`COLUMNS`]' order, then the slot.
const ALSO_COLUMNS: &str = "a.session_id, a.on_session, a.condition, a.part, a.base, a.needs, p.brief, p.held, a.told, a.by, a.pull_number, a.pull_branch, a.created_at, p.started_at, a.slot";
const ALSO_FROM: &str = "session_wait_also a JOIN session_waits p ON p.session_id = a.session_id";

fn kept_also(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptWait> {
    let mut wait = kept(row)?;
    wait.slot = row.get::<_, i64>(14)? as u32;
    Ok(wait)
}

impl Store {
    /// Keep a wait, replacing the one of the same Session and slot.
    pub fn keep_wait(&mut self, wait: &KeptWait) -> Result<(), WriteError> {
        if wait.slot > 0 {
            return self
                .conn
                .execute(
                    "INSERT OR REPLACE INTO session_wait_also (session_id, slot, on_session, condition, part, base, needs, told, by, pull_number, pull_branch, created_at) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                    params![
                        wait.session_id,
                        wait.slot,
                        wait.on_session,
                        wait.condition,
                        wait.part,
                        wait.base,
                        wait.needs,
                        i64::from(wait.told),
                        wait.by,
                        wait.pull_number,
                        wait.pull_branch,
                        wait.created_at,
                    ],
                )
                .map(|_| ())
                .map_err(fault("keeping a waiting job"))
                .map_err(WriteError::Database);
        }
        self.conn
            .execute(
                &format!("INSERT OR REPLACE INTO session_waits ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)"),
                params![
                    wait.session_id,
                    wait.on_session,
                    wait.condition,
                    wait.part,
                    wait.base,
                    wait.needs,
                    wait.brief,
                    i64::from(wait.held),
                    i64::from(wait.told),
                    wait.by,
                    wait.pull_number,
                    wait.pull_branch,
                    wait.created_at,
                    wait.started_at,
                ],
            )
            .map(|_| ())
            .map_err(fault("keeping a waiting job"))
            .map_err(WriteError::Database)
    }

    /// The first wait a Session was dispatched with, started or not.
    pub fn wait_of(&self, session_id: &str) -> Result<Option<KeptWait>, WriteError> {
        self.conn
            .query_row(&format!("SELECT {COLUMNS} FROM session_waits WHERE session_id = ?1"), [session_id], kept)
            .optional()
            .map_err(fault("reading a waiting job"))
            .map_err(WriteError::Database)
    }

    /// Every wait of a Session, started or not: the first, then the others in slot order.
    pub fn waits_of(&self, session_id: &str) -> Result<Vec<KeptWait>, WriteError> {
        let doing = "reading a waiting job";
        let mut waits: Vec<KeptWait> = self.wait_of(session_id)?.into_iter().collect();
        if waits.is_empty() {
            return Ok(waits);
        }
        let mut statement = self
            .conn
            .prepare(&format!("SELECT {ALSO_COLUMNS} FROM {ALSO_FROM} WHERE a.session_id = ?1 ORDER BY a.slot"))
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement.query_map([session_id], kept_also).map_err(fault(doing)).map_err(WriteError::Database)?;
        for row in rows {
            waits.push(row.map_err(fault(doing)).map_err(WriteError::Database)?);
        }
        Ok(waits)
    }

    /// Replace the other waits of a Session with `waits`, which take the slots 1, 2 and so on. The first
    /// wait is kept as it is, with [`Self::keep_wait`].
    pub fn keep_also_waits(&mut self, session_id: &str, waits: &[KeptWait]) -> Result<(), WriteError> {
        self.conn
            .execute("DELETE FROM session_wait_also WHERE session_id = ?1", [session_id])
            .map_err(fault("replacing the other waits of a job"))
            .map_err(WriteError::Database)?;
        for (at, wait) in waits.iter().enumerate() {
            self.keep_wait(&KeptWait { session_id: session_id.to_string(), slot: at as u32 + 1, ..wait.clone() })?;
        }
        Ok(())
    }

    /// The waits of Sessions that have not started that wait on `on`, oldest first.
    pub fn waits_on(&self, on: &str) -> Result<Vec<KeptWait>, WriteError> {
        self.waits_where("on_session = ?1", Some(on))
    }

    /// Every wait of a Session that has not started, oldest first.
    pub fn open_waits(&self) -> Result<Vec<KeptWait>, WriteError> {
        self.waits_where("1 = 1", None)
    }

    fn waits_where(&self, condition: &str, bound: Option<&str>) -> Result<Vec<KeptWait>, WriteError> {
        let doing = "reading the waiting jobs";
        let mut waits: Vec<KeptWait> = Vec::new();
        for (select, mapper) in [
            (format!("SELECT {COLUMNS} FROM session_waits WHERE started_at IS NULL AND {condition}"), kept as fn(&rusqlite::Row<'_>) -> rusqlite::Result<KeptWait>),
            (
                format!("SELECT {ALSO_COLUMNS} FROM {ALSO_FROM} WHERE p.started_at IS NULL AND {}", condition.replace("on_session", "a.on_session")),
                kept_also,
            ),
        ] {
            let mut statement = self.conn.prepare(&select).map_err(fault(doing)).map_err(WriteError::Database)?;
            let rows = match bound {
                Some(bound) => statement.query_map([bound], mapper),
                None => statement.query_map([], mapper),
            }
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
            for row in rows {
                waits.push(row.map_err(fault(doing)).map_err(WriteError::Database)?);
            }
        }
        waits.sort_by(|a, b| (&a.created_at, &a.session_id, a.slot).cmp(&(&b.created_at, &b.session_id, b.slot)));
        Ok(waits)
    }

    /// Mark the Session waited on told of the wait in `slot`. **`true` only for the call that did it.**
    pub fn claim_wait_told(&mut self, session_id: &str, slot: u32) -> Result<bool, WriteError> {
        let table = if slot == 0 { "session_waits" } else { "session_wait_also" };
        let by_slot = if slot == 0 { "" } else { " AND slot = ?2" };
        let sql = format!("UPDATE {table} SET told = 1 WHERE session_id = ?1 AND told = 0{by_slot}");
        let changed = if slot == 0 { self.conn.execute(&sql, [session_id]) } else { self.conn.execute(&sql, params![session_id, slot]) };
        changed
            .map(|changed| changed == 1)
            .map_err(fault("telling the job waited on"))
            .map_err(WriteError::Database)
    }

    /// Mark the wait started. **`true` only for the call that did it**, so a Session is started once
    /// however many events find its condition met.
    pub fn claim_wait_start(&mut self, session_id: &str, at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE session_waits SET started_at = ?2 WHERE session_id = ?1 AND started_at IS NULL", params![session_id, at])
            .map(|changed| changed == 1)
            .map_err(fault("starting a waiting job"))
            .map_err(WriteError::Database)
    }
}
