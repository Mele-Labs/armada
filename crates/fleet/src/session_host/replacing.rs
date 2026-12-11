//! A Job hands on to a new one in its place, once the person has pressed Carry on on the Job's
//! handoff card, presses Retry on the band of a hand that failed, or set Large context to carry on
//! automatically. `docs/concepts/session/a-handed-off-job.md`.
//!
//! **Fleet never starts the successor unasked.** The ways in are [`Fleet::handed_on_asking_apart`], called
//! with his press of [`ipc::HANDOFF_YES`] on the card (`handoff_answered`), or
//! [`Fleet::handed_on_apart`] where the card carries a brief,
//! [`Fleet::handoff_retried`], the person's press on a standing `handoff_failed` row, and
//! [`Fleet::handed_on_by_setting`], the Large context setting at carry on automatically. **The hand runs
//! on a task of its own, never on the Job's call.** Ending the old Job ends the process the call came
//! from; the connection goes with it, and the server drops a hand run on that call partway, leaving
//! a `handoff_starting` that never settles and a successor with no link (19 Oct 2026).
//!
//! **The successor is a fresh Job, not a fork.** A fork would carry the whole thread and start as
//! heavy as the Job it replaces. What it starts from is [`Fleet::handoff_of`] (ids, where the work
//! is, the last of the thread) and the brief the Job replied with, both kept on its `replaces`
//! row and told to every process of it in the system prompt.
//!
//! **The order is the point.** The new Job is started first, then the two are linked and published,
//! so Bridge folds the old Job behind the new one at once and the new Job's first process is told the
//! handoff. The new Job is given the old one's documents. Then the old Job's ledger is handed on with
//! `release_session_holds` and its target, the old Job is ended as `move_session` ends one, and the
//! new Job is told to carry on, so the person
//! need not write first. A failure at any step puts back what moved and closes the new Job, so the
//! old Job stands as it was and there are never two live ones. A Fleet that stopped mid-hand does
//! the same at its next start: [`Fleet::handoffs_healed`].

use std::collections::BTreeMap;
use std::sync::Arc;

use api::{HostedSessions, Refusal};
use ipc::{
    CloseSession, ManifestId, ReleaseSessionHolds, RetryHandoff, SessionId,
    SessionRecord, StartSession,
};
use store::{AttachmentState, Holder, KeptAttachment};

use super::handing::said_of;
use super::serving::mode_of;
use crate::daemon::Fleet;

/// On the new Job's ledger, naming the Job it took the place of; `spent`, a fact that stays.
/// `detail.context` is what the new Job starts from.
pub const REPLACES: &str = "replaces";
/// On the old Job's ledger, naming its successor; `spent`.
pub const REPLACED_BY: &str = "replaced_by";
/// On the old Job while the successor comes up: `standing`, settled when the hand ends either way.
pub const STARTING: &str = "handoff_starting";
/// On the old Job when the successor did not start: `standing` until the person next writes to it or
/// retries. `detail.reason` says why, `detail.brief` keeps the brief for a retry. The target is the
/// instant, so a second failure is a second row.
const FAILED: &str = "handoff_failed";
const REASON: &str = "reason";
const BRIEF: &str = "brief";
const CONTEXT: &str = "context";
/// On `handoff_starting` once the successor is made: its id, which the boot pass reads.
const NEW: &str = "new";

/// The reason a hand that a stopped Fleet left standing is given at the next start.
const STOPPED: &str = "fleet stopped during the hand off";
/// How long after a hand began a successor an older Fleet made, which wrote no id, was started.
const MADE_WITHIN_MS: i64 = 60_000;

/// The new Job's first turn, so it carries on without the person writing first.
const CARRY_ON: &str = "Carry on with the work of the job you took the place of. What it left you, with its brief if it wrote one, is in your instructions.";

const NOT_FAILED: &str = "fleet.handoff_not_failed";
const STILL_RUNNING: &str = "fleet.handoff_running";
const HANDOFF_FAILED: &str = "fleet.handoff_failed";

