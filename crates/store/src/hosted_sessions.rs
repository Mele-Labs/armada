//! What a session Fleet hosts keeps beside its ledger row: how it was started,
//! whether its process has run, the slot it leased, and its thread.
//! `docs/concepts/session.md`.
//!
//! **A row of the thread is opaque here.** The wire's row is Fleet's to encode
//! and decode; the store keeps it whole, in order, and replaces one by its id.

use rusqlite::{params, OptionalExtension};

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One hosted session's own facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptHosting {
    pub session_id: String,
    pub manifest_id: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// `ask`, `auto`, `accept_edits` or `plan`.
    pub mode: String,
    /// Whether the agent's process has ever started.
    pub ran: bool,
    pub lease_slot: Option<u32>,
    pub lease_branch: Option<String>,
    /// The session whose conversation this one began as a copy of. Read until
    /// the process has run, after which the session resumes its own.
    pub fork_of: Option<String>,
    /// Started on your words: it may call what only such a Job may. Only Bridge sets it.
    pub on_your_words: bool,
    /// Started by Setup (`start_session`'s `root`), so it keeps writing the repository's
    /// setup files in the checkout after its Manifest is served.
    pub setup: bool,
    /// The workflow id the Session runs under. `None` is a custom Session.
    pub workflow: Option<String>,
    /// The fields the proposer picked and the person has not changed since, comma separated:
    /// `title`, `workflow`, `model`, `effort`. Empty when none.
    pub proposed: String,
    /// The model the last turn started on, as that turn resolved it. `None` until a turn has
    /// started, so the first turn compares against nothing and tells nothing.
    pub turn_model: Option<String>,
    /// The effort the last turn started on. `None` is the CLI's own; read only where `turn_model` is.
    pub turn_effort: Option<String>,
    /// When the person paused the session: its slot is given back and its work is parked on
    /// `lease_branch`. `None` is not paused.
    pub paused_at: Option<String>,
    /// A resume is waiting for a slot. Read only where `paused_at` is.
    pub paused_resuming: bool,
    /// Auto land is on: Fleet turns on the forge's auto-merge for each pull request the session
    /// holds, as it attaches and when this is turned on.
    pub auto_land: bool,
    /// A Mod Job, started from Mod for modding Armada itself.
    pub mod_job: bool,
    /// The Job waits on its start card: no agent runs and a message is kept, until it begins.
    pub start_held: bool,
    /// The person set the workflow on the start card, None included: no default goes over it.
    pub workflow_chosen: bool,
    /// A Mod Job started from a Custom tab: the Job whose panes hold the tab, and the tab's id there. `None` on every other session.
    pub from_job: Option<String>,
    pub from_tab: Option<String>,
    /// A Mod Job started with the aim `instrument`: it builds an instrument for a bay of the console.
    pub mod_of_bay: bool,
    /// The project of his the Job was started for, by id. `None` is for none.
    pub project: Option<String>,
    /// A Side Job (`start_side_job`): it opens onto `t1` and its agent waits for the person.
    pub side_job: bool,
    /// The folder under the repository's root the Job's terminals open in, as `crates/fleet`. `None`
    /// is the root, or the slot's worktree once one is held.
    pub terminal_dir: Option<String>,
    /// The Operator's own session: one for each project, which has no repository, no slot and no Manifest.
    pub operator: bool,
    /// The agent CLI the person gave the Job, by its picked name. `None` is the machine's own.
    pub harness: Option<String>,
    /// When Start was pressed on the start card. `None` for a Job never held, or still held.
    pub start_pressed_at: Option<String>,
}

const COLUMNS: &str =
    "session_id, manifest_id, model, effort, mode, ran, lease_slot, lease_branch, fork_of, on_your_words, \
     setup, workflow, proposed, turn_model, turn_effort, paused_at, paused_resuming, auto_land, \
     mod_job, start_held, workflow_chosen, from_job, from_tab, mod_of_bay, project, side_job, terminal_dir, operator, harness, start_pressed_at";

