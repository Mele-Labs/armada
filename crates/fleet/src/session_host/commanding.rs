//! A Job reads and commands the Jobs it started. `docs/concepts/session/a-job-that-started-jobs.md`.
//!
//! **The caller is placed by its connection and its children are the Jobs its own `started_to` links
//! name**, so a call cannot name a parent. A read and a command both walk down through the children's
//! own links to the whole tree below the caller. What a command may do is decided on values in
//! [`crate::started_jobs`]; what is done is the same act the person's End, Pause, Resume and
//! `change_waiting` run, so there is no second path to end a Job or move its wait.

use std::sync::Arc;

use api::{Caller, HostedSessions, Refusal};
use ipc::{
    AnswerWaiting, BeginSession, ChangeWaiting, CloseSession, Notice, PauseSession, ResumeSession, SessionId, StopSession,
    StartedCommand, StartedJob, StartedSessions, TuneSession, WaitBy, WaitingSource,
};
use store::SessionState;

use crate::daemon::Fleet;
use crate::session_issues::CLAIMED_AS;
use crate::started_jobs::{self, Child, Do, Refused};

impl Fleet {
    /// The hosted Job whose process holds this connection, or the 422 that says the call places none.
    fn started_placed(&self, caller: Option<&Caller>) -> Result<String, Refusal> {
        caller.and_then(|caller| self.session_holding(caller)).ok_or_else(|| {
            self.hosted_refusal(
                ipc::STARTED_UNPLACED,
                "only a Job's own agent reads or commands the Jobs it started, and this call comes from none",
            )
        })
    }

    /// The ids of the Jobs `parent` started, oldest first.
    pub(super) async fn started_ids(&self, parent: &str) -> Result<Vec<String>, Refusal> {
        let store = self.store().lock().await;
        store
            .session(parent)
            .map_err(|why| self.ledger_fault(why))?
            .ok_or_else(|| self.hosted_refusal(ipc::STARTED_UNPLACED, "this Job is not one Fleet knows"))?;
        // A Job that was handed on started nothing now: its children are its successor's, which reads them.
        if super::replacing::handed_to(&store, parent).is_some() {
            return Ok(Vec::new());
        }
        let held = super::replacing::held_healed(&store, parent).map_err(|why| self.ledger_fault(why))?;
        Ok(children_held(&held))
    }

    /// Every Job below `parent`, children and their descendants, with the facts a ruling reads of each,
    /// read now. Each is listed with the Job that started it.
    async fn started_below(&self, parent: &str) -> Result<Vec<(Child, String)>, Refusal> {
        let tree = self.started_tree(parent).await?;
        let store = self.store().lock().await;
        let mut below = Vec::with_capacity(tree.len());
        for (id, by) in tree {
            if let Some(child) = self.child_read(&store, id)? {
                below.push((child, by));
            }
        }
        Ok(below)
    }

    /// The facts a ruling reads of the Job `id`, where Fleet knows it.
    pub(crate) fn child_read(&self, store: &store::Store, id: String) -> Result<Option<Child>, Refusal> {
        let Some(session) = store.session(&id).map_err(|why| self.ledger_fault(why))? else { return Ok(None) };
        let live = session.state == SessionState::Live;
        let held = store.hosting(&id).map_err(|why| self.ledger_fault(why))?.is_some_and(|one| one.start_held);
        let waits = store.wait_of(&id).map_err(|why| self.ledger_fault(why))?.is_some_and(|one| one.started_at.is_none());
        let queued = store.started_queued(&id).map_err(|why| self.ledger_fault(why))?.is_some();
        Ok(Some(Child { id, live, begun: live && !held && !waits && !queued }))
    }

    /// Every Job below `parent` as `(id, started_by)`: each child followed by its own descendants,
    /// oldest first at each level. A Job met twice is listed once, so a cycle ends.
    pub async fn started_tree(&self, parent: &str) -> Result<Vec<(String, String)>, Refusal> {
        let mut seen = vec![parent.to_string()];
        let mut found = Vec::new();
        // Depth first: the stack holds the next Jobs to visit, the nearest sibling on top.
        let mut stack: Vec<(String, String)> =
            self.started_ids(parent).await?.into_iter().rev().map(|id| (id, parent.to_string())).collect();
        while let Some((id, by)) = stack.pop() {
            if seen.contains(&id) {
                continue;
            }
            seen.push(id.clone());
            // A child no record names has nothing below it to read.
            let below = if self.store().lock().await.session(&id).map_err(|why| self.ledger_fault(why))?.is_some() {
                self.started_ids(&id).await?
            } else {
                Vec::new()
            };
            stack.extend(below.into_iter().rev().map(|child| (child, id.clone())));
            found.push((id, by));
        }
        Ok(found)
    }