/// How much of a brief is kept: a brief is where the work stands, not the work.
pub const BRIEF_CHARS: usize = 6_000;

/// What a Job is told when the Large context setting carries it on with no card: no card carries a
/// brief, so it is asked for one.
pub const BRIEF_ASKED: &str = "Reply with your brief only: where the work is, what is open, what you hold. Make no tool calls. Your context is past the limit, and this job carries on in a new one from your reply.";
/// How long the hand waits for that reply before it carries on with the composed context alone.
const BRIEF_WAIT: std::time::Duration = std::time::Duration::from_secs(180);
const BRIEF_POLL: std::time::Duration = std::time::Duration::from_millis(200);

/// The Session that last took the place of `on`, down the whole chain of hands. `None` for one never
/// handed on.
pub fn handed_to(store: &store::Store, on: &str) -> Option<String> {
    let mut last = None;
    let mut at = on.to_string();
    while let Some(next) = store
        .attachments_of(&Holder::session(&at))
        .ok()?
        .into_iter()
        .find(|one| one.kind == REPLACED_BY && one.state == AttachmentState::Spent)
    {
        at = next.target.clone();
        last = Some(next.target);
    }
    last
}

/// The Jobs `id` took the place of, the nearest first, down the whole chain of hands, from `held`, its own attachments.
/// Empty for a Job that took nobody's.
fn took_the_place_after(store: &store::Store, id: &str, held: Vec<KeptAttachment>) -> Vec<String> {
    let mut chain: Vec<String> = Vec::new();
    let mut rows = held;
    while let Some(old) = rows.into_iter().find(|one| one.kind == REPLACES && one.state == AttachmentState::Spent).map(|one| one.target) {
        if old == id || chain.contains(&old) {
            break;
        }
        rows = store.attachments_of(&Holder::session(&old)).unwrap_or_default();
        chain.push(old);
    }
    chain
}

/// What `id` holds, with the links of a hand read through. **The Jobs a Job started follow it when it hands on**: the
/// `started_to` rows of every Job it took the place of count as its own, and a `started_by` row that names a Job
/// since handed on names the Job that took its place. Read, not moved, so a hand made before this heals too. Every
/// reader of who started whom takes the ledger from here and not from the store.
pub fn held_healed(store: &store::Store, id: &str) -> Result<Vec<KeptAttachment>, store::WriteError> {
    let mut held = store.attachments_of(&Holder::session(id))?;
    for old in took_the_place_after(store, id, held.clone()) {
        for link in store.attachments_of(&Holder::session(&old))? {
            if link.kind == crate::started_jobs::STARTED_TO
                && link.state != AttachmentState::GivenBack
                && !held.iter().any(|one| one.kind == link.kind && one.target == link.target)
            {
                held.push(link);
            }
        }
    }
    for by in held.iter_mut().filter(|one| one.kind == super::agent_starting::STARTED_BY) {
        if let Some(next) = handed_to(store, &by.target) {
            by.target = next;
        }
    }
    Ok(held)
}

/// What a successor's agent is told it is: bare facts, and what came with it.
pub fn replace_note(old_title: Option<&str>, old: &str, when: &str, context: &str) -> String {
    let title = old_title
        .map(|title| title.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|title| !title.is_empty())
        .map(|title| format!("\"{title}\" "))
        .unwrap_or_default();
    format!(
        "This job took the place of {title}({old}) at {when}, and that job has ended. You are a new job: \
         you start without its conversation, and what it left for you is below. The slots, branches, \
         pull requests, pages, plan, sketches, walks and drafts it held were handed to you and are yours: carry on in them. The \
         jobs it started are yours too, and you read and command them as it did. Nothing else is yours: its \
         subagents, background tasks and shells, windows and peer jobs stay its own. A \
         task-notification about its background work belongs to it: do not act on it, relaunch that work, \
         or report it to the owner as yours. If it held no slot, your first write leases one.\n\n{context}"
    )
}

// The step a test has broken by arrangement (`start` or `close`), where the real faults cannot be
// made. Never set outside a test.
#[cfg(any(test, feature = "test-support"))]
thread_local! {
    pub static FAULT: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
}

