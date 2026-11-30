//! What a UAT session asks the person before it changes its round's environment, and the changes the round logs.
//! `docs/practices/protocol/uat-rounds.md`.
//!
//! **Only the newest session of a round not signed off asks**, on its own Needs you. A run of an allowed command asks
//! every time; a request that writes asks once a session. Each ask is kept in the store and derived on every read, so
//! a restart keeps it. Every command Fleet runs on his Allow and every write sent is logged on the round as a change,
//! which the session then says how it put back.

use std::sync::Arc;
use std::time::Duration;

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use api::Refusal;
use ipc::{
    Instant, RecordEnvironmentChange, RunAllowedCommand, SessionId, SessionRecord, UatAsked, UatRound, WaitingAct, WaitingActKind, WaitingItem, WaitingOption, WaitingSource,
    WireError,
};
use store::{uat_ask_standing as standing, KeptEnvironmentChange, KeptUatAsk, NewUatAsk, SessionState, Store};

use super::test_cases::Writer;
use crate::daemon::Fleet;
use crate::requesting::{cut, round_environment, RoundWrite, RoundWrites, ROW_CAP};
use crate::session_host::waiting::SESSION_WAITING_EMPTY;
use crate::uat_rounds::{change_said, ChangeSaid, RoundRefused};

/// The id of an item asking to run an allowed command: `uat_command:<row id>`.
pub(crate) const UAT_COMMAND: &str = "uat_command:";
/// The id of an item asking to send a write: `uat_write:<row id>`.
pub(crate) const UAT_WRITE: &str = "uat_write:";
/// Choice 0 allows, choice 1 refuses.
const ALLOW: u32 = 0;
const REFUSE: u32 = 1;
/// The caller is not the newest live session of a round not signed off. A 422.
const NOT_RUNNING: &str = "fleet.uat_session_not_running";
/// The environment allows no command of that name. A 422.
const COMMAND_UNKNOWN: &str = "fleet.uat_command_unknown";
/// A write he has not allowed for this session: asked, and not sent. A 409.
const WRITE_ASKED: &str = "fleet.uat_write_unallowed";
/// How long an allowed command may run.
const ALLOWED_COMMAND_TIMEOUT: Duration = Duration::from_secs(600);

fn option(label: &str, description: String) -> WaitingOption {
    WaitingOption { label: label.to_string(), description: Some(description), picture: None }
}

fn ask_item(ask: &KeptUatAsk) -> WaitingItem {
    let (id, source, text, options) = match ask.ask.kind.as_str() {
        standing::COMMAND => (
            format!("{UAT_COMMAND}{}", ask.id),
            WaitingSource::UatCommand,
            format!("Run {} against {}?", ask.ask.key, ask.ask.environment),
            vec![
                option("Allow", format!("Fleet runs `{}` once in your login shell and tells the session what it printed.", ask.ask.what)),
                option("Refuse", String::from("Nothing runs.")),
            ],
        ),
        _ => (
            format!("{UAT_WRITE}{}", ask.id),
            WaitingSource::UatWrite,
            format!("Send {} to {} during this session?", ask.ask.what, ask.ask.environment),
            vec![
                option("Allow", String::from("Fleet sends this request whenever the session sends it, until the session ends.")),
                option("Refuse", String::from("Nothing is sent, and the next send asks again.")),
            ],
        ),
    };
    WaitingItem {
        order: 0,
        why: String::new(),
        approves: false,
        act: Some(WaitingAct { kind: WaitingActKind::Answer, target: id.clone(), on: None }),
        id,
        text,
        since: Instant::carried(&ask.ask.raised_at),
        source,
        options,
        steps: Vec::new(),
        place: None,
        confirmed: false,
        holders: Vec::new(),
        creating_since: None,
        create_refused: None,
        operator_read: None,
        artifact: None,
        goal_met: None,
    }
}

/// The items for the asks standing on a Job, oldest first.
pub(crate) fn uat_ask_items(asks: &[KeptUatAsk]) -> Vec<WaitingItem> {
    asks.iter().filter(|ask| ask.state == standing::ASKED).map(ask_item).collect()
}