    /// One child as the read gives it, with the step it is on named and, once it ended, what it said.
    pub(super) async fn started_job(&self, id: &str, started_by: &str) -> Result<StartedJob, Refusal> {
        let (record, said) = {
            let store = self.store().lock().await;
            let session = store
                .session(id)
                .map_err(|why| self.ledger_fault(why))?
                .ok_or_else(|| self.hosted_refusal(started_jobs::NOT_YOURS, &format!("no job {id} is known")))?;
            let said = store.done_summary(id).map_err(|why| self.ledger_fault(why))?;
            (self.ledger_row(&store, &session)?, said)
        };
        let step = match (record.manifest_id.as_ref(), record.workflow.as_deref(), record.workflow_step) {
            (Some(manifest), Some(workflow), Some(at)) => self
                .job_rail_steps(id, manifest.as_str(), workflow)
                .await
                .and_then(|steps| steps.get(at as usize).map(|step| step.label.clone())),
            _ => None,
        };
        Ok(StartedJob::of(&record, SessionId::carried(started_by), step, said))
    }

    /// `list_started_sessions`: the whole tree below the caller.
    pub async fn started_listed(&self, caller: Option<Caller>) -> Result<StartedSessions, Refusal> {
        let parent = self.started_placed(caller.as_ref())?;
        let mut tree = self.started_tree(&parent).await?;
        // A project's first mate reads every live Job of its project too.
        if let Some(project) = self.operator_project_of(&parent).await {
            for (child, by) in self.project_jobs(&project, &parent).await? {
                if !tree.iter().any(|(id, _)| *id == child.id) {
                    tree.push((child.id, by));
                }
            }
        }
        let mut jobs = Vec::new();
        for (id, by) in tree {
            jobs.push(self.started_job(&id, &by).await?);
        }
        Ok(StartedSessions { jobs })
    }

    /// `command_started_sessions`: each command done as a call of its own would be, in order. **A
    /// refused command leaves the others done**; a caller that places no Job is refused whole.
    pub async fn started_commanded(
        self: &Arc<Self>,
        caller: Option<Caller>,
        commands: Vec<StartedCommand>,
    ) -> Result<Vec<Result<StartedJob, Refusal>>, Refusal> {
        let parent = self.started_placed(caller.as_ref())?;
        let mut answers = Vec::with_capacity(commands.len());
        for command in commands {
            // Each on a task of its own, so it starts at the top of a worker's stack: an answer's settling is near
            // a megabyte in a debug build, and polled inline beneath the router it overflowed the stack.
            let (fleet, by) = (Arc::clone(self), parent.clone());
            let done = tokio::spawn(async move { fleet.started_commanded_once(&by, command).await }).await;
            answers.push(done.unwrap_or_else(|why| {
                Err(self.hosted_refusal(started_jobs::ABORTED, &format!("the command did not finish: {why}")))
            }));
        }
        Ok(answers)
    }