#[cfg(any(test, feature = "test-support"))]
fn faulted(at: &str) -> Option<String> {
    (FAULT.with(|one| one.get()) == Some(at)).then(|| format!("{at} refused by arrangement"))
}

#[cfg(not(any(test, feature = "test-support")))]
fn faulted(_: &str) -> Option<String> {
    None
}

/// A reason for the band: a bare fact, lowercase at its start.
fn reason_of(what: &str, why: &str) -> String {
    let mut chars = why.trim().chars();
    let tail = match chars.next() {
        Some(first) => format!("{}{}", first.to_lowercase(), chars.as_str()),
        None => String::new(),
    };
    format!("{what}: {tail}")
}

/// A mark's detail that keeps the brief, so a hand that fails, or a Fleet that stops, keeps it for Retry.
fn brief_of(brief: &Option<String>) -> BTreeMap<String, String> {
    brief.iter().map(|brief| (String::from(BRIEF), brief.clone())).collect()
}

impl Fleet {
    /// The person pressed Carry on on Job `old`'s card. Marks the hand running and starts it on a task
    /// of its own: the hand ends the Job's process.
    pub async fn handed_on(self: &Arc<Self>, old: &str, brief: Option<String>) {
        self.handoff_mark(old, STARTING, old, AttachmentState::Standing, brief_of(&brief)).await;
        let (fleet, old) = (Arc::clone(self), old.to_string());
        tokio::spawn(async move { fleet.handing_on(&old, brief).await });
    }

    /// [`Self::handed_on`] on a task of its own, for a caller with no call to answer. **Not async, and
    /// the task boxed**: the hand starts a Job, whose messages come back through the caller, and an
    /// awaited hand would make the caller's future contain itself.
    pub fn handed_on_apart(self: &Arc<Self>, old: &str, brief: Option<String>) {
        let (fleet, old) = (Arc::clone(self), old.to_string());
        let hand: std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> = Box::pin(async move {
            fleet.handed_on(&old, brief).await;
        });
        tokio::spawn(hand);
    }

    /// [`Self::handed_on_by_setting`] for his Carry on on a card with no brief, boxed as
    /// [`Self::handed_on_apart`] is and for the same reason.
    pub fn handed_on_asking_apart(self: &Arc<Self>, old: &str) {
        let (fleet, old) = (Arc::clone(self), old.to_string());
        let hand: std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> = Box::pin(async move {
            fleet.handed_on_by_setting(&old).await;
        });
        tokio::spawn(hand);
    }

    /// The Context rule tripped with the Large context setting at carry on automatically, the owner's
    /// standing consent, or he pressed Carry on on a card with no brief: the same hand as his yes, on a
    /// task of its own, with the brief the Job replies to [`BRIEF_ASKED`]. Nothing else starts a
    /// successor unasked.
    pub async fn handed_on_by_setting(self: &Arc<Self>, old: &str) {
        self.handoff_mark(old, STARTING, old, AttachmentState::Standing, BTreeMap::new()).await;
        let (fleet, old) = (Arc::clone(self), old.to_string());
        tokio::spawn(async move {
            let brief = fleet.brief_replied(&old).await;
            let _ = fleet.handing_on(&old, brief).await;
        });
    }

    /// What the Job replied to [`BRIEF_ASKED`], once its turn is over: its messages after the ask.
    /// `None` where it was not told, or said nothing inside [`BRIEF_WAIT`].
    async fn brief_replied(self: &Arc<Self>, old: &str) -> Option<String> {
        // The brief is waited for, so only a Session that has the ask is waited on.
        if !matches!(self.noticed_by_fleet(old, BRIEF_ASKED, ipc::Notice::ContextHandoff).await, Ok(told) if told.sent()) {
            return None;
        }
        let until = tokio::time::Instant::now() + BRIEF_WAIT;
        while tokio::time::Instant::now() < until {
            tokio::time::sleep(BRIEF_POLL).await;
            if !matches!(self.hosts().of(old).state().turn, ipc::SessionTurn::Idle) {
                continue;
            }
            let rows = self.rows_of(old).await.ok()?;
            let asked = rows.iter().rposition(|row| matches!(row, ipc::SessionRow::Message { text, .. } if text == BRIEF_ASKED))?;
            let said: Vec<&str> = rows[asked + 1..]
                .iter()
                .filter_map(|row| match row {
                    ipc::SessionRow::Message { text, from: ipc::SessionVoice::Agent, .. } => Some(text.trim()),
                    _ => None,
                })
                .filter(|text| !text.is_empty())
                .collect();
            if !said.is_empty() {
                return Some(said.join("\n\n").chars().take(BRIEF_CHARS).collect());
            }
        }
        None
    }