fn row_of(item: &str) -> Option<i64> {
    item.strip_prefix(UAT_COMMAND).or_else(|| item.strip_prefix(UAT_WRITE))?.parse().ok()
}

/// Why a write was not sent.
fn write_words(what: &str, environment: &str, asked: bool) -> String {
    match asked {
        true => format!(
            "`{what}` writes to {environment}, and the owner has not allowed it during this session. Nothing was sent. \
             Fleet asked him on this Job's Needs you, and tells you his answer."
        ),
        false => format!("`{what}` writes to {environment}, and the owner has not allowed it during this session. Nothing was sent."),
    }
}

/// What the agent is told of his answer to an ask that is not a command he allowed.
fn answered_words(ask: &NewUatAsk, allowed: bool) -> String {
    match (ask.kind.as_str(), allowed) {
        (standing::COMMAND, _) => format!("Fleet: the owner refused to run `{}` against {}. Nothing ran. Asking again asks him again.", ask.key, ask.environment),
        (_, true) => format!("Fleet: the owner allowed `{}` to {} for the rest of this session. Send it again.", ask.what, ask.environment),
        (_, false) => format!("Fleet: the owner refused `{}` to {}. Nothing was sent, and sending it again asks him again.", ask.what, ask.environment),
    }
}

/// What a session is told of a change the round logged.
fn logged_words(round: &str, change: i64) -> String {
    format!("Kept as change {change} of UAT round `{round}`: say how it was put back with `record_environment_change`, `change` {change}.")
}

/// What the agent is told of a command he allowed, and what it printed.
fn ran_words(ask: &NewUatAsk, ran: &Result<adapter_traits::Printed, String>, change: Option<i64>) -> String {
    let mut text = format!("Fleet: the owner allowed `{}`, and Fleet ran `{}` against {}", ask.key, ask.what, ask.environment);
    match ran {
        Ok(printed) => {
            let code = printed.code.map_or_else(|| String::from("a signal"), |code| code.to_string());
            text.push_str(&format!(": it exited {code}."));
            for (named, said) in [("It printed", &printed.out), ("Its errors", &printed.err)] {
                if said.trim().is_empty() {
                    continue;
                }
                let (said, was_cut) = cut(said, ROW_CAP);
                text.push_str(&format!("\n{named}{}:\n{}", if was_cut { ", cut" } else { "" }, crate::session_running::fenced(&said)));
            }
        }
        Err(why) => text.push_str(&format!(", and it did not finish: {why}.")),
    }
    if let Some(change) = change {
        text.push('\n');
        text.push_str(&logged_words(&ask.round, change));
    }
    text
}