    async fn started_commanded_once(self: &Arc<Self>, parent: &str, command: StartedCommand) -> Result<StartedJob, Refusal> {
        // Read again for each command: the one before it may have ended or moved a child.
        let mut below = self.started_below(parent).await?;
        // A project's first mate reaches every live Job of its project too, to settle what they ask and to pause them, and no
        // more: ending, setting or starting one is for the Job that started it.
        let first_mate = self.operator_project_of(parent).await;
        if let Some(project) = first_mate.as_deref().filter(|_| settles_or_pauses(command.act)) {
            for (child, by) in self.project_jobs(project, parent).await? {
                if !below.iter().any(|(one, _)| one.id == child.id) {
                    below.push((child, by));
                }
            }
        }
        let first_mate = first_mate.is_some();
        let children: Vec<Child> = below.iter().map(|(child, _)| child.clone()).collect();
        let ruling = started_jobs::ruled(&children, &command).map_err(|refused| self.started_refused(refused))?;
        let id = command.session_id.as_str().to_string();
        let session_id = || SessionId::carried(&id);
        match ruling {
            Do::Withdraw => {
                Box::pin(self.closed_and_parked(CloseSession { session_id: session_id() })).await?;
            }
            Do::End { why } => {
                let begun = children.iter().any(|one| one.id == id && one.begun);
                let direct = below.iter().any(|(one, by)| one.id == id && by == parent);
                Box::pin(self.started_ended(parent, &id, &why, begun, direct)).await?;
            }
            // The first mate's pause waits for the Job's turn to end, and its Resume lifts only a pause it made. The call's own
            // task does not carry the caller, so it is named here.
            Do::Pause if first_mate => {
                Box::pin(self.first_mate_paused(PauseSession { session_id: session_id() })).await?;
            }
            Do::Pause => {
                Box::pin(self.session_paused(PauseSession { session_id: session_id() })).await?;
            }
            Do::Resume if first_mate => {
                Box::pin(self.first_mate_resumed(ResumeSession { session_id: session_id() })).await?;
            }
            Do::Resume => {
                Box::pin(self.session_resumed(ResumeSession { session_id: session_id() })).await?;
            }
            Do::Change { waits, .. } if !waits.is_empty() => Box::pin(self.waits_replaced(&id, waits)).await?,
            Do::Change { condition, base, .. } => {
                let was = self.one_wait_of(&id, self.open_waits_of(&id).await?)?;
                let change = ChangeWaiting {
                    waiting_session: session_id(),
                    condition,
                    base,
                    held: None,
                    workflow: None,
                    model: None,
                    effort: None,
                };
                Box::pin(self.wait_changed_by(id.clone(), was, WaitBy::Agent, change)).await?;
            }
            Do::Drop => Box::pin(self.wait_dropped(&id)).await?,
            Do::Start { delivery } => {
                Box::pin(self.session_begun(BeginSession { session_id: session_id(), delivery, message: None })).await?;
            }
            Do::Stop => {
                Box::pin(self.stop_session(StopSession { session_id: session_id() })).await?;
            }
            Do::Set { model, effort, workflow } => Box::pin(self.started_set(parent, &id, model, effort, workflow)).await?,
            Do::Answer { item_id, choice, text } => Box::pin(self.started_answered(parent, &id, item_id, choice, text, false, first_mate)).await?,
            Do::Approve { item_id } => Box::pin(self.started_answered(parent, &id, item_id, None, None, true, first_mate)).await?,
            Do::PassUp { item_id } => Box::pin(self.started_passed_up(parent, &id, item_id, first_mate)).await?,
        }
        self.started_job(&id, parent).await
    }

    /// `set`: the workflow as `set_session_workflow` sets it, marked on the Job's timeline as `parent`'s, the
    /// model and effort as `tune_session` keeps them, each as the person's pick, so the Job is told and a
    /// proposal being read leaves them be. An
    /// empty string clears a pick. **A value Fleet does not know is refused before anything is set.**
    async fn started_set(
        self: &Arc<Self>,
        parent: &str,
        id: &str,
        model: Option<String>,
        effort: Option<String>,
        workflow: Option<String>,
    ) -> Result<(), Refusal> {
        let clean = |one: Option<String>| one.map(|one| one.trim().to_string());
        let (model, effort, workflow) = (clean(model), clean(effort), clean(workflow));
        if let Some(model) = model.as_deref().filter(|model| !model.is_empty()) {
            if !self.models_on().iter().any(|on| on == model) {
                return Err(self.hosted_refusal(started_jobs::UNKNOWN_MODEL, &format!("model `{model}` is not one that is switched on")));
            }
        }
        if let Some(effort) = effort.as_deref().filter(|effort| !effort.is_empty()) {
            if crate::tuning::effort_of(effort).is_none() {
                return Err(self.hosted_refusal(started_jobs::UNKNOWN_EFFORT, &format!("effort `{effort}` is not low, medium, high, xhigh or max")));
            }
        }
        if let Some(workflow) = workflow {
            let workflow = Some(workflow).filter(|workflow| !workflow.is_empty());
            let by = ipc::ChangedBy::Parent { id: parent.to_string(), title: self.started_title(parent).await };
            self.workflow_put(id, workflow, by).await?;
        }
        if model.is_some() || effort.is_some() {
            let (_, hosting) = self.session_and_hosting(id).await?;
            let pick = |new: Option<String>, was: Option<String>| match new {
                Some(new) => Some(new).filter(|new| !new.is_empty()),
                None => was,
            };
            let tuned = TuneSession {
                harness: None,
                session_id: SessionId::carried(id),
                model: pick(model, hosting.model.clone()),
                effort: pick(effort, hosting.effort.clone()),
                mode: super::serving::mode_of(&hosting.mode),
            };
            self.tune_session(tuned).await?;
        }
        Ok(())
    }