    /// `retry_handoff`: the person's press on a hand that failed. The same steps as the yes, with the
    /// brief the failed row kept; his press is the consent, and no card is raised. Answers the new Job.
    pub async fn handoff_retried(self: Arc<Self>, retry: RetryHandoff) -> Result<SessionRecord, Refusal> {
        let old = retry.session_id.as_str().to_string();
        self.session_and_hosting(&old).await?;
        let held = self
            .store()
            .lock()
            .await
            .attachments_of(&Holder::session(&old))
            .map_err(|why| self.ledger_fault(why))?;
        let standing = |kind: &str| held.iter().find(|one| one.kind == kind && one.state == AttachmentState::Standing);
        if standing(STARTING).is_some() {
            return Err(Refusal::IllegalMove(ipc::WireError::raised(
                STILL_RUNNING,
                format!("job {old} is handing on already"),
                self.run_id(),
            )));
        }
        let Some(failed) = standing(FAILED) else {
            return Err(Refusal::IllegalMove(ipc::WireError::raised(
                NOT_FAILED,
                format!("job {old} has no failed hand off to retry"),
                self.run_id(),
            )));
        };
        let brief = failed.detail.get(BRIEF).cloned();
        self.handoff_mark(&old, STARTING, &old, AttachmentState::Standing, brief_of(&brief)).await;
        // On a task of its own, as the yes is, so a request dropped partway does not drop the hand.
        let (fleet, from) = (Arc::clone(&self), old.clone());
        let handed = tokio::spawn(async move { fleet.handing_on(&from, brief).await })
            .await
            .unwrap_or_else(|_| Err(String::from("hand off did not finish")));
        match handed {
            Ok(new) => self.published_hosted(&new).await,
            Err(why) => Err(self.hosted_refusal(HANDOFF_FAILED, &why)),
        }
    }

    /// One hand, from the mark its caller made to the last: `Ok` is the new Job's id; `Err` is the
    /// reason, which stands on the old Job as a fresh `handoff_failed` row in place of any earlier one.
    async fn handing_on(self: &Arc<Self>, old: &str, brief: Option<String>) -> Result<String, String> {
        // Queued as the hand starts, so what the old Job learnt is distilled even where the hand fails.
        self.logbooks().queue(old);
        let result = self.hand_off(old, brief.as_deref()).await;
        self.handoff_ended(old, result.as_ref().err().map(String::as_str), brief.as_deref()).await;
        result
    }

    /// The `handoff_starting` mark settled, and the failure, if there was one, standing in place of any
    /// earlier one.
    async fn handoff_ended(&self, old: &str, failed: Option<&str>, brief: Option<&str>) {
        self.handoff_settled(old, STARTING, old).await;
        let now = self.now().as_str().to_string();
        let _ = self.store().lock().await.settle_held(&Holder::session(old), Some(FAILED), AttachmentState::GivenBack, &now);
        if let Some(why) = failed {
            let mut detail = brief_of(&brief.map(String::from));
            detail.insert(String::from(REASON), why.to_string());
            self.handoff_mark(old, FAILED, &now, AttachmentState::Standing, detail).await;
        }
        let _ = self.published_hosted(old).await;
    }

