//! What a session's agent said it is waiting on the person for, kept whole.
//! `docs/concepts/session.md`.
//!
//! **Only the agent's items live here.** Fleet's own, an open card or an
//! unapproved walk, are derived on every read and never kept.

use rusqlite::{params, OptionalExtension};

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One item the agent stated. `since` is RFC3339, stamped by Fleet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptWaiting {
    pub item_id: String,
    pub text: String,
    pub since: String,
    pub act: Option<(String, String)>,
    pub options: Vec<String>,
    /// The pictures the options are offered as: the JSON of an array as long as `options`, each entry null or
    /// one picture. Empty where no option has one. The shape is Fleet's, so this keeps it as text.
    pub pictures: String,
    pub steps: Vec<String>,
    /// It asks for his approval, so its options are Fleet's.
    pub approves: bool,
    /// The id of the artifact it is about, empty where it names none.
    pub artifact: String,
    /// The Mac a `run` act's command is meant for, empty where it names none.
    pub act_on: String,
    /// The first mate's one-line read of it, empty where it gave none.
    pub read: String,
    /// The ids of the Jobs it is about.
    pub about_jobs: Vec<String>,
    /// The feature catalog area it is in, empty where it named none.
    pub area: String,
}

/// An item the person closed, kept whole at the moment he did. `source` is the wire name of the item's
/// source (`agent`, `walk`, ...), `since` when it began to wait and `closed_at` when it was closed, both RFC3339.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptClosed {
    pub item_id: String,
    pub text: String,
    pub source: String,
    pub act: Option<(String, String)>,
    pub options: Vec<String>,
    /// As [`KeptWaiting::pictures`].
    pub pictures: String,
    pub steps: Vec<String>,
    pub since: String,
    pub closed_at: String,
    pub approves: bool,
    /// As [`KeptWaiting::artifact`].
    pub artifact: String,
    /// As [`KeptWaiting::act_on`].
    pub act_on: String,
    /// As [`KeptWaiting::read`].
    pub read: String,
    /// As [`KeptWaiting::about_jobs`].
    pub about_jobs: Vec<String>,
    /// As [`KeptWaiting::area`].
    pub area: String,
}

/// An Approve he pressed on an agent's item that asks for his approval. `at` is RFC3339.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptApproval {
    pub item_id: String,
    pub text: String,
    pub at: String,
    /// When what he approved was raised, RFC3339. Absent for an Approve kept before this was written.
    pub raised_at: Option<String>,
}

/// A project's first mate's reading of one open ask of a Job, kept apart from the Job's own so its `waiting_for` never
/// writes over it. Empty strings where it gave none. `at` is RFC3339.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptFirstMateReading {
    pub item_id: String,
    pub read: String,
    pub about_jobs: Vec<String>,
    pub area: String,
    pub at: String,
}

/// The SQL that drops the first mate's reading of one ask, run in the same write that closes it.
const READING_DROPPED: &str = "DELETE FROM session_waiting_first_mate WHERE session_id = ?1 AND item_id = ?2";

/// The Job ids an item is about, as kept one a line.
fn jobs_of(kept: &str) -> Vec<String> {
    kept.lines().filter(|line| !line.is_empty()).map(str::to_string).collect()
}

/// The most closed items kept for a session. An older one is still dismissed, and no longer listed.
const CLOSED_KEPT: i64 = 50;

