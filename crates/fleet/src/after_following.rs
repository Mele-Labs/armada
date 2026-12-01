//! What Fleet does when a Session something waits on moves: read the condition against what Fleet
//! observes of it, and start the Session that waited when it holds. `docs/concepts/session.md`, *A
//! Session that waits on another*.
//!
//! **Nothing here trusts the agent.** `ends` is the Session's state, a plan part is the plan's progress
//! as Fleet reads it off the agent's task list and the edits it saw, and a pull request is the ledger's
//! `pr` attachment: pushed when it is held, landed when it is spent or its state says merged. A Session
//! waiting when Fleet starts is read at once, since its condition may have been met while Fleet was down.
//!
//! **The first pull request the Session waited on opens is the wait's** and is kept on it, so a second
//! one never moves a wait that has named #N. A pull request that merged before the wait was made is
//! not the one it waits for.
//!
//! **A wait follows the work.** A Session handed on for context did not end its work, so no wait reads
//! that as an end: each one moves to the Session that took its place ([`Fleet::waits_followed`]), down
//! a whole chain of hands.

use std::collections::HashSet;
use std::sync::Arc;

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use ipc::{AttachmentState, Event, SessionRecord, WaitPull};
use store::KeptWait;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::daemon::Fleet;

/// What a wait reads against the Session it waits on.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Not yet. `pull` is the pull request it is on, where one has been seen.
    Waiting { pull: Option<WaitPull> },
    /// The condition holds. `said` is why, in a line the new Session's first message carries.
    Met { said: String, pull: Option<WaitPull> },
    /// The Session ended with no successor and the condition unmet, so it can no longer be met: a closed
    /// Session gives its pull requests back and hears no merge. `said` is the same line, saying that.
    Stranded { said: String, pull: Option<WaitPull> },
}

/// Whether the ledger says this pull request merged.
pub(crate) fn merged(pull: &ipc::Attachment) -> bool {
    crate::pull_requesting::pull_merged(&pull.detail, pull.state == AttachmentState::Spent)
}

/// The pull request the wait is on: the one it named, else the newest open one, or one that merged since
/// the wait was made.
fn pull_on<'a>(wait: &KeptWait, on: &'a SessionRecord) -> Option<&'a ipc::Attachment> {
    let held = on.attachments.iter().filter(|one| one.kind == "pr" && one.state != AttachmentState::GivenBack);
    match wait.pull_number.as_deref() {
        Some(number) => held.into_iter().find(|one| one.target == number),
        None => held
            .filter(|one| !(merged(one) && one.changed_at.as_str() <= wait.created_at.as_str()))
            .max_by(|a, b| a.since.cmp(&b.since)),
    }
}

fn pull_wire(pull: &ipc::Attachment) -> Option<WaitPull> {
    Some(WaitPull { number: pull.target.parse().ok()?, branch: pull.detail.get("branch").cloned().unwrap_or_default() })
}

/// A wait read against the Session it waits on, as Fleet now observes it. Pure.
pub(crate) fn judged(wait: &KeptWait, on: &SessionRecord) -> Verdict {
    let title = on.title.clone().unwrap_or_else(|| on.id.as_str().to_string());
    let pull = pull_on(wait, on);
    let seen = pull.and_then(pull_wire);
    // Its work carried on: the wait is about to follow it, whichever comes first.
    let handed = on.attachments.iter().any(|one| one.kind == crate::session_host::replacing::REPLACED_BY && one.state == AttachmentState::Spent);
    let over = on.state == ipc::SessionState::Ended && !handed;
    let part_of = |plan: Option<&ipc::SessionPlan>| plan.and_then(|plan| crate::session_host::after::plan_part_title(plan, &wait.part)).unwrap_or_else(|| wait.part.clone());
    match wait.condition.as_str() {
        "group_done" | "task_done" => match on.plan.as_ref().filter(|plan| crate::session_host::after::plan_part_done(plan, wait)) {
            Some(plan) => Verdict::Met { said: format!("{} is done in {title}", part_of(Some(plan))), pull: seen },
            None if over => Verdict::Stranded { said: format!("{title} ended with {} not done", part_of(on.plan.as_ref())), pull: seen },
            None => Verdict::Waiting { pull: seen },
        },
        "pr_pushed" => match &seen {
            Some(one) => Verdict::Met { said: format!("pull request #{} is pushed", one.number), pull: seen.clone() },
            None if over => Verdict::Stranded { said: format!("{title} ended with no pull request"), pull: None },
            None => Verdict::Waiting { pull: None },
        },
        "pr_lands" => match (pull, &seen) {
            (Some(pull), Some(one)) if merged(pull) => Verdict::Met { said: format!("pull request #{} landed", one.number), pull: seen.clone() },
            _ if over => Verdict::Stranded {
                said: match wait.pull_number.as_deref() {
                    Some(number) => format!("{title} ended with pull request #{number} not landed"),
                    None => format!("{title} ended with no pull request"),
                },
                pull: seen,
            },
            _ => Verdict::Waiting { pull: seen },
        },
        _ if over => Verdict::Met { said: format!("{title} ended"), pull: seen },
        _ => Verdict::Waiting { pull: seen },
    }
}

/// A Session that moved, as the watcher reads it.
struct Moved {
    id: String,
    /// The Sessions it waits on, where it is itself a waiting one.
    waits_on: Vec<String>,
    /// It was started by a Job: a place may have freed below that Job.
    started_by: bool,
    /// It started Jobs: its places may have changed.
    started: bool,
}