    async fn hand_off(self: &Arc<Self>, old: &str, brief: Option<&str>) -> Result<String, String> {
        let (session, hosting) = self
            .session_and_hosting(old)
            .await
            .map_err(|why| reason_of("job not found", &said_of(&why)))?;
        // Composed before anything moves, so it lists what the old Job holds.
        let mut context = self.handoff_of(old).await.map_err(|why| reason_of("thread not read", &said_of(&why)))?;
        if let Some(brief) = brief {
            let title = session.title.clone().unwrap_or_else(|| old.to_string());
            context.push_str(&format!("\n\nBrief from {title}:\n{brief}"));
        }
        // An orchestrator's successor leads its sub project, so it is told so with what it carries on from.
        if let Some(brief) = self.orchestration_handed_brief(old).await {
            context.push_str(&format!("\n\n{brief}"));
        }
        if let Some(why) = faulted("start") {
            return Err(reason_of("new job did not start", &why));
        }
        // The new Job is for the old one's project, from its start, so it takes the project's values as any Job does.
        let project = match hosting.operator {
            // An Operator's successor is for the same project and holds no repository to join it through.
            true => hosting.project.clone(),
            false => self.started_project(old, hosting.project.clone(), &hosting.manifest_id).await,
        };
        let begun = StartSession {
            harness: hosting.harness.clone(),
            project,
            manifest_id: ManifestId::carried(&hosting.manifest_id),
            title: session.title.clone(),
            model: hosting.model.clone(),
            effort: hosting.effort.clone(),
            mode: Some(mode_of(&hosting.mode)),
            root: None,
            fork: None,
            request: None,
            after: None,
            held: false,
            project_rows: Vec::new(),
            on_your_words: None,
            workflow: None,
        };
        // The Operator's successor is the Operator's: no repository to start in, and the mark carried. It starts on the
        // model and effort the project's settings give now, which is why a change to them hands the session on.
        let made = match (hosting.operator, hosting.project.as_deref()) {
            (true, Some(operator)) => {
                let start = self.operator_start_of(operator, begun.title.clone()).await;
                self.started_hosted(StartSession { mode: begun.mode, ..start }, super::Marked::Operator).await
            }
            (true, None) => self.started_hosted(begun, super::Marked::Operator).await,
            (false, _) => self.started_hosted(begun, super::Marked::Plain).await,
        }
            .map_err(|why| reason_of("new job did not start", &said_of(&why)))?;
        let new = made.id.as_str().to_string();
        self.settings_carried(&hosting, &new).await;
        let mut marked = brief_of(&brief.map(String::from));
        marked.insert(String::from(NEW), new.clone());
        self.handoff_mark(old, STARTING, old, AttachmentState::Standing, marked).await;
        if let Err(why) = self.linked(old, &new, &hosting.manifest_id, context).await {
            self.handoff_undone(old, &new).await;
            return Err(why);
        }
        self.pages_carried(old, &new).await;
        self.reviews_carried(old, &new).await;
        self.plan_carried(old, &new).await;
        let _ = self.published_hosted(old).await;
        let _ = self.published_hosted(&new).await;
        let handed = self
            .session_holds_released(ReleaseSessionHolds {
                session_id: SessionId::carried(old),
                to_session_id: Some(made.id.clone()),
                rows: None,
            })
            .await;
        if let Err(why) = handed {
            self.handoff_undone(old, &new).await;
            return Err(reason_of("ledger did not move", &said_of(&why)));
        }
        self.tickets_handed_on(old, &new).await;
        if let Err(why) = self.old_ended(old).await {
            self.handoff_undone(old, &new).await;
            return Err(why);
        }
        self.parent_handed(old, &new).await;
        self.orchestration_handed(old, &new).await;
        // The Jobs it started read as the successor's from here: each is published, so a client draws it under the successor.
        for child in self.started_ids(&new).await.unwrap_or_default() {
            let _ = self.published_hosted(&child).await;
        }
        // A Job still waiting to start waits on in its successor, which starts on the wait's own message.
        if !self.wait_carried(old, &new).await {
            // Its first process reads the links, so it is told the handoff and the brief.
            let _ = self.told_by_fleet(&new, CARRY_ON, ipc::Notice::ContextHandoff).await;
        }
        let _ = self.published_hosted(&new).await;
        // After its first word, so what waits on it is not what starts it. A Fleet that stops first
        // leaves them for its next start.
        self.waits_followed(old, &new).await;
        Ok(new)
    }

