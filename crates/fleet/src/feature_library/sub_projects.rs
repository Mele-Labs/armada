//! Sub projects: the Jobs the owner picked in the Jobs list, kept under a name and his goal with the features they worked
//! in at the press, and the orchestrator, an ordinary Job that coordinates them. Fleet keeps only what he picked; the Jobs
//! list adds the live Jobs that join from `list_features`. `docs/concepts/feature-catalog.md`, *Sub projects*.
//!
//! **The Goal met? card is derived on every read** of the orchestrator's list, from the sub project and its Jobs, so a
//! restart keeps it. It stands once the orchestrator's `all_done` stands or every Job of it merged or ended. Agree folds
//! the sub project away and Not yet holds the card back until the orchestrator next calls `all_done`.
//!
//! **Fleet's half.** `fleet_feature_library::sub_projects` has what needs only the store; what stays here reaches a hosted Session, a model, the forge,
//! a repository or a project's session.

use std::sync::Arc;
use api::{HostedSessions, Refusal};
use ipc::{
    CloseSession, LandedPull, ManifestId, ReleaseSessionHolds, SendSessionMessage, SessionId, SessionRecord, SessionRow,
    SessionVoice, StartSession, StartSubProject, SubProject, SubProjects, TurnIntoOrchestrator, WireError,
};
use store::{AttachmentState, Holder, KeptSubProject, SessionState, Store, WriteError};
use crate::daemon::Fleet;
use crate::session_host::serving::NO_SUCH_SESSION;
use crate::started_jobs::STARTED_TO;

pub use fleet_feature_library::sub_projects::*;

impl Fleet {
    /// A Job of the project in `manifest`, titled `title`. Its id.
    async fn job_begun(&self, project: &str, manifest: &str, title: &str) -> Result<SessionId, Refusal> {
        let start = StartSession {
            project: Some(project.to_string()),
            manifest_id: ManifestId::carried(manifest),
            title: Some(title.to_string()),
            model: None,
            effort: None,
            mode: None,
            root: None,
            fork: None,
            request: None,
            after: None,
            held: false,
            project_rows: Vec::new(),
            on_your_words: None,
            workflow: None,
        };
        Ok(HostedSessions::start_session(self, start).await?.id)
    }

    /// Sends `text` to `session` as its next message. **Not an error** where it is refused: the Job stands, and its
    /// thread is where he sees it.
    async fn word_sent(self: &Arc<Self>, session: &str, text: String) {
        let _ = Arc::clone(self)
            .send_session_message(SendSessionMessage { session_id: SessionId::carried(session), text, attachments: Vec::new(), mentions: Vec::new(), sketches: Vec::new() })
            .await;
    }

    /// `start_sub_project`. **Nothing is kept on a refusal**, and the orchestrator is started before the sub project is
    /// kept, so one is never kept without it. Where a picked Job started others of the picked, it is the orchestrator
    /// instead ([`picked_parent`]), and no Job starts.
    pub(super) async fn sub_project_started(self: &Arc<Self>, start: StartSubProject) -> Result<SubProject, Refusal> {
        let name = start.name.trim();
        if name.is_empty() {
            return Err(self.feature_library().sub_project_refused(NO_NAME, "name the sub project"));
        }
        let goal = start.goal.trim();
        if goal.is_empty() {
            return Err(self.feature_library().sub_project_refused(NO_GOAL, "give the sub project a goal"));
        }
        if start.jobs.is_empty() {
            return Err(self.feature_library().sub_project_refused(NO_JOBS, "pick a Job to group"));
        }
        self.feature_writes_filed().await;
        let jobs: Vec<&str> = start.jobs.iter().map(SessionId::as_str).collect();
        let (features, parent) = {
            let store = self.store().lock().await;
            for job in &jobs {
                if store.session(job).map_err(|why| self.ledger_fault(why))?.is_none() {
                    return Err(Refusal::NotFound(WireError::raised(NO_SUCH_SESSION, format!("no job is named {job}"), self.run_id())));
                }
            }
            self.feature_library().filed_in(&store, &start.project, &jobs, &self.projects_held())?;
            let features = self.feature_library().features_held(&store, &start.project, &jobs)?;
            (features, picked_parent(&store, &jobs).map_err(|why| self.ledger_fault(why))?)
        };
        let mut kept = KeptSubProject {
            id: self.mint().ulid().as_str().to_lowercase(),
            project: start.project.clone(),
            name: name.to_string(),
            goal: goal.to_string(),
            jobs: jobs.iter().filter(|job| parent.as_deref() != Some(**job)).map(|job| job.to_string()).collect(),
            features,
            orchestrator: None,
            started_at: self.now().as_str().to_string(),
            not_yet_at: None,
            ended_at: None,
        };
        let (named, manifest) = self.feature_library().jobs_named(&kept).await?;
        // A picked Job that started others of the picked coordinates them already: it orchestrates, and its work stays.
        let orchestrator = match parent {
            Some(parent) => parent,
            None => self.job_begun(&kept.project, &manifest, &kept.goal).await?.as_str().to_string(),
        };
        kept.orchestrator = Some(orchestrator.clone());
        self.store().lock().await.put_sub_project(&kept).map_err(|why| self.ledger_fault(why))?;
        self.word_sent(&orchestrator, orchestrator_brief(&kept, &named)).await;
        Ok(wire_of(kept))
    }