/// Start reading the Sessions that others wait on. Production starts it beside the rail's, and a test
/// starts it itself. **The same task begins a queued Job when a place frees**, so nothing else counts one.
pub fn keep_the_waiting<H, V, W>(fleet: Arc<Fleet<H, V, W>>) -> JoinHandle<()>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    let (tell, mut heard) = mpsc::unbounded_channel::<Moved>();
    fleet.events().tap(move |event| {
        if let Event::SessionChanged(record) = event {
            let kind = |kind: &str| record.attachments.iter().any(|one| one.kind == kind && one.state != AttachmentState::GivenBack);
            let _ = tell.send(Moved {
                id: record.id.as_str().to_string(),
                waits_on: record.all_waits().map(|wait| wait.on.id.as_str().to_string()).collect(),
                started_by: kind(crate::started_jobs::STARTED_BY),
                started: kind(crate::started_jobs::STARTED_TO),
            });
        }
    });
    tokio::spawn(async move {
        fleet.waits_left_followed().await;
        let mut watched: HashSet<String> = HashSet::new();
        let open = fleet.store().lock().await.open_waits().unwrap_or_default();
        for wait in open {
            fleet.waiter_told_of_wait(&wait.session_id).await;
            if watched.insert(wait.on_session.clone()) {
                fleet.waits_judged(&wait.on_session).await;
            }
        }
        while let Some(moved) = heard.recv().await {
            if !moved.waits_on.is_empty() {
                fleet.waiter_told_of_wait(&moved.id).await;
                for on in &moved.waits_on {
                    watched.insert(on.clone());
                    fleet.waits_judged(on).await;
                }
            } else if watched.contains(&moved.id) && fleet.waits_judged(&moved.id).await == 0 {
                watched.remove(&moved.id);
            }
            // A Job below a starter moved, or the starter's places did: a place may be free for one that queued.
            if moved.started_by {
                if let Some(parent) = fleet.started_by_of(&moved.id).await {
                    fleet.queue_advanced(&parent).await;
                }
            }
            if moved.started {
                fleet.queue_advanced(&moved.id).await;
            }
        }
    })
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
    /// Read every Session that waits on `on` against all of its waits, and start the ones whose conditions
    /// all hold. Answers how many still wait.
    pub(crate) async fn waits_judged(self: &Arc<Self>, on: &str) -> usize {
        let waiting: Vec<String> = {
            let store = self.store().lock().await;
            let mut sessions: Vec<String> = Vec::new();
            for wait in store.waits_on(on).unwrap_or_default() {
                if !sessions.contains(&wait.session_id) {
                    sessions.push(wait.session_id);
                }
            }
            sessions
        };
        let mut remaining = 0;
        for session in waiting {
            if self.session_waits_judged(&session).await {
                remaining += 1;
            }
        }
        remaining
    }

    /// Read each wait of `session` against the Session it waits on, and start it when **every one holds**
    /// and a place is free below the Job that started it. A wait that can no longer be met sends it to the
    /// person at once, as one wait did, and needs no place. Answers whether it still waits.
    pub(crate) async fn session_waits_judged(self: &Arc<Self>, session: &str) -> bool {
        let (mut waits, records, live) = {
            let store = self.store().lock().await;
            let waits: Vec<KeptWait> = store.waits_of(session).unwrap_or_default().into_iter().filter(|one| one.started_at.is_none()).collect();
            if waits.is_empty() {
                return false;
            }
            let live = store.session(session).ok().flatten().is_some_and(|one| one.state == store::SessionState::Live);
            let mut records: Vec<Option<SessionRecord>> = Vec::with_capacity(waits.len());
            for wait in &waits {
                records.push(store.session(&wait.on_session).ok().flatten().and_then(|on| self.ledger_row(&store, &on).ok()));
            }
            (waits, records, live)
        };
        // A Session closed while it waited never starts.
        if !live {
            return false;
        }
        let mut said: Vec<String> = Vec::with_capacity(waits.len());
        let (mut all_hold, mut stranded) = (true, None);
        for (wait, record) in waits.iter_mut().zip(&records) {
            let Some(record) = record else {
                all_hold = false;
                continue;
            };
            let (met, pull) = match judged(wait, record) {
                Verdict::Met { said, pull } => (Some(said), pull),
                Verdict::Stranded { said, pull } => {
                    stranded.get_or_insert(said.clone());
                    (Some(said), pull)
                }
                Verdict::Waiting { pull } => (None, pull),
            };
            if let Some(one) = pull.filter(|one| wait.pull_number.as_deref() != Some(one.number.to_string().as_str())) {
                wait.pull_number = Some(one.number.to_string());
                wait.pull_branch = Some(one.branch);
                let _ = self.store().lock().await.keep_wait(wait);
                if met.is_none() {
                    let _ = self.published_hosted(&wait.session_id).await;
                }
            }
            match met {
                Some(line) => said.push(line),
                None => all_hold = false,
            }
        }
        // What he approved has not happened where one wait is stranded, so it is his to start, whatever he approved.
        if let Some(why) = stranded {
            for wait in &mut waits {
                wait.held = true;
            }
            self.waits_met(waits.into_iter().map(|wait| (wait, why.clone())).collect()).await;
            return false;
        }
        if !all_hold {
            self.waiter_told_of_wait(session).await;
            return true;
        }
        // Held for the person it takes no place; begun, it takes one, and none free leaves it queued.
        if !waits[0].held && !self.place_free_for(session).await {
            self.waiter_told_of_wait(session).await;
            return true;
        }
        let said: Vec<(KeptWait, String)> = waits.into_iter().zip(said).collect();
        self.waits_met(said).await;
        false
    }
}