fn kept(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptHosting> {
    Ok(KeptHosting {
        session_id: row.get(0)?,
        manifest_id: row.get(1)?,
        model: row.get(2)?,
        effort: row.get(3)?,
        mode: row.get(4)?,
        ran: row.get::<_, i64>(5)? != 0,
        lease_slot: row.get::<_, Option<i64>>(6)?.map(|slot| slot as u32),
        lease_branch: row.get(7)?,
        fork_of: row.get(8)?,
        on_your_words: row.get::<_, i64>(9)? != 0,
        setup: row.get::<_, i64>(10)? != 0,
        workflow: row.get(11)?,
        proposed: row.get(12)?,
        turn_model: row.get(13)?,
        turn_effort: row.get(14)?,
        paused_at: row.get(15)?,
        paused_resuming: row.get::<_, i64>(16)? != 0,
        auto_land: row.get::<_, i64>(17)? != 0,
        mod_job: row.get::<_, i64>(18)? != 0,
        start_held: row.get::<_, i64>(19)? != 0,
        workflow_chosen: row.get::<_, i64>(20)? != 0,
        from_job: row.get(21)?,
        from_tab: row.get(22)?,
        mod_of_bay: row.get::<_, i64>(23)? != 0,
        project: row.get(24)?,
        side_job: row.get::<_, i64>(25)? != 0,
        terminal_dir: row.get(26)?,
        operator: row.get::<_, i64>(27)? != 0,
        harness: row.get(28)?,
        start_pressed_at: row.get(29)?,
    })
}

impl Store {
    /// The model the most recent turn reported on this harness.
    pub fn effective_session_model(&self, session: &str, harness: &str) -> Result<Option<String>, WriteError> {
        self.conn.query_row(
            "SELECT model FROM session_effective_models WHERE session_id = ?1 AND harness = ?2",
            params![session, harness],
            |row| row.get(0),
        ).optional().map_err(fault("read the Job's effective model")).map_err(WriteError::Database)
    }

    /// Keep an observed model apart from the selected launch model.
    pub fn keep_effective_session_model(&mut self, session: &str, model: &str) -> Result<(), WriteError> {
        self.conn.execute(
            "INSERT INTO session_effective_models (session_id, harness, model)
                SELECT id, harness, ?2 FROM sessions WHERE id = ?1 AND harness != ?2
             ON CONFLICT(session_id, harness) DO UPDATE SET model = excluded.model
              WHERE session_effective_models.model != excluded.model",
            params![session, model],
        ).map_err(fault("keep the Job's effective model")).map_err(WriteError::Database)?;
        Ok(())
    }

    pub fn keep_hosting(&mut self, hosting: &KeptHosting) -> Result<(), WriteError> {
        self.conn
            .execute(
                &format!(
                    "INSERT OR REPLACE INTO hosted_sessions ({COLUMNS})
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30)"
                ),
                params![
                    hosting.session_id,
                    hosting.manifest_id,
                    hosting.model,
                    hosting.effort,
                    hosting.mode,
                    i64::from(hosting.ran),
                    hosting.lease_slot.map(i64::from),
                    hosting.lease_branch,
                    hosting.fork_of,
                    i64::from(hosting.on_your_words),
                    i64::from(hosting.setup),
                    hosting.workflow,
                    hosting.proposed,
                    hosting.turn_model,
                    hosting.turn_effort,
                    hosting.paused_at,
                    i64::from(hosting.paused_resuming),
                    i64::from(hosting.auto_land),
                    i64::from(hosting.mod_job),
                    i64::from(hosting.start_held),
                    i64::from(hosting.workflow_chosen),
                    hosting.from_job,
                    hosting.from_tab,
                    i64::from(hosting.mod_of_bay),
                    hosting.project,
                    i64::from(hosting.side_job),
                    hosting.terminal_dir,
                    i64::from(hosting.operator),
                    hosting.harness,
                    hosting.start_pressed_at,
                ],
            )
            .map(|_| ())
            .map_err(fault("keeping a hosted job"))
            .map_err(WriteError::Database)
    }

    pub fn hosting(&self, session_id: &str) -> Result<Option<KeptHosting>, WriteError> {
        self.conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM hosted_sessions WHERE session_id = ?1"),
                [session_id],
                kept,
            )
            .optional()
            .map_err(fault("reading a hosted job"))
            .map_err(WriteError::Database)
    }

    /// The newest Job started on your words in a repository, live or ended: the thread a scout
    /// reads for the source `thread`.
    pub fn latest_on_your_words_of(&self, manifest_id: &str) -> Result<Option<KeptHosting>, WriteError> {
        let columns = COLUMNS
            .split(", ")
            .map(|column| format!("h.{column}"))
            .collect::<Vec<_>>()
            .join(", ");
        self.conn
            .query_row(
                &format!(
                    "SELECT {columns} FROM hosted_sessions h JOIN sessions s ON s.id = h.session_id
                     WHERE h.on_your_words = 1 AND h.manifest_id = ?1
                     ORDER BY s.started_at DESC, s.id DESC LIMIT 1"
                ),
                [manifest_id],
                kept,
            )
            .optional()
            .map_err(fault("reading a repository's newest Job on your words"))
            .map_err(WriteError::Database)
    }

    /// Every hosted session, so a Fleet that restarts knows which ledger rows
    /// are its own.
    pub fn hostings(&self) -> Result<Vec<KeptHosting>, WriteError> {
        let doing = "reading the hosted jobs";
        let mut statement = self
            .conn
            .prepare(&format!("SELECT {COLUMNS} FROM hosted_sessions"))
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement
            .query_map([], kept)
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        rows.collect::<Result<_, _>>()
            .map_err(fault(doing))
            .map_err(WriteError::Database)
    }

    /// Every live Operator session, one per project: each hosting marked `operator` whose session has not ended, oldest first.
    pub fn live_operator_hostings(&self) -> Result<Vec<KeptHosting>, WriteError> {
        let doing = "reading the Operators' sessions";
        let columns = COLUMNS.split(", ").map(|column| format!("h.{column}")).collect::<Vec<_>>().join(", ");
        let mut statement = self
            .conn
            .prepare(&format!(
                "SELECT {columns} FROM hosted_sessions h JOIN sessions s ON s.id = h.session_id
                 WHERE h.operator = 1 AND s.state <> 'ended' ORDER BY s.started_at, s.id"
            ))
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement.query_map([], kept).map_err(fault(doing)).map_err(WriteError::Database)?;
        rows.collect::<Result<_, _>>().map_err(fault(doing)).map_err(WriteError::Database)
    }

    /// Every live Job started for `project`, the first mate's own session left out, oldest first.
    pub fn live_hostings_of_project(&self, project: &str) -> Result<Vec<KeptHosting>, WriteError> {
        let doing = "reading a project's Jobs";
        let columns = COLUMNS.split(", ").map(|column| format!("h.{column}")).collect::<Vec<_>>().join(", ");
        let mut statement = self
            .conn
            .prepare(&format!(
                "SELECT {columns} FROM hosted_sessions h JOIN sessions s ON s.id = h.session_id
                 WHERE h.project = ?1 AND h.operator = 0 AND s.state <> 'ended' ORDER BY s.started_at, s.id"
            ))
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement.query_map([project], kept).map_err(fault(doing)).map_err(WriteError::Database)?;
        rows.collect::<Result<_, _>>().map_err(fault(doing)).map_err(WriteError::Database)
    }

    /// `project`'s live Operator session, if one runs: the newest of its hostings.
    pub fn live_operator_hosting_of(&self, project: &str) -> Result<Option<KeptHosting>, WriteError> {
        Ok(self.live_operator_hostings()?.into_iter().rev().find(|hosting| hosting.project.as_deref() == Some(project)))
    }

    /// The newest Operator session, ended ones too: the one whose thread holds the last talk.
    pub fn newest_operator_hosting(&self) -> Result<Option<KeptHosting>, WriteError> {
        let columns = COLUMNS
            .split(", ")
            .map(|column| format!("h.{column}"))
            .collect::<Vec<_>>()
            .join(", ");
        self.conn
            .query_row(
                &format!(
                    "SELECT {columns} FROM hosted_sessions h JOIN sessions s ON s.id = h.session_id
                     WHERE h.operator = 1
                     ORDER BY s.started_at DESC, s.id DESC LIMIT 1"
                ),
                [],
                kept,
            )
            .optional()
            .map_err(fault("reading the Operator's newest session"))
            .map_err(WriteError::Database)
    }

    /// Keep the first turn of a Job on its start card. `false`, with nothing written, where one is
    /// kept already: the first to arrive is the first turn.
    pub fn keep_held_first_turn(&mut self, session_id: &str, body: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("INSERT OR IGNORE INTO held_first_turns (session_id, body) VALUES (?1, ?2)", params![session_id, body])
            .map(|changed| changed > 0)
            .map_err(fault("keeping a held job's first turn"))
            .map_err(WriteError::Database)
    }

    /// The first turn a Job on its start card keeps, if any.
    pub fn held_first_turn(&self, session_id: &str) -> Result<Option<String>, WriteError> {
        self.conn
            .query_row("SELECT body FROM held_first_turns WHERE session_id = ?1", [session_id], |row| row.get(0))
            .optional()
            .map_err(fault("reading a held job's first turn"))
            .map_err(WriteError::Database)
    }

    /// The first turn, taken: read and removed, so the press that begins the Job sends it once.
    pub fn take_held_first_turn(&mut self, session_id: &str) -> Result<Option<String>, WriteError> {
        let doing = "taking a held job's first turn";
        let taken: Option<String> = self
            .conn
            .query_row("DELETE FROM held_first_turns WHERE session_id = ?1 RETURNING body", [session_id], |row| row.get(0))
            .optional()
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        Ok(taken)
    }

    /// Keep a turn that reached a Job on its start card after its first, behind those kept already.
    pub fn keep_held_later_turn(&mut self, session_id: &str, body: &str) -> Result<(), WriteError> {
        self.conn
            .execute("INSERT INTO held_later_turns (session_id, body) VALUES (?1, ?2)", params![session_id, body])
            .map(|_| ())
            .map_err(fault("keeping a held job's later turn"))
            .map_err(WriteError::Database)
    }

    /// The later turns a Job on its start card keeps, oldest first.
    pub fn held_later_turns(&self, session_id: &str) -> Result<Vec<String>, WriteError> {
        let doing = "reading a held job's later turns";
        let mut statement = self
            .conn
            .prepare("SELECT body FROM held_later_turns WHERE session_id = ?1 ORDER BY seq")
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement.query_map([session_id], |row| row.get(0)).map_err(fault(doing)).map_err(WriteError::Database)?;
        rows.collect::<Result<_, _>>().map_err(fault(doing)).map_err(WriteError::Database)
    }

    /// The later turns a Job keeps, each one `amend` gives a new body for rewritten where it stands,
    /// so the order is kept. How many were rewritten.
    pub fn amend_held_later_turns(
        &mut self,
        session_id: &str,
        mut amend: impl FnMut(&str) -> Option<String>,
    ) -> Result<usize, WriteError> {
        let doing = "changing a held job's later turn";
        let kept: Vec<(i64, String)> = {
            let mut statement = self
                .conn
                .prepare("SELECT seq, body FROM held_later_turns WHERE session_id = ?1 ORDER BY seq")
                .map_err(fault(doing))
                .map_err(WriteError::Database)?;
            let rows = statement
                .query_map([session_id], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))
                .map_err(fault(doing))
                .map_err(WriteError::Database)?;
            rows.collect::<Result<_, _>>().map_err(fault(doing)).map_err(WriteError::Database)?
        };
        let mut rewritten = 0;
        for (seq, body) in kept {
            let Some(changed) = amend(&body) else { continue };
            self.conn
                .execute("UPDATE held_later_turns SET body = ?3 WHERE session_id = ?1 AND seq = ?2", params![session_id, seq, changed])
                .map_err(fault(doing))
                .map_err(WriteError::Database)?;
            rewritten += 1;
        }
        Ok(rewritten)
    }

    /// The later turns, taken: read and removed, oldest first, so the press that begins the Job sends them once.
    pub fn take_held_later_turns(&mut self, session_id: &str) -> Result<Vec<String>, WriteError> {
        let doing = "taking a held job's later turns";
        let mut statement = self
            .conn
            .prepare("DELETE FROM held_later_turns WHERE session_id = ?1 RETURNING seq, body")
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement
            .query_map([session_id], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let mut taken: Vec<(i64, String)> = rows.collect::<Result<_, _>>().map_err(fault(doing)).map_err(WriteError::Database)?;
        taken.sort_by_key(|(seq, _)| *seq);
        Ok(taken.into_iter().map(|(_, body)| body).collect())
    }

    /// Put a row on the end of a thread, or replace the one of the same id.
    pub fn keep_session_row(
        &mut self,
        session_id: &str,
        row_id: &str,
        body: &str,
    ) -> Result<(), WriteError> {
        let doing = "keeping a job row";
        let replaced = self
            .conn
            .execute(
                "UPDATE session_rows SET body = ?3 WHERE session_id = ?1 AND row_id = ?2",
                params![session_id, row_id, body],
            )
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        if replaced > 0 {
            return Ok(());
        }
        self.conn
            .execute(
                "INSERT INTO session_rows (session_id, seq, row_id, body)
                 VALUES (?1, (SELECT COALESCE(MAX(seq), 0) + 1 FROM session_rows
                              WHERE session_id = ?1), ?2, ?3)",
                params![session_id, row_id, body],
            )
            .map(|_| ())
            .map_err(fault(doing))
            .map_err(WriteError::Database)
    }

    /// A session's thread, oldest first.
    pub fn session_rows(&self, session_id: &str) -> Result<Vec<String>, WriteError> {
        let doing = "reading a job's thread";
        let mut statement = self
            .conn
            .prepare("SELECT body FROM session_rows WHERE session_id = ?1 ORDER BY seq")
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement
            .query_map([session_id], |row| row.get::<_, String>(0))
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        rows.collect::<Result<_, _>>()
            .map_err(fault(doing))
            .map_err(WriteError::Database)
    }
}