    /// `list_sub_projects`. An open sub project kept without an orchestrator has one started here, **once**: the row is
    /// marked asked before the start, so a second read, or a start that failed, starts none.
    pub(super) async fn sub_projects_listed(self: &Arc<Self>, project: Option<String>, ended: bool) -> Result<SubProjects, Refusal> {
        let project = project.as_deref().map(str::trim).filter(|project| !project.is_empty());
        let mut kept = self.store().lock().await.sub_projects(project, ended).map_err(|why| self.ledger_fault(why))?;
        for one in kept.iter_mut().filter(|one| one.orchestrator.is_none() && one.ended_at.is_none()) {
            let at = self.now().as_str().to_string();
            if !self.store().lock().await.ask_sub_project_orchestrator(&one.id, &at).map_err(|why| self.ledger_fault(why))? {
                continue;
            }
            let (named, manifest) = self.feature_library().jobs_named(one).await?;
            let Ok(orchestrator) = self.job_begun(&one.project, &manifest, &one.goal).await else { continue };
            let orchestrator = orchestrator.as_str().to_string();
            self.store().lock().await.set_sub_project_orchestrator(&one.id, &orchestrator).map_err(|why| self.ledger_fault(why))?;
            one.orchestrator = Some(orchestrator.clone());
            self.word_sent(&orchestrator, orchestrator_brief(one, &named)).await;
        }
        Ok(SubProjects { sub_projects: kept.into_iter().map(wire_of).collect() })
    }