    /// The Job a person means by `id`: the last to take its place, down the whole chain of hands, or
    /// `id` itself for one never handed on. **To him a hand is one Job**, so an act naming the old
    /// one reaches the one that carries its work.
    pub async fn job_now(&self, id: &str) -> String {
        handed_to(&*self.store().lock().await, id).unwrap_or_else(|| id.to_string())
    }

    /// What the person chose for the Job, and how it was started, kept on the new one: to him it is
    /// the same Job. Auto land lost on a hand left a green pull request unmerged (armada-di91).
    async fn settings_carried(&self, old: &store::KeptHosting, new: &str) {
        let mut store = self.store().lock().await;
        let Some(mut hosting) = store.hosting(new).ok().flatten() else { return };
        hosting.auto_land = old.auto_land;
        hosting.workflow = old.workflow.clone();
        hosting.workflow_chosen = old.workflow_chosen;
        hosting.on_your_words = old.on_your_words;
        hosting.setup = old.setup;
        hosting.mod_job = old.mod_job;
        hosting.mod_of_bay = old.mod_of_bay;
        hosting.side_job = old.side_job;
        hosting.terminal_dir = old.terminal_dir.clone();
        hosting.project = old.project.clone();
        hosting.from_job = old.from_job.clone();
        hosting.from_tab = old.from_tab.clone();
        let _ = store.keep_hosting(&hosting);
        // The values it froze, so a hand does not take the layers as they stand now.
        if let Some(frozen) = store.job_values(&old.session_id).ok().filter(|frozen| !frozen.is_empty()) {
            let _ = store.keep_job_values(new, &frozen);
        }
    }

    /// The old Job's plan and the gates it closed, kept on the new one, so what he approved stays approved.
    /// The plan keeps its first recording, which is what a gate counts facts from. A new Job that started
    /// with no plan was told its workflow afresh and asked him to approve a page he had approved (23 Nov 2026).
    async fn plan_carried(&self, old: &str, new: &str) {
        let mut store = self.store().lock().await;
        let Ok(Some(plan)) = store.session_plan(old) else { return };
        let _ = store.keep_session_plan(new, &plan);
        for gate in store.session_gates(old).unwrap_or_default() {
            let _ = store.close_session_gate(new, &gate);
        }
    }

    /// The wait `old` had not yet started on, kept as `new`'s, and whether there was one. A waiting Job runs no
    /// process, so one handed on had its wait and first message left on a Job that never starts (armada-di91).
    async fn wait_carried(&self, old: &str, new: &str) -> bool {
        let mut store = self.store().lock().await;
        let Some(wait) = store.wait_of(old).ok().flatten().filter(|one| one.started_at.is_none()) else { return false };
        store.keep_wait(&store::KeptWait { session_id: new.to_string(), ..wait }).is_ok()
    }

    /// The two links. `replaces` carries what the new Job starts from.
    async fn linked(&self, old: &str, new: &str, manifest: &str, context: String) -> Result<(), String> {
        let now = self.now().as_str().to_string();
        {
            let mut store = self.store().lock().await;
            let with_context: std::collections::BTreeMap<String, String> = [(String::from(CONTEXT), context)].into();
            for (holder, kind, target, detail) in
                [(new, REPLACES, old, with_context), (old, REPLACED_BY, new, Default::default())]
            {
                store
                    .attach(
                        &KeptAttachment {
                            holder: Holder::session(holder),
                            kind: kind.to_string(),
                            manifest_id: manifest.to_string(),
                            target: target.to_string(),
                            state: AttachmentState::Spent,
                            detail,
                            since: now.clone(),
                            changed_at: now.clone(),
                        },
                        false,
                    )
                    .map_err(|why| reason_of("jobs not linked", &format!("{why:?}")))?;
            }
        }
        Ok(())
    }