/// A terminal session's question, as the store keeps it. **Opaque here**, as a
/// row of the thread is: Fleet encodes and decodes the JSON.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptTerminalAsk {
    pub call: String,
    pub asking: String,
    pub in_flight: String,
    pub answer: Option<String>,
}

impl Store {
    /// Keep a session's question, replacing the last it asked.
    pub fn keep_terminal_ask(
        &mut self,
        session_id: &str,
        ask: &KeptTerminalAsk,
    ) -> Result<(), WriteError> {
        let doing = "keeping a terminal job's question";
        self.conn
            .execute(
                "INSERT OR REPLACE INTO terminal_asks (session_id, call, asking, in_flight, answer)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![session_id, ask.call, ask.asking, ask.in_flight, ask.answer],
            )
            .map(|_| ())
            .map_err(fault(doing))
            .map_err(WriteError::Database)
    }

    pub fn terminal_ask(&self, session_id: &str) -> Result<Option<KeptTerminalAsk>, WriteError> {
        let doing = "reading a terminal job's question";
        self.conn
            .query_row(
                "SELECT call, asking, in_flight, answer FROM terminal_asks WHERE session_id = ?1",
                [session_id],
                |row| {
                    Ok(KeptTerminalAsk {
                        call: row.get(0)?,
                        asking: row.get(1)?,
                        in_flight: row.get(2)?,
                        answer: row.get(3)?,
                    })
                },
            )
            .optional()
            .map_err(fault(doing))
            .map_err(WriteError::Database)
    }

    /// Keep the answer to the question `call` named. False where that question
    /// is no longer the session's.
    pub fn answer_terminal_ask(
        &mut self,
        session_id: &str,
        call: &str,
        answer: &str,
    ) -> Result<bool, WriteError> {
        let doing = "keeping the answer to a terminal job's question";
        self.conn
            .execute(
                "UPDATE terminal_asks SET answer = ?3 WHERE session_id = ?1 AND call = ?2",
                params![session_id, call, answer],
            )
            .map(|changed| changed > 0)
            .map_err(fault(doing))
            .map_err(WriteError::Database)
    }

    pub fn drop_terminal_ask(&mut self, session_id: &str) -> Result<(), WriteError> {
        let doing = "dropping a terminal job's question";
        self.conn
            .execute("DELETE FROM terminal_asks WHERE session_id = ?1", [session_id])
            .map(|_| ())
            .map_err(fault(doing))
            .map_err(WriteError::Database)
    }
}