    /// `turn_into_orchestrator`. **The handoff is composed before anything moves**, so it names what the Job holds; then
    /// the first child is started, takes the Job's slot, branch and pull requests, and is told what it carries on. A
    /// hand that fails closes the child, so the Job stands as it was.
    pub(super) async fn orchestrator_turned(self: &Arc<Self>, turn: TurnIntoOrchestrator) -> Result<SubProject, Refusal> {
        let goal = turn.goal.trim();
        if goal.is_empty() {
            return Err(self.feature_library().sub_project_refused(NO_GOAL, "give the sub project a goal"));
        }
        let job = turn.session_id.as_str().to_string();
        self.feature_writes_filed().await;
        let (title, manifest, features) = {
            let store = self.store().lock().await;
            let session = store
                .session(&job)
                .map_err(|why| self.ledger_fault(why))?
                .ok_or_else(|| Refusal::NotFound(WireError::raised(NO_SUCH_SESSION, format!("no job is named {job}"), self.run_id())))?;
            let hosting = store.hosting(&job).map_err(|why| self.ledger_fault(why))?;
            let orchestrates = store.sub_project_orchestrated_by(&job).map_err(|why| self.ledger_fault(why))?.is_some();
            let Some(hosting) = hosting.filter(|_| session.state == SessionState::Live && !orchestrates) else {
                return Err(Refusal::IllegalMove(WireError::raised(
                    NOT_TURNABLE,
                    format!("job {job} has ended, runs outside Fleet or orchestrates a sub project already"),
                    self.run_id(),
                )));
            };
            self.feature_library().filed_in(&store, &turn.project, &[job.as_str()], &self.projects_held())?;
            let features = self.feature_library().features_held(&store, &turn.project, &[job.as_str()])?;
            (session.title.unwrap_or_else(|| job.clone()), hosting.manifest_id, features)
        };
        let mut context = self.handoff_of(&job).await?;
        let first = self.rows_of(&job).await?.into_iter().find_map(|row| match row {
            SessionRow::Message { from: SessionVoice::You, text, .. } if !text.trim().is_empty() => Some(text),
            _ => None,
        });
        if let Some(first) = first {
            let first: String = first.chars().take(crate::session_host::replacing::BRIEF_CHARS).collect();
            context.push_str(&format!("\n\nIts brief:\n{first}"));
        }
        let mut kept = KeptSubProject {
            id: self.mint().ulid().as_str().to_lowercase(),
            project: turn.project.clone(),
            name: title.clone(),
            goal: goal.to_string(),
            jobs: Vec::new(),
            features,
            orchestrator: Some(job.clone()),
            started_at: self.now().as_str().to_string(),
            not_yet_at: None,
            ended_at: None,
        };
        let child = self.job_begun(&kept.project, &manifest, &title).await?;
        let handed = self
            .session_holds_released(ReleaseSessionHolds { session_id: turn.session_id.clone(), to_session_id: Some(child.clone()), rows: None })
            .await;
        if let Err(refused) = handed {
            let _ = self.closed_and_parked(CloseSession { session_id: child }).await;
            return Err(refused);
        }
        let child = child.as_str().to_string();
        kept.jobs.push(child.clone());
        self.store().lock().await.put_sub_project(&kept).map_err(|why| self.ledger_fault(why))?;
        // Nested under the orchestrator, which follows it as it follows any Job it started.
        let _ = self.started_linked(&job, &child, &manifest, None, false).await;
        self.word_sent(
            &child,
            format!(
                "This job carries on the work of \"{title}\" ({job}), which now orchestrates the sub project \"{}\". Its slot, branch and pull requests were handed to you. What it left you is below.\n\n{context}",
                kept.name
            ),
        )
        .await;
        let brief = orchestrator_brief(&kept, &[(title.clone(), child.clone())]);
        self.word_sent(&job, format!("Your own work moved to \"{title}\" ({child}), the first Job of this sub project.\n\n{brief}")).await;
        let _ = self.published_hosted(&job).await;
        let _ = self.published_hosted(&child).await;
        Ok(wire_of(kept))
    }

    /// `answer_waiting` on a `goal_met` item: Agree folds the sub project away, Not yet keeps it open. **The agent is
    /// told nothing.** Settled in the store first, so a second answer finds it settled and is a 409.
    pub async fn goal_met_chosen(&self, session: &str, item: &str, choice: Option<u32>) -> Result<SessionRecord, Refusal> {
        let agree = match choice {
            Some(AGREE) => true,
            Some(NOT_YET) => false,
            _ => {
                return Err(self.hosted_refusal(
                    crate::session_host::waiting::SESSION_WAITING_EMPTY,
                    "whether the goal is met is answered by choosing Agree or Not yet",
                ))
            }
        };
        let id = item.strip_prefix(GOAL_MET).ok_or_else(|| self.settled_already())?;
        let at = self.now().as_str().to_string();
        let moved = {
            let mut store = self.store().lock().await;
            // The sub project must be this Job's: an id from another Job's list settles nothing here.
            let mine = store.sub_project(id).map_err(|why| self.ledger_fault(why))?.is_some_and(|one| one.orchestrator.as_deref() == Some(session));
            match (mine, agree) {
                (false, _) => false,
                (true, true) => store.end_sub_project(id, &at).map_err(|why| self.ledger_fault(why))?,
                (true, false) => store.sub_project_not_yet(id, &at).map_err(|why| self.ledger_fault(why))?,
            }
        };
        if !moved {
            return Err(self.settled_already());
        }
        self.published_hosted(session).await
    }

    /// A Job ended or merged a pull request: the orchestrator of each open sub project it is in is published, so its
    /// Goal met? card reaches Bridge when the last Job is done.
    pub async fn orchestrators_published(&self, member: &str) {
        let orchestrators: Vec<String> = {
            let store = self.store().lock().await;
            store
                .sub_projects(None, false)
                .unwrap_or_default()
                .into_iter()
                .filter(|one| {
                    one.jobs.iter().any(|job| job == member || crate::session_host::replacing::handed_to(&store, job).as_deref() == Some(member))
                })
                .filter_map(|one| one.orchestrator)
                .collect()
        };
        for orchestrator in orchestrators {
            let _ = self.published_hosted(&orchestrator).await;
        }
    }