    /// `answer` and `approve`: the item is settled as the person's answer settles it, and kept as the
    /// answer of `parent`, not his. **Only an item that asks a question, or asks for approval, is
    /// reached**: a permission, a handoff and Fleet's own cards stay the person's. An item that is gone is
    /// refused as the person's answer refuses it.
    async fn started_answered(
        self: &Arc<Self>,
        parent: &str,
        id: &str,
        item_id: String,
        choice: Option<u32>,
        text: Option<String>,
        approving: bool,
        first_mate: bool,
    ) -> Result<(), Refusal> {
        let job = self.started_job(id, parent).await?;
        // What is held for the project's first mate is its to settle, and no other caller's.
        if !first_mate && job.with_first_mate.iter().any(|one| one.id == item_id) {
            return Err(self.hosted_refusal(
                started_jobs::NOT_ANSWERABLE,
                &format!("item {item_id} of job {id} is held for its project's first mate, so it is not yours to settle"),
            ));
        }
        let waiting: Vec<ipc::WaitingItem> = job.with_parent.into_iter().chain(job.with_first_mate).chain(job.waiting_for).collect();
        if let Some(item) = waiting.iter().find(|one| one.id == item_id) {
            // A plan waiting on approval is approved as his Approve on its card approves it, marked as this Job's.
            if item.source == WaitingSource::Plan {
                let version = item.id.strip_prefix("plan:").and_then(|version| version.parse::<u32>().ok());
                return match (approving, version) {
                    (true, Some(version)) => {
                        Arc::clone(self).plan_approved_by(ipc::ApprovePlan { session_id: SessionId::carried(id), version }, Some(parent)).await?;
                        Ok(())
                    }
                    _ => Err(self.hosted_refusal(
                        started_jobs::NOT_ANSWERABLE,
                        &format!("item {item_id} is job {id}'s plan: approve it, or tell the job what to change with message_job"),
                    )),
                };
            }
            if !matches!(item.source, WaitingSource::AskCard | WaitingSource::Agent | WaitingSource::LapsedAsk) {
                return Err(self.hosted_refusal(started_jobs::NOT_ANSWERABLE, &format!("item {item_id} is not a question job {id} asked, so the person answers it")));
            }
            if approving && !item.approves {
                return Err(self.hosted_refusal(started_jobs::NOT_APPROVABLE, &format!("item {item_id} does not ask for approval")));
            }
        }
        // An item that asks for approval offers Approve first.
        let choice = if approving { Some(0) } else { choice };
        let said = AnswerWaiting { session_id: SessionId::carried(id), item_id, choice, text, mode: None, fixed: None, extras: Default::default() };
        Arc::clone(self).settle_answer(said, super::waiting::Answerer::Job(parent)).await?;
        Ok(())
    }

    /// `pass_up`: an item held for the Jobs above is the person's from now on, the same item on the Job's own row, so
    /// his answer goes to the Job. **Kept**, so it stays his whoever writes to the Job next.
    async fn started_passed_up(self: &Arc<Self>, parent: &str, id: &str, item_id: String, first_mate: bool) -> Result<(), Refusal> {
        let job = self.started_job(id, parent).await?;
        // The first mate's pass is kept apart from a parent's, so what a parent passed up still reaches it.
        let event = match (first_mate, job.with_first_mate.iter().any(|one| one.id == item_id), job.with_parent.iter().any(|one| one.id == item_id)) {
            (true, true, _) => crate::project_session::channel::PASSED_UP,
            (_, _, true) => crate::linked_following::PASSED_UP,
            _ => {
                return Err(self.hosted_refusal(
                    started_jobs::NOT_HELD,
                    &format!("item {item_id} of job {id} is not held for you: the person sees it already, or it is settled"),
                ));
            }
        };
        let now = self.now();
        self.store().lock().await.keep_linked_told(id, event, &item_id, &now).map_err(|why| self.ledger_fault(why))?;
        self.published_hosted(id).await?;
        Ok(())
    }