    /// The Job that started the old one follows the new one from here, under the same plan group.
    /// **Linked only once the old Job has ended**: a hand undone before then closes the new Job, which
    /// its parent would otherwise hear as an end.
    async fn parent_handed(&self, old: &str, new: &str) {
        let by = {
            let store = self.store().lock().await;
            store.attachments_of(&Holder::session(old)).unwrap_or_default().into_iter().find(|one| one.kind == super::agent_starting::STARTED_BY)
        };
        if let Some(by) = by {
            let yields = by.detail.get(crate::started_jobs::YIELDS).is_some_and(|one| one == "true");
            let _ = self.started_linked(&by.target, new, &by.manifest_id, by.detail.get(super::linking::GROUP).map(String::as_str), yields).await;
            // **One child, not two**: the link to the old Job is given back, so every list of what the
            // parent started names the Job that took its place and no other.
            let now = self.now().as_str().to_string();
            let _ = self.store().lock().await.settle(
                &Holder::session(&by.target),
                crate::started_jobs::STARTED_TO,
                &by.manifest_id,
                old,
                AttachmentState::GivenBack,
                &now,
            );
            let _ = self.published_hosted(&by.target).await;
        }
    }

    async fn old_ended(&self, old: &str) -> Result<(), String> {
        if let Some(why) = faulted("close") {
            return Err(reason_of("old job did not end", &why));
        }
        // Ended as a move ends a Job. What it still ran goes with the process; the hand left it no slot.
        self.closed_and_parked(CloseSession { session_id: SessionId::carried(old) })
            .await
            .map_err(|why| reason_of("old job did not end", &said_of(&why)))?;
        Ok(())
    }

    /// Puts back what a hand that failed moved: the ledger goes to the old Job again, the links are
    /// given back (Bridge draws only spent ones) and the new Job is closed. Best effort, in that order,
    /// so the last step still leaves one live Job where an earlier one cannot be undone.
    async fn handoff_undone(&self, old: &str, new: &str) {
        let _ = self
            .session_holds_released(ReleaseSessionHolds {
                session_id: SessionId::carried(new),
                to_session_id: Some(SessionId::carried(old)),
                rows: None,
            })
            .await;
        let now = self.now().as_str().to_string();
        {
            let mut store = self.store().lock().await;
            let manifest = store.session(old).ok().flatten().and_then(|one| one.manifest_id).unwrap_or_default();
            for (holder, kind, target) in [(new, REPLACES, old), (old, REPLACED_BY, new)] {
                let _ = store.settle(&Holder::session(holder), kind, &manifest, target, AttachmentState::GivenBack, &now);
            }
        }
        let _ = self.closed_and_parked(CloseSession { session_id: SessionId::carried(new) }).await;
    }

    /// At Fleet's start: a `handoff_starting` still standing is a hand a Fleet that stopped left
    /// partway. Where the old Job had ended, the new one carries on and is told to. Otherwise what
    /// moved is put back, the new Job is closed and the old one stands with `handoff_failed`, for its
    /// Retry. Either way one Job is live. How many were settled.
    pub async fn handoffs_healed(self: &Arc<Self>) -> usize {
        let standing: Vec<KeptAttachment> = {
            let store = self.store().lock().await;
            let manifests: std::collections::BTreeSet<String> =
                store.hostings().unwrap_or_default().into_iter().map(|one| one.manifest_id).collect();
            manifests.iter().flat_map(|manifest| store.standing_of_kind(STARTING, manifest).unwrap_or_default()).collect()
        };
        for mark in &standing {
            let old = mark.holder.id.as_str();
            let new = self.successor_left(mark).await;
            let ended = self.session_and_hosting(old).await.is_ok_and(|(row, _)| row.state == store::SessionState::Ended);
            match (ended, &new) {
                (true, Some(new)) => {
                    self.parent_handed(old, new).await;
                    self.orchestration_handed(old, new).await;
                    self.handoff_ended(old, None, None).await;
                    let _ = self.told_by_fleet(new, CARRY_ON, ipc::Notice::ContextHandoff).await;
                }
                _ => {
                    if let Some(new) = &new {
                        self.handoff_undone(old, new).await;
                    }
                    self.handoff_ended(old, Some(STOPPED), mark.detail.get(BRIEF).map(String::as_str)).await;
                }
            }
        }
        standing.len()
    }