    /// Whether `workflow`, in the repository `manifest`, declares `orchestrates`. None, or one the repository no longer
    /// holds, does not.
    fn workflow_orchestrates(&self, manifest: &str, workflow: Option<&str>) -> bool {
        let Some(workflow) = workflow else { return false };
        let Some(served) = self.repositories().serving(manifest) else { return false };
        served.workflows().get(&core_model::WorkflowId::carried(core_model::Ulid::carried(workflow))).is_some_and(|held| held.orchestrates())
    }

    /// A Job on a workflow that declares `orchestrates`, which orchestrates no open sub project, is kept as the
    /// orchestrator of a new one in its project: named with its title, its goal the first lines of its first message,
    /// and no Jobs until it starts some. **Called where the Job first runs and where it is moved onto such a
    /// workflow**, never on a read. It is sent no brief, since its workflow's steps say how to coordinate. A Job that
    /// took another's place, or is filed in no project, is kept as none.
    pub(crate) async fn orchestration_kept(&self, id: &str) {
        let (title, project) = {
            let store = self.store().lock().await;
            let (Ok(Some(session)), Ok(Some(hosting))) = (store.session(id), store.hosting(id)) else { return };
            if !self.workflow_orchestrates(&hosting.manifest_id, hosting.workflow.as_deref()) || session.state != SessionState::Live {
                return;
            }
            let Some(project) = hosting.project.filter(|one| !one.is_empty()) else { return };
            let replaces = store.attachments_of(&Holder::session(id)).unwrap_or_default().iter().any(|one| one.kind == crate::session_host::replacing::REPLACES);
            if replaces || !matches!(store.sub_project_orchestrated_by(id), Ok(None)) {
                return;
            }
            (session.title.map(|title| title.trim().to_string()).filter(|title| !title.is_empty()), project)
        };
        let first = self.rows_of(id).await.unwrap_or_default().into_iter().find_map(|row| match row {
            SessionRow::Message { from: SessionVoice::You | SessionVoice::Session { .. }, text, .. } if !text.trim().is_empty() => Some(text),
            _ => None,
        });
        let goal = first.as_deref().map(goal_of).filter(|goal| !goal.is_empty());
        let name = title.clone().or_else(|| goal.as_deref().and_then(|goal| goal.lines().next()).map(str::to_string)).unwrap_or_else(|| id.to_string());
        let kept = KeptSubProject {
            id: self.mint().ulid().as_str().to_lowercase(),
            project,
            goal: goal.unwrap_or_else(|| name.clone()),
            name,
            jobs: Vec::new(),
            features: Vec::new(),
            orchestrator: Some(id.to_string()),
            started_at: self.now().as_str().to_string(),
            not_yet_at: None,
            ended_at: None,
        };
        if let Err(why) = self.store().lock().await.put_sub_project(&kept) {
            self.session_warned(id, "the sub project of a job that orchestrates was not kept", format!("{why:?}"));
        }
    }

    /// What a Job that takes `old`'s place is told on top of the hand's context, where `old` orchestrates an open sub
    /// project: the orchestrator brief, so it knows it is the orchestrator once the hand is made.
    pub(crate) async fn orchestration_handed_brief(&self, old: &str) -> Option<String> {
        let kept = self.store().lock().await.sub_project_orchestrated_by(old).ok().flatten()?;
        let (named, _) = self.feature_library().jobs_named(&kept).await.ok()?;
        Some(orchestrator_brief(&kept, &named))
    }

    /// `new` took the place of `old` in a hand: it orchestrates the open sub project `old` did. **Called once the old Job
    /// has ended**, so a hand undone before then moves nothing.
    pub(crate) async fn orchestration_handed(&self, old: &str, new: &str) {
        let mut store = self.store().lock().await;
        let Ok(Some(kept)) = store.sub_project_orchestrated_by(old) else { return };
        if let Err(why) = store.set_sub_project_orchestrator(&kept.id, new) {
            drop(store);
            self.session_warned(new, "the job that took an orchestrator's place does not orchestrate its sub project", format!("{why:?}"));
        }
    }