    fn started_refused(&self, refused: Refused) -> Refusal {
        match refused.code {
            started_jobs::BEGUN | started_jobs::ENDED => {
                Refusal::IllegalMove(ipc::WireError::raised(refused.code, refused.said, self.run_id()))
            }
            code => self.hosted_refusal(code, &refused.said),
        }
    }

    /// `end`: the child is told why, then closed as the person's End closes it, so its slot goes back
    /// and its work stays on its branch. **A child still on its card or in its wait has no agent to
    /// tell.** An issue it claimed through Fleet is handed back, naming the Job that ended it. `direct`
    /// is whether `parent` started it itself, which the notice says.
    async fn started_ended(self: &Arc<Self>, parent: &str, id: &str, why: &str, begun: bool, direct: bool) -> Result<(), Refusal> {
        let (manifest, claims) = {
            let store = self.store().lock().await;
            let manifest = store.session(id).ok().flatten().and_then(|one| one.manifest_id);
            let claims: Vec<(String, String)> = manifest
                .iter()
                .flat_map(|manifest| crate::backlog_closing::beads_issues_held(&store, manifest))
                .filter(|held| held.session == id)
                .filter_map(|held| Some((held.issue, held.detail.get(CLAIMED_AS)?.clone())))
                .collect();
            (manifest, claims)
        };
        let parent_title = self.started_title(parent).await;
        if begun {
            let above = if direct { "which started this job" } else { "which is above this job" };
            let text = format!("Job \"{parent_title}\" ({parent}), {above}, ended it: {why}. What you committed stays on your branch.");
            // A row only: it is closed on the next line, so a turn started here would be cut off.
            let _ = self.noted_by_fleet(id, &text, Notice::StartedJobEnded).await;
        }
        self.closed_and_parked(CloseSession { session_id: SessionId::carried(id) }).await?;
        if let Some(manifest) = manifest.filter(|_| !claims.is_empty()) {
            self.claims_handed_back(parent, &parent_title, id, &manifest, claims).await;
        }
        Ok(())
    }

    /// Hand each issue `id` claimed back in its repository's backlog, with a note naming `parent`. A
    /// backlog that would not take one is said in the parent's thread, and the end stands.
    async fn claims_handed_back(&self, parent: &str, parent_title: &str, id: &str, manifest: &str, claims: Vec<(String, String)>) {
        let Ok(served) = self.served_named(Some(&ipc::ManifestId::carried(manifest))) else { return };
        let project = self.project_of_job(id).await;
        let Some(backlog) = self.backlog_for_job(&served, project.as_deref()) else { return };
        let note = format!("Handed back: job \"{parent_title}\" ({parent}) ended job {id}");
        for (issue, actor) in claims {
            if let Err(why) = self.released_in_backlog(&served, Arc::clone(&backlog), &issue, &actor, &note).await {
                self.fleet_note(parent, format!("{issue} was not handed back from job {id}: {}: {}", why.doing, why.said)).await;
            }
        }
    }

    pub(super) async fn started_title(&self, id: &str) -> String {
        let found = self.store().lock().await.session(id).ok().flatten();
        found.and_then(|one| one.title).filter(|one| !one.is_empty()).unwrap_or_else(|| id.to_string())
    }
}

/// The Jobs `held`, a starter's links, name as started, as [`started_jobs::children_in`] reads them off its row:
/// oldest first, once each, and none given back. Read from the links, since building the whole row for each Job
/// in a tree held the store lock for seconds on a map.
fn children_held(held: &[store::KeptAttachment]) -> Vec<String> {
    let mut named: Vec<&store::KeptAttachment> = held.iter().filter(|one| one.kind == started_jobs::STARTED_TO).collect();
    named.sort_by(|a, b| a.since.cmp(&b.since));
    let mut ids: Vec<String> = Vec::new();
    for one in named {
        if one.state != store::AttachmentState::GivenBack && !ids.contains(&one.target) {
            ids.push(one.target.clone());
        }
    }
    ids
}

/// Whether `act` is one a project's first mate does to the Jobs of its project that it did not start.
fn settles_or_pauses(act: ipc::StartedAct) -> bool {
    matches!(act, ipc::StartedAct::Answer | ipc::StartedAct::Approve | ipc::StartedAct::PassUp | ipc::StartedAct::Pause | ipc::StartedAct::Resume)
}
