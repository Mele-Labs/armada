//! The reminders a project's first mate asked Fleet to wake it with: a time and its own words, once or daily. Fleet reads
//! the due ones each tick, wakes the first mate with the words and drops a once reminder or moves a daily one on.

use rusqlite::params;

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One reminder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptFirstMateReminder {
    pub id: String,
    pub project: String,
    pub words: String,
    /// The next wake, UTC RFC 3339 in one fixed width, so the text sorts as the time does.
    pub next_at: String,
    pub daily: bool,
    /// The local `HH:MM` of a daily reminder.
    pub at_time: Option<String>,
    pub set_at: String,
    /// Whether he asked for it, not the first mate for its own wake.
    pub for_him: bool,
}

const COLUMNS: &str = "id, project, words, next_at, daily, at_time, set_at, for_him";

fn kept(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptFirstMateReminder> {
    Ok(KeptFirstMateReminder {
        id: row.get(0)?,
        project: row.get(1)?,
        words: row.get(2)?,
        next_at: row.get(3)?,
        daily: row.get::<_, i64>(4)? != 0,
        at_time: row.get(5)?,
        set_at: row.get(6)?,
        for_him: row.get::<_, i64>(7)? != 0,
    })
}

impl Store {
    /// Keep a reminder, replacing the one of its id.
    pub fn keep_first_mate_reminder(&mut self, reminder: &KeptFirstMateReminder) -> Result<(), WriteError> {
        self.conn
            .execute(
                &format!("INSERT OR REPLACE INTO first_mate_reminders ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)"),
                params![
                    reminder.id,
                    reminder.project,
                    reminder.words,
                    reminder.next_at,
                    i64::from(reminder.daily),
                    reminder.at_time,
                    reminder.set_at,
                    i64::from(reminder.for_him)
                ],
            )
            .map(|_| ())
            .map_err(fault("keeping a first mate's reminder"))
            .map_err(WriteError::Database)
    }

    /// `project`'s reminders, the soonest first.
    pub fn first_mate_reminders_of(&self, project: &str) -> Result<Vec<KeptFirstMateReminder>, WriteError> {
        self.reminders_where("WHERE project = ?1", params![project], "reading a first mate's reminders")
    }

    /// Every project's reminders whose time is `now` or before, the soonest first. `now` is UTC RFC 3339 in the width
    /// `next_at` is kept in.
    pub fn first_mate_reminders_due(&self, now: &str) -> Result<Vec<KeptFirstMateReminder>, WriteError> {
        self.reminders_where("WHERE next_at <= ?1", params![now], "reading the first mates' due reminders")
    }

    fn reminders_where(&self, clause: &str, args: &[&dyn rusqlite::ToSql], doing: &'static str) -> Result<Vec<KeptFirstMateReminder>, WriteError> {
        let mut statement = self
            .conn
            .prepare(&format!("SELECT {COLUMNS} FROM first_mate_reminders {clause} ORDER BY next_at, id"))
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement.query_map(args, kept).map_err(fault(doing)).map_err(WriteError::Database)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(fault(doing)).map_err(WriteError::Database)
    }

    /// Drop the reminder `id` of `project`. Whether it held one: a reminder of another project is not dropped.
    pub fn drop_first_mate_reminder(&mut self, project: &str, id: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("DELETE FROM first_mate_reminders WHERE project = ?1 AND id = ?2", params![project, id])
            .map(|dropped| dropped > 0)
            .map_err(fault("dropping a first mate's reminder"))
            .map_err(WriteError::Database)
    }

    /// Move the reminder `id` to its next wake. Whether there was one.
    pub fn move_first_mate_reminder(&mut self, id: &str, next_at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE first_mate_reminders SET next_at = ?2 WHERE id = ?1", params![id, next_at])
            .map(|moved| moved > 0)
            .map_err(fault("moving a first mate's reminder"))
            .map_err(WriteError::Database)
    }
}