    /// `new`, which `caller` started, joins the open sub project `caller` orchestrates, where it orchestrates one.
    pub(crate) async fn orchestrated_joined(&self, caller: &str, new: &str) {
        let mut store = self.store().lock().await;
        let Ok(Some(kept)) = store.sub_project_orchestrated_by(caller) else { return };
        if let Err(why) = store.join_sub_project(&kept.id, new) {
            drop(store);
            self.session_warned(new, "a job its orchestrator started did not join the sub project", format!("{why:?}"));
        }
    }

    /// Pull request `number` merged: [`Self::orchestrators_published`] for every Job that held it.
    pub async fn orchestrators_told_of_merge(&self, served: &crate::repositories::Served, number: u64) {
        let manifest = served.manifest().id().as_str().to_string();
        let holders: Vec<String> = self
            .store()
            .lock()
            .await
            .attachments_at("pr", &number.to_string(), Some(&manifest))
            .unwrap_or_default()
            .into_iter()
            .filter(|row| row.holder.kind == store::HolderKind::Session)
            .map(|row| row.holder.id)
            .collect();
        for holder in holders {
            self.orchestrators_published(&holder).await;
        }
    }
}

/// The picked Job that started the most of the other picked Jobs, by its `started_to` links: the first in his order on
/// a tie, and none where none started another. **One that has ended, or orchestrates an open sub project already, is
/// passed over**, as `turn_into_orchestrator` refuses it.
fn picked_parent(store: &Store, jobs: &[&str]) -> Result<Option<String>, WriteError> {
    let mut best: Option<(&str, usize)> = None;
    for &job in jobs {
        let live = store.session(job)?.is_some_and(|one| one.state == SessionState::Live);
        if !live || store.sub_project_orchestrated_by(job)?.is_some() {
            continue;
        }
        let started: Vec<String> = crate::session_host::replacing::held_healed(store, job)?
            .into_iter()
            .filter(|one| one.kind == STARTED_TO && one.state != AttachmentState::GivenBack)
            .map(|one| one.target)
            .collect();
        let count = jobs.iter().filter(|other| **other != job && started.iter().any(|one| one == **other)).count();
        if count > 0 && best.is_none_or(|(_, most)| count > most) {
            best = Some((job, count));
        }
    }
    Ok(best.map(|(job, _)| job.to_string()))
}

/// How many lines of its first message a Job on an orchestrating workflow gives its sub project as the goal.
const GOAL_LINES: usize = 3;

/// The goal of the sub project kept for a Job on an orchestrating workflow: the first lines of `first`, trimmed.
fn goal_of(first: &str) -> String {
    first.lines().map(str::trim).filter(|line| !line.is_empty()).take(GOAL_LINES).collect::<Vec<_>>().join("\n")
}

/// The Goal met? read for `session`, where it orchestrates an open sub project.
pub fn goal_ask(store: &Store, session: &str) -> Result<Option<GoalAsk>, WriteError> {
    let Some(kept) = store.sub_project_orchestrated_by(session)? else { return Ok(None) };
    let mut landed: Vec<(String, LandedPull)> = Vec::new();
    let mut members_done = !kept.jobs.is_empty();
    for job in &kept.jobs {
        // To him a hand is one Job: the one carrying its work now says whether it ended.
        let now = crate::session_host::replacing::handed_to(store, job).unwrap_or_else(|| job.clone());
        let mut merged = false;
        let chain: &[&str] = if now == *job { &[job.as_str()] } else { &[job.as_str(), now.as_str()] };
        for &id in chain {
            for pull in store.attachments_of(&Holder::session(id))?.into_iter().filter(|one| one.kind == "pr" && crate::build_record::merged(one)) {
                merged = true;
                let Ok(number) = pull.target.parse::<u64>() else { continue };
                if landed.iter().all(|(_, one)| one.number != number) {
                    let title = pull.detail.get("title").cloned().unwrap_or_default();
                    landed.push((pull.changed_at.clone(), LandedPull { number, title }));
                }
            }
        }
        let ended = store.session(&now)?.is_none_or(|one| one.state != SessionState::Live);
        members_done &= merged || ended;
    }
    landed.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(Some(GoalAsk { kept, members_done, landed: landed.into_iter().map(|(_, pull)| pull).collect() }))
}