impl<H, V, W> Fleet<H, V, W>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    /// The round `job` is the newest session of, where the round is not signed off and the Job has not ended.
    fn session_round(&self, store: &Store, job: &str) -> Result<Option<UatRound>, Refusal> {
        let Some(id) = store.uat_round_of_newest_session(job).map_err(|why| self.ledger_fault(why))? else { return Ok(None) };
        let live = store.session(job).map_err(|why| self.ledger_fault(why))?.is_some_and(|one| one.state != SessionState::Ended);
        match live {
            true => self.round_read(store, &id).map(Some),
            false => Ok(None),
        }
    }

    /// What `job` may write to its round's environment, where it is the newest live session of a round in `root`.
    pub(crate) async fn round_writes_of(&self, root: &str, job: &str) -> Option<RoundWrites> {
        let (round, allowed) = {
            let store = self.store().lock().await;
            let round = self.session_round(&store, job).ok().flatten().filter(|round| round.repository == root)?;
            let allowed = store.uat_writes_allowed(job).ok()?.into_iter().collect();
            (round, allowed)
        };
        let environments = self.round_environments(root, Some(job)).await.unwrap_or_default();
        let hosts = environments.iter().find(|one| one.name == round.environment).map(crate::requesting::site_hosts).unwrap_or_default();
        Some(RoundWrites { round: round.id, environment: round.environment, allowed, hosts })
    }

    /// The refusal of a write he has not allowed, asking him on `job`'s Needs you.
    pub(crate) async fn uat_write_asked(&self, job: Option<&str>, round: &str, environment: &str, write: &RoundWrite) -> Refusal {
        let asked = match job {
            Some(job) => {
                let ask = NewUatAsk {
                    round: round.to_string(),
                    session_id: job.to_string(),
                    kind: standing::WRITE.to_string(),
                    key: write.key.clone(),
                    what: write.what.clone(),
                    ran: write.ran.clone().unwrap_or_default(),
                    environment: environment.to_string(),
                    raised_at: self.now().as_str().to_string(),
                };
                let kept = self.store().lock().await.ask_uat(&ask);
                if kept.as_ref().is_ok_and(|(_, new)| *new) {
                    self.published_hosted(job).await.ok();
                }
                kept.is_ok()
            }
            None => false,
        };
        Refusal::IllegalMove(WireError::raised(WRITE_ASKED, write_words(&write.what, environment, asked), self.run_id()))
    }

    /// Log a write `job` sent its round's environment, and answer what the session is told of it. **Best effort**: the
    /// request went whether or not the log took it.
    pub(crate) async fn uat_write_kept(&self, job: &str, round: &str, write: &RoundWrite) -> Option<String> {
        let change = KeptEnvironmentChange {
            id: 0,
            session_id: job.to_string(),
            what: write.what.clone(),
            ran: write.ran.clone().unwrap_or_default(),
            put_back: String::new(),
            at: self.now().as_str().to_string(),
        };
        let id = self.store().lock().await.keep_environment_change(round, &change).ok()?;
        Some(logged_words(round, id))
    }

    /// `run_allowed_command`: asks him on the session's Needs you and answers at once.
    pub(super) async fn allowed_command_asked(&self, caller: Option<api::Caller>, run: RunAllowedCommand) -> Result<UatAsked, Refusal> {
        let not_running = || self.hosted_refusal(NOT_RUNNING, "only the newest session job of a UAT round that is not signed off runs an allowed command");
        let (job, round) = {
            let store = self.store().lock().await;
            let Writer::Job(job) = self.case_writer(&store, caller, run.session_id.as_ref())? else { return Err(not_running()) };
            let round = self.session_round(&store, &job)?.ok_or_else(not_running)?;
            (job, round)
        };
        let environments = self.round_environments(&round.repository, Some(&job)).await?;
        let environment = round_environment(&environments, &round.environment).map_err(|why| self.round_refused(RoundRefused::Environment(why)))?;
        let name = run.name.trim();
        let Some(allowed) = environment.allowed.iter().find(|one| one.name == name) else {
            let names: Vec<String> = environment.allowed.iter().map(|one| format!("`{}`", one.name)).collect();
            let listed = if names.is_empty() { String::from("none") } else { names.join(", ") };
            return Err(self.hosted_refusal(COMMAND_UNKNOWN, &format!("{} allows no command `{name}`; it allows {listed}", environment.name)));
        };
        let ask = NewUatAsk {
            round: round.id.clone(),
            session_id: job.clone(),
            kind: standing::COMMAND.to_string(),
            key: allowed.name.clone(),
            what: allowed.command.clone(),
            ran: allowed.name.clone(),
            environment: environment.name.clone(),
            raised_at: self.now().as_str().to_string(),
        };
        let (row, new) = self.store().lock().await.ask_uat(&ask).map_err(|why| self.ledger_fault(why))?;
        if new {
            self.published_hosted(&job).await.ok();
        }
        let said = match new {
            true => format!("Fleet asked the owner on this Job's Needs you to run `{name}` against {}. Nothing has run; Fleet tells you his answer.", environment.name),
            false => format!("The owner has not answered the last ask to run `{name}`. Nothing has run; Fleet tells you his answer."),
        };
        Ok(UatAsked { round: round.id, item: format!("{UAT_COMMAND}{row}"), said })
    }

    /// `answer_waiting` on a `uat_command` or `uat_write` item. **Settled in the store first**: a second answer finds it
    /// settled, a 409. An allowed command runs after the answer, and the agent is told what it printed.
    pub(crate) async fn uat_ask_chosen(self: &Arc<Self>, session: &str, item: &str, choice: Option<u32>) -> Result<SessionRecord, Refusal> {
        let allow = match choice {
            Some(ALLOW) => true,
            Some(REFUSE) => false,
            _ => return Err(self.hosted_refusal(SESSION_WAITING_EMPTY, "an ask before a UAT session changes its environment is answered by choosing Allow or Refuse")),
        };
        let row = row_of(item).ok_or_else(|| self.settled_already())?;
        let at = self.now().as_str().to_string();
        let settled = {
            let mut store = self.store().lock().await;
            // The row must be this Job's: an id from another Job's list settles nothing here.
            let ask = store.uat_ask(row).map_err(|why| self.ledger_fault(why))?.filter(|one| one.ask.session_id == session);
            match ask {
                None => None,
                Some(ask) => {
                    let state = if allow { standing::ALLOWED } else { standing::REFUSED };
                    store.answer_uat_ask(row, state, &at).map_err(|why| self.ledger_fault(why))?.then_some(ask.ask)
                }
            }
        };
        let Some(ask) = settled else { return Err(self.settled_already()) };
        match (ask.kind.as_str(), allow) {
            (standing::COMMAND, true) => {
                let fleet = Arc::clone(self);
                tokio::spawn(async move { fleet.allowed_command_ran(ask).await });
            }
            _ => {
                let _ = self.told_by_fleet(session, &answered_words(&ask, allow), ipc::Notice::UatAsks).await;
            }
        }
        self.published_hosted(session).await
    }

    /// Dismissing the item is Refuse.
    pub(crate) async fn uat_ask_skipped(self: &Arc<Self>, session: &str, item: &str) -> Result<(), Refusal> {
        self.uat_ask_chosen(session, item, Some(REFUSE)).await.map(|_| ())
    }

    /// Run the command he allowed, exactly as he was shown it, from the round's repository; log it on the round, and
    /// tell the session what it printed.
    async fn allowed_command_ran(self: Arc<Self>, ask: NewUatAsk) {
        let dir = {
            let store = self.store().lock().await;
            store.uat_round(&ask.round).ok().flatten().map(|round| round.repository).unwrap_or_default()
        };
        let (shell, line) = (Arc::clone(&self.requests().shell), ask.what.clone());
        let ran = tokio::task::spawn_blocking(move || shell.run(&line, &dir, ALLOWED_COMMAND_TIMEOUT)).await.unwrap_or_else(|why| Err(why.to_string()));
        let change = KeptEnvironmentChange {
            id: 0,
            session_id: ask.session_id.clone(),
            what: ask.what.clone(),
            ran: ask.ran.clone(),
            put_back: String::new(),
            at: self.now().as_str().to_string(),
        };
        let id = self.store().lock().await.keep_environment_change(&ask.round, &change).ok();
        let _ = self.told_by_fleet(&ask.session_id, &ran_words(&ask, &ran, id), ipc::Notice::UatAsks).await;
    }

    /// `record_environment_change`: a session Job's word on a change to its round's environment.
    pub(super) async fn environment_change_recorded(&self, caller: Option<api::Caller>, record: RecordEnvironmentChange) -> Result<UatRound, Refusal> {
        let at = self.now().as_str().to_string();
        let mut store = self.store().lock().await;
        let Writer::Job(job) = self.case_writer(&store, caller, record.session_id.as_ref())? else {
            return Err(self.hosted_refusal(NOT_RUNNING, "a round's session job says what it changed"));
        };
        let round = self.round_read(&store, &record.round)?;
        match change_said(&round, &SessionId::carried(job.clone()), &record).map_err(|why| self.round_refused(why))? {
            ChangeSaid::PutBack { id, put_back } => store.put_back_environment_change(&round.id, id, &put_back).map(|_| ()),
            ChangeSaid::Own { what, put_back } => {
                let change = KeptEnvironmentChange { id: 0, session_id: job, what, ran: String::new(), put_back, at };
                store.keep_environment_change(&round.id, &change).map(|_| ())
            }
        }
        .map_err(|why| self.ledger_fault(why))?;
        self.round_read(&store, &round.id)
    }
}