    /// The successor a hand left partway made, if it made one that is still live: named on the mark, or
    /// by the old Job's link, or, for a Fleet before marks named it, the Job of the same repository and
    /// title started within a minute of the mark.
    async fn successor_left(&self, mark: &KeptAttachment) -> Option<String> {
        let old = mark.holder.id.as_str();
        let store = self.store().lock().await;
        let live = |id: &str| store.session(id).ok().flatten().is_some_and(|row| row.state != store::SessionState::Ended);
        let linked = || {
            store.attachments_of(&Holder::session(old)).ok()?.into_iter().find(|one| one.kind == REPLACED_BY && one.state == AttachmentState::Spent).map(|one| one.target)
        };
        if let Some(new) = mark.detail.get(NEW).cloned().or_else(linked) {
            return live(&new).then_some(new);
        }
        let title = store.session(old).ok().flatten()?.title;
        let since = core_model::Timestamp::from_rfc3339(mark.since.clone()).epoch_millis()?;
        store
            .hostings()
            .ok()?
            .into_iter()
            .filter(|one| one.manifest_id == mark.manifest_id && one.session_id != old)
            .filter_map(|one| store.session(&one.session_id).ok().flatten())
            .filter(|row| row.state != store::SessionState::Ended && row.title == title)
            .filter_map(|row| {
                let at = core_model::Timestamp::from_rfc3339(row.started_at.clone()).epoch_millis()?;
                (at >= since && at - since <= MADE_WITHIN_MS).then_some((at, row.id))
            })
            .min()
            .map(|(_, id)| id)
    }

    /// What every process of the new Job `id` is told it is: what it took the place of, and what the
    /// old Job left it. Read at each start, so the note is the same after a restart.
    pub async fn successor_note_of(&self, id: &str) -> Option<String> {
        let store = self.store().lock().await;
        let held = store.attachments_of(&Holder::session(id)).ok()?;
        let link = held.into_iter().find(|one| one.kind == REPLACES && one.state == AttachmentState::Spent)?;
        let title = store.session(&link.target).ok().flatten().and_then(|one| one.title);
        let context = link.detail.get(CONTEXT).map(String::as_str).unwrap_or_default();
        Some(replace_note(title.as_deref(), &link.target, &link.since, context))
    }

    /// The failure fact is the person's to have seen: his next message to the Job puts it away.
    pub async fn handoff_failure_cleared(&self, session: &str) {
        let now = self.now().as_str().to_string();
        let cleared = self.store().lock().await.settle_held(&Holder::session(session), Some(FAILED), AttachmentState::GivenBack, &now);
        if cleared.unwrap_or(false) {
            let _ = self.published_hosted(session).await;
        }
    }

    async fn handoff_mark(
        &self,
        session: &str,
        kind: &str,
        target: &str,
        state: AttachmentState,
        detail: std::collections::BTreeMap<String, String>,
    ) {
        let Ok((row, _)) = self.session_and_hosting(session).await else { return };
        let now = self.now().as_str().to_string();
        let _ = self.store().lock().await.attach(
            &KeptAttachment {
                holder: Holder::session(session),
                kind: kind.to_string(),
                manifest_id: row.manifest_id.unwrap_or_default(),
                target: target.to_string(),
                state,
                detail,
                since: now.clone(),
                changed_at: now,
            },
            false,
        );
        let _ = self.published_hosted(session).await;
    }

    async fn handoff_settled(&self, session: &str, kind: &str, target: &str) {
        let Ok((row, _)) = self.session_and_hosting(session).await else { return };
        let now = self.now().as_str().to_string();
        let _ = self.store().lock().await.settle(
            &Holder::session(session),
            kind,
            &row.manifest_id.unwrap_or_default(),
            target,
            AttachmentState::GivenBack,
            &now,
        );
    }
}