impl Store {
    /// Every item a live Job's `waiting_for` holds whose act is a command to run: its Job, its id, when it began to
    /// wait and the command.
    pub fn waiting_run_items(&self) -> Result<Vec<(String, String, String, String)>, WriteError> {
        let doing = "reading the commands jobs wait on the person to run";
        let mut statement = self
            .conn
            .prepare(
                "SELECT w.session_id, w.item_id, w.since, w.act_target FROM session_waiting w JOIN sessions s ON s.id = w.session_id
                 WHERE w.act_kind = 'run' AND s.state != 'ended'",
            )
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get::<_, Option<String>>(3)?.unwrap_or_default())))
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        rows.collect::<Result<_, _>>().map_err(fault(doing)).map_err(WriteError::Database)
    }

    /// The agent's items for a session, in the order it gave them.
    pub fn waiting_for(&self, session_id: &str) -> Result<Vec<KeptWaiting>, WriteError> {
        let doing = "reading what a job waits on";
        let mut statement = self
            .conn
            .prepare(
                "SELECT item_id, text, since, act_kind, act_target, options, steps, approves, pictures, artifact, act_on, reading, about_jobs, area
                 FROM session_waiting WHERE session_id = ?1 ORDER BY position",
            )
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement
            .query_map([session_id], |row| {
                let kind: Option<String> = row.get(3)?;
                let target: Option<String> = row.get(4)?;
                let options: String = row.get(5)?;
                let steps: String = row.get(6)?;
                Ok(KeptWaiting {
                    item_id: row.get(0)?,
                    text: row.get(1)?,
                    since: row.get(2)?,
                    act: kind.zip(target),
                    options: serde_json::from_str(&options).unwrap_or_default(),
                    pictures: row.get(8)?,
                    steps: serde_json::from_str(&steps).unwrap_or_default(),
                    approves: row.get(7)?,
                    artifact: row.get(9)?,
                    act_on: row.get(10)?,
                    read: row.get(11)?,
                    about_jobs: jobs_of(&row.get::<_, String>(12)?),
                    area: row.get(13)?,
                })
            })
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        rows.collect::<Result<_, _>>()
            .map_err(fault(doing))
            .map_err(WriteError::Database)
    }

    /// Replace a session's whole list. An empty one clears it.
    pub fn replace_waiting_for(
        &mut self,
        session_id: &str,
        items: &[KeptWaiting],
    ) -> Result<(), WriteError> {
        let doing = "keeping what a job waits on";
        let kept = (|| {
            let transaction = self.conn.transaction()?;
            // An item the agent dropped closes, and the first mate's reading of it goes; one whose id stays keeps it.
            let before: Vec<String> = transaction
                .prepare("SELECT item_id FROM session_waiting WHERE session_id = ?1")?
                .query_map([session_id], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
            for gone in before.iter().filter(|id| !items.iter().any(|item| &item.item_id == *id)) {
                transaction.execute(READING_DROPPED, params![session_id, gone])?;
            }
            transaction.execute("DELETE FROM session_waiting WHERE session_id = ?1", [session_id])?;
            for (position, item) in items.iter().enumerate() {
                transaction.execute(
                    "INSERT INTO session_waiting
                     (session_id, position, item_id, text, since, act_kind, act_target, options, steps, approves, pictures, artifact, act_on, reading, about_jobs, area)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
                    params![
                        session_id,
                        position as i64,
                        item.item_id,
                        item.text,
                        item.since,
                        item.act.as_ref().map(|(kind, _)| kind),
                        item.act.as_ref().map(|(_, target)| target),
                        serde_json::to_string(&item.options).unwrap_or_else(|_| "[]".into()),
                        serde_json::to_string(&item.steps).unwrap_or_else(|_| "[]".into()),
                        item.approves,
                        item.pictures,
                        item.artifact,
                        item.act_on,
                        item.read,
                        item.about_jobs.join("\n"),
                        item.area,
                    ],
                )?;
            }
            transaction.commit()
        })();
        kept.map_err(fault(doing)).map_err(WriteError::Database)
    }

    /// The item ids the person dismissed for good from a session's list.
    pub fn dismissed_waiting(&self, session_id: &str) -> Result<Vec<String>, WriteError> {
        let doing = "reading what was dismissed from a job's waiting list";
        let mut statement = self
            .conn
            .prepare("SELECT item_id FROM session_waiting_dismissed WHERE session_id = ?1")
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement
            .query_map([session_id], |row| row.get(0))
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        rows.collect::<Result<_, _>>()
            .map_err(fault(doing))
            .map_err(WriteError::Database)
    }

    /// When the session's agent said it was done, if it still stands. RFC3339.
    pub fn done_since(&self, session_id: &str) -> Result<Option<String>, WriteError> {
        self.conn
            .query_row(
                "SELECT since FROM session_done WHERE session_id = ?1",
                [session_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(fault("reading when a job said it was done"))
            .map_err(WriteError::Database)
    }

    /// What the agent said the Job achieved with `all_done`, if it gave a summary and the done stands.
    pub fn done_summary(&self, session_id: &str) -> Result<Option<String>, WriteError> {
        self.conn
            .query_row(
                "SELECT summary FROM session_done WHERE session_id = ?1",
                [session_id],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()
            .map(Option::flatten)
            .map_err(fault("reading what a job said it achieved"))
            .map_err(WriteError::Database)
    }

    /// Keep that the agent said it was done at `since`. **A second call keeps the first** `since`, so
    /// the callout does not move under the person; a later non-empty `summary` replaces the kept one.
    pub fn keep_done(&mut self, session_id: &str, since: &str, summary: Option<&str>) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT INTO session_done (session_id, since, summary) VALUES (?1, ?2, ?3)
                 ON CONFLICT(session_id) DO UPDATE SET summary = COALESCE(excluded.summary, summary)",
                params![session_id, since, summary],
            )
            .map(|_| ())
            .map_err(fault("keeping that a job said it was done"))
            .map_err(WriteError::Database)
    }

    /// The running summary of what a hosted Job has done, if one was written.
    pub fn so_far(&self, session_id: &str) -> Result<Option<String>, WriteError> {
        self.conn
            .query_row("SELECT text FROM session_so_far WHERE session_id = ?1", [session_id], |row| row.get(0))
            .optional()
            .map_err(fault("reading what a job has done so far"))
            .map_err(WriteError::Database)
    }

    /// Keep the running summary, replacing the last. `at` is RFC3339.
    pub fn keep_so_far(&mut self, session_id: &str, text: &str, at: &str) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT INTO session_so_far (session_id, text, at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(session_id) DO UPDATE SET text = excluded.text, at = excluded.at",
                params![session_id, text, at],
            )
            .map(|_| ())
            .map_err(fault("keeping what a job has done so far"))
            .map_err(WriteError::Database)
    }

    /// Forget that the agent said it was done. Whether there was anything to forget.
    pub fn clear_done(&mut self, session_id: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("DELETE FROM session_done WHERE session_id = ?1", [session_id])
            .map(|gone| gone > 0)
            .map_err(fault("clearing that a job said it was done"))
            .map_err(WriteError::Database)
    }

    /// How the session's last turn ended, while nothing has followed it: when, and the end of what
    /// the agent last said. RFC3339.
    pub fn turn_end(&self, session_id: &str) -> Result<Option<(String, String)>, WriteError> {
        self.conn
            .query_row(
                "SELECT ended_at, said FROM session_turn_end WHERE session_id = ?1",
                [session_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(fault("reading how a job's turn ended"))
            .map_err(WriteError::Database)
    }

    /// Whether the turn end that stands put a question card to the person: its reply asks nothing more.
    pub fn turn_end_carded(&self, session_id: &str) -> Result<bool, WriteError> {
        self.conn
            .query_row("SELECT carded FROM session_turn_end WHERE session_id = ?1", [session_id], |row| row.get::<_, i64>(0))
            .optional()
            .map(|carded| carded.is_some_and(|one| one != 0))
            .map_err(fault("reading how a job's turn ended"))
            .map_err(WriteError::Database)
    }

    /// Keep that a turn ended at `ended_at` on `said`, and whether it put a question card to the person
    /// (`carded`), in place of any earlier one. **The first reply after a tell** is marked on the tell,
    /// which is the one reply read for a refusal of it.
    pub fn keep_turn_end(&mut self, session_id: &str, ended_at: &str, said: &str, carded: bool) -> Result<(), WriteError> {
        let kept = (|| {
            let transaction = self.conn.transaction()?;
            transaction.execute(
                "INSERT INTO session_turn_end (session_id, ended_at, said, carded) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (session_id) DO UPDATE SET ended_at = ?2, said = ?3, carded = ?4",
                params![session_id, ended_at, said, carded],
            )?;
            transaction.execute(
                "UPDATE session_tells SET first_end = ?2 WHERE session_id = ?1 AND first_end IS NULL AND at < ?2",
                params![session_id, ended_at],
            )?;
            transaction.commit()
        })();
        kept.map_err(fault("keeping how a job's turn ended")).map_err(WriteError::Database)
    }

    /// Forget how the last turn ended: the person spoke or another turn began. Whether there was anything.
    pub fn clear_turn_end(&mut self, session_id: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("DELETE FROM session_turn_end WHERE session_id = ?1", [session_id])
            .map(|gone| gone > 0)
            .map_err(fault("forgetting how a job's turn ended"))
            .map_err(WriteError::Database)
    }

    /// The items the person closed from a session's list, newest first.
    pub fn closed_waiting(&self, session_id: &str) -> Result<Vec<KeptClosed>, WriteError> {
        let doing = "reading what was closed from a job's waiting list";
        let mut statement = self
            .conn
            .prepare(
                "SELECT item_id, text, source, act_kind, act_target, options, steps, since, closed_at, approves, pictures, artifact, act_on, reading, about_jobs, area
                 FROM session_waiting_dismissed WHERE session_id = ?1 AND closed_at IS NOT NULL
                 ORDER BY closed_at DESC, rowid DESC",
            )
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement
            .query_map([session_id], |row| {
                let kind: Option<String> = row.get(3)?;
                let target: Option<String> = row.get(4)?;
                let options: String = row.get(5)?;
                let steps: String = row.get(6)?;
                Ok(KeptClosed {
                    item_id: row.get(0)?,
                    text: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    source: row.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    act: kind.zip(target),
                    options: serde_json::from_str(&options).unwrap_or_default(),
                    steps: serde_json::from_str(&steps).unwrap_or_default(),
                    since: row.get::<_, Option<String>>(7)?.unwrap_or_default(),
                    closed_at: row.get(8)?,
                    approves: row.get(9)?,
                    pictures: row.get(10)?,
                    artifact: row.get(11)?,
                    act_on: row.get(12)?,
                    read: row.get(13)?,
                    about_jobs: jobs_of(&row.get::<_, String>(14)?),
                    area: row.get(15)?,
                })
            })
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        rows.collect::<Result<_, _>>()
            .map_err(fault(doing))
            .map_err(WriteError::Database)
    }

    /// Keep an item whole as the person closes it, and dismiss its id if it was not. A second close of the
    /// same id keeps the later one. Only the newest [`CLOSED_KEPT`] stay listed; the rest stay dismissed.
    pub fn keep_closed_waiting(&mut self, session_id: &str, closed: &KeptClosed) -> Result<(), WriteError> {
        let doing = "keeping an item the person closed";
        let kept = (|| {
            let transaction = self.conn.transaction()?;
            transaction.execute(
                "INSERT INTO session_waiting_dismissed
                 (session_id, item_id, text, source, act_kind, act_target, options, steps, since, closed_at, approves, pictures, artifact, act_on, reading, about_jobs, area)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
                 ON CONFLICT (session_id, item_id) DO UPDATE SET
                 text = ?3, source = ?4, act_kind = ?5, act_target = ?6, options = ?7, steps = ?8, since = ?9, closed_at = ?10,
                 approves = ?11, pictures = ?12, artifact = ?13, act_on = ?14, reading = ?15, about_jobs = ?16, area = ?17",
                params![
                    session_id,
                    closed.item_id,
                    closed.text,
                    closed.source,
                    closed.act.as_ref().map(|(kind, _)| kind),
                    closed.act.as_ref().map(|(_, target)| target),
                    serde_json::to_string(&closed.options).unwrap_or_else(|_| "[]".into()),
                    serde_json::to_string(&closed.steps).unwrap_or_else(|_| "[]".into()),
                    closed.since,
                    closed.closed_at,
                    closed.approves,
                    closed.pictures,
                    closed.artifact,
                    closed.act_on,
                    closed.read,
                    closed.about_jobs.join("\n"),
                    closed.area,
                ],
            )?;
            transaction.execute(READING_DROPPED, params![session_id, closed.item_id])?;
            transaction.execute(
                "UPDATE session_waiting_dismissed SET closed_at = NULL
                 WHERE session_id = ?1 AND closed_at IS NOT NULL AND rowid NOT IN (
                     SELECT rowid FROM session_waiting_dismissed WHERE session_id = ?1 AND closed_at IS NOT NULL
                     ORDER BY closed_at DESC, rowid DESC LIMIT ?2)",
                params![session_id, CLOSED_KEPT],
            )?;
            transaction.commit()
        })();
        kept.map_err(fault(doing)).map_err(WriteError::Database)
    }

    /// Reopen a closed item: let its id wait again, and put an agent's own item back at the end of its
    /// list from `restore` unless the list holds it already.
    pub fn reopen_waiting(
        &mut self,
        session_id: &str,
        item_id: &str,
        restore: Option<&KeptWaiting>,
    ) -> Result<(), WriteError> {
        let doing = "reopening an item the person closed";
        let kept = (|| {
            let transaction = self.conn.transaction()?;
            transaction.execute(
                "DELETE FROM session_waiting_dismissed WHERE session_id = ?1 AND item_id = ?2",
                params![session_id, item_id],
            )?;
            if let Some(item) = restore {
                let held: i64 = transaction.query_row(
                    "SELECT COUNT(*) FROM session_waiting WHERE session_id = ?1 AND item_id = ?2",
                    params![session_id, item_id],
                    |row| row.get(0),
                )?;
                if held == 0 {
                    transaction.execute(
                        "INSERT INTO session_waiting
                         (session_id, position, item_id, text, since, act_kind, act_target, options, steps, approves, pictures, artifact, act_on, reading, about_jobs, area)
                         VALUES (?1, (SELECT COALESCE(MAX(position) + 1, 0) FROM session_waiting WHERE session_id = ?1),
                                 ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                        params![
                            session_id,
                            item.item_id,
                            item.text,
                            item.since,
                            item.act.as_ref().map(|(kind, _)| kind),
                            item.act.as_ref().map(|(_, target)| target),
                            serde_json::to_string(&item.options).unwrap_or_else(|_| "[]".into()),
                            serde_json::to_string(&item.steps).unwrap_or_else(|_| "[]".into()),
                            item.approves,
                            item.pictures,
                            item.artifact,
                            item.act_on,
                            item.read,
                            item.about_jobs.join("\n"),
                            item.area,
                        ],
                    )?;
                }
            }
            transaction.commit()
        })();
        kept.map_err(fault(doing)).map_err(WriteError::Database)
    }

    /// Let a dismissed id wait again. Where it was not dismissed, nothing happens.
    pub fn restore_waiting(&mut self, session_id: &str, item_id: &str) -> Result<(), WriteError> {
        self.conn
            .execute(
                "DELETE FROM session_waiting_dismissed WHERE session_id = ?1 AND item_id = ?2",
                params![session_id, item_id],
            )
            .map(|_| ())
            .map_err(fault("letting a dismissed item wait again"))
            .map_err(WriteError::Database)
    }

    /// Every Approve he pressed on an item asking for his approval, oldest first.
    pub fn waiting_approvals(&self, session_id: &str) -> Result<Vec<KeptApproval>, WriteError> {
        let doing = "reading what he approved from a job's waiting list";
        let mut statement = self
            .conn
            .prepare("SELECT item_id, text, at, raised_at FROM session_waiting_approvals WHERE session_id = ?1 ORDER BY at, rowid")
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement
            .query_map([session_id], |row| Ok(KeptApproval { item_id: row.get(0)?, text: row.get(1)?, at: row.get(2)?, raised_at: row.get(3)? }))
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        rows.collect::<Result<_, _>>()
            .map_err(fault(doing))
            .map_err(WriteError::Database)
    }

    /// Keep an Approve he gave where no waiting item stands to dismiss, such as his looks-good on a Ready to
    /// try card. A gate reads it as it reads any other.
    pub fn keep_approval(&self, session_id: &str, approval: &KeptApproval) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT OR IGNORE INTO session_waiting_approvals (session_id, item_id, text, at, raised_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![session_id, approval.item_id, approval.text, approval.at, approval.raised_at],
            )
            .map(|_| ())
            .map_err(fault("keeping his approval of a preview"))
            .map_err(WriteError::Database)
    }

    /// Dismiss an item he approved, keeping the Approve in the same write, so a gate never reads the
    /// item gone without it.
    pub fn approve_waiting(&mut self, session_id: &str, approval: &KeptApproval) -> Result<(), WriteError> {
        let doing = "keeping his approval of what a job waits on";
        let kept = (|| {
            let transaction = self.conn.transaction()?;
            transaction.execute(
                "INSERT OR IGNORE INTO session_waiting_approvals (session_id, item_id, text, at, raised_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![session_id, approval.item_id, approval.text, approval.at, approval.raised_at],
            )?;
            transaction.execute(
                "INSERT OR IGNORE INTO session_waiting_dismissed (session_id, item_id) VALUES (?1, ?2)",
                params![session_id, approval.item_id],
            )?;
            transaction.execute(
                "DELETE FROM session_waiting WHERE session_id = ?1 AND item_id = ?2",
                params![session_id, approval.item_id],
            )?;
            transaction.execute(READING_DROPPED, params![session_id, approval.item_id])?;
            transaction.commit()
        })();
        kept.map_err(fault(doing)).map_err(WriteError::Database)
    }

    /// Dismiss an item for good: its id is kept, and the agent's item under it is removed.
    pub fn dismiss_waiting(&mut self, session_id: &str, item_id: &str) -> Result<(), WriteError> {
        let doing = "dismissing what a job waits on";
        let kept = (|| {
            let transaction = self.conn.transaction()?;
            transaction.execute(
                "INSERT OR IGNORE INTO session_waiting_dismissed (session_id, item_id) VALUES (?1, ?2)",
                params![session_id, item_id],
            )?;
            transaction.execute(
                "DELETE FROM session_waiting WHERE session_id = ?1 AND item_id = ?2",
                params![session_id, item_id],
            )?;
            transaction.execute(READING_DROPPED, params![session_id, item_id])?;
            transaction.commit()
        })();
        kept.map_err(fault(doing)).map_err(WriteError::Database)
    }

    /// The first mate's readings of a session's asks. Some may be of asks no longer open, which a reader leaves out.
    pub fn first_mate_readings(&self, session_id: &str) -> Result<Vec<KeptFirstMateReading>, WriteError> {
        let doing = "reading the first mate's readings of a job's asks";
        let mut statement = self
            .conn
            .prepare("SELECT item_id, reading, about_jobs, area, at FROM session_waiting_first_mate WHERE session_id = ?1")
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement
            .query_map([session_id], |row| {
                Ok(KeptFirstMateReading { item_id: row.get(0)?, read: row.get(1)?, about_jobs: jobs_of(&row.get::<_, String>(2)?), area: row.get(3)?, at: row.get(4)? })
            })
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        rows.collect::<Result<_, _>>().map_err(fault(doing)).map_err(WriteError::Database)
    }

    /// Keep the first mate's reading of one ask, in place of any it gave before.
    pub fn keep_first_mate_reading(&mut self, session_id: &str, reading: &KeptFirstMateReading) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT INTO session_waiting_first_mate (session_id, item_id, reading, about_jobs, area, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (session_id, item_id) DO UPDATE SET reading = ?3, about_jobs = ?4, area = ?5, at = ?6",
                params![session_id, reading.item_id, reading.read, reading.about_jobs.join("\n"), reading.area, reading.at],
            )
            .map(|_| ())
            .map_err(fault("keeping the first mate's reading of a job's ask"))
            .map_err(WriteError::Database)
    }
}
