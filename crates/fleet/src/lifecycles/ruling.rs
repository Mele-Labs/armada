//! Running the rules a Job started with: what happens to it is handed to the engine, and what the
//! engine plans is kept.
//!
//! **Four things are heard.** An instance moved (every reader comes through
//! [`Fleet::lifecycle_seen`]), a gate of the Job's plan closed, a step started or ended, and the Job
//! did something (opened its pull request, landed, ended). The Job's own events are found by
//! comparing two looks at it, from the tap that already hears every Job's row change ([`looking`]).
//! **A step moment is a gate row's**: a group's stretch ends when its gate closes and the next one
//! starts, and the first starts when the plan is first recorded.
//!
//! **Planned in one hold of the store, with the pairs that made the plan**, so a Fleet that stops
//! between hearing and doing neither loses an act nor plans it twice. Doing it is [`super::acting`]'s.
//!
//! **A Job with no copy is never planned for**: the check is a row, and no file is read for it.
//!
//! **The files the Job's pull request changes are read from the forge only where a rule heard now asks**
//! (a `changes` condition), before the store is held, and never on the Job's start, when it has no pull
//! request. A Job whose pull request the forge will not answer for reads as changing nothing, so such a
//! rule does not run.

use core_model::rule::{JobEvent, Occurrence};
use core_model::{InstanceRef, Moved, StepId, Standing};
use fleet_lifecycles::ruling::asks_changed_files;
use ipc::{SessionRecord, SessionState};
use store::{KeptGate, KeptPlanGroup, KeptSeen, Store};

use super::copying::copy_of;
use super::holding::Transition;
use super::pulling::{latest_of, pulls_held};
pub use fleet_lifecycles::ruling::{facts_from, facts_of, gate_moments, plan_and_keep, stretch_after};
use super::looking::{happened_between, same_look, Happened};
use super::taking_on::{landed, opened_pull_request};
use crate::daemon::Fleet;

impl Fleet {
    /// Freeze the lifecycles and rules that apply to the Job's repository, and tell its rules the
    /// Job started. **Nothing here fails the start**: a Job whose copy could not be kept has none,
    /// and runs as a Job from before rules did.
    pub async fn job_copy_frozen(&self, session: &str, manifest: &str) {
        let project = self.project_of_job(session).await;
        let Ok(copy) = self.job_copy_for(manifest, project.as_deref()) else { return };
        let at = self.now().as_str().to_string();
        let writes = self.writes_in(Some(manifest), project.as_deref());
        let kept = {
            let mut store = self.store().lock().await;
            if !store.freeze_job_copy(session, &at, &copy).unwrap_or(false) {
                return;
            }
            let workflow = store.hosting(session).ok().flatten().and_then(|hosting| hosting.workflow);
            let facts = facts_from(&KeptSeen::default(), workflow.as_deref(), None);
            let started = Occurrence::job(JobEvent::Started, "started");
            let built_in = self.built_in_lifecycles_in(Some(manifest), project.as_deref());
            plan_and_keep(&mut store, session, &started, &facts, &at, &writes, built_in).unwrap_or_default()
        };
        self.rules_published(session, &kept).await;
    }

    /// An instance of the Job moved: hand its rules the move a reader just made.
    pub async fn rules_heard_move(&self, session: &str, transition: &Transition, move_id: i64) {
        let stamp = format!("{}#{move_id}", transition.at);
        let seen = Occurrence::entered(transition.instance.clone(), transition.moved.clone(), &stamp);
        self.rules_heard(session, &seen).await;
    }

    /// Hand `seen` to the Job's rules, with the Job as the last look left it.
    pub async fn rules_heard(&self, session: &str, seen: &Occurrence) {
        let at = self.now().as_str().to_string();
        let changed = self.changed_files_asked(session, std::slice::from_ref(seen)).await;
        let kept = {
            let mut store = self.store().lock().await;
            if !store.has_job_copy(session).unwrap_or(false) {
                return;
            }
            let Ok(facts) = facts_of(&store, session, changed) else { return };
            let writes = self.writes_for_job(&store, session);
            let built_in = self.built_in_lifecycles_of_job(&store, session);
            plan_and_keep(&mut store, session, seen, &facts, &at, &writes, built_in).unwrap_or_default()
        };
        self.rules_published(session, &kept).await;
    }

    /// Hand every live Job's rules the moves its instances made that they have not seen. **For a
    /// Fleet that stopped between keeping a move and hearing it**: a move a rule has seen is found
    /// in what it ran for and plans nothing, so this is safe to run on every start.
    pub async fn rules_caught_up(&self) {
        let at = self.now().as_str().to_string();
        let jobs = self.store().lock().await.live_job_copies().unwrap_or_default();
        for session in jobs {
            let seen: Vec<Occurrence> = {
                let store = self.store().lock().await;
                let Some(copy) = copy_of(&store, &session, self.built_in_lifecycles_of_job(&store, &session)) else { continue };
                let Ok(moves) = store.lifecycle_moves_of(&session) else { continue };
                moves
                    .into_iter()
                    .filter_map(|one| {
                        let found = copy.lifecycles.iter().find(|lifecycle| lifecycle.id().as_str() == one.lifecycle);
                        let instance = found.and_then(|lifecycle| InstanceRef::of(lifecycle, &one.key).ok());
                        let moved = Standing::from_wire(&one.from).zip(Standing::from_wire(&one.to));
                        let (instance, (from, to)) = instance.zip(moved)?;
                        Some(Occurrence::entered(instance, Moved { from, to }, &format!("{}#{}", one.at, one.id)))
                    })
                    .collect()
            };
            let changed = self.changed_files_asked(&session, &seen).await;
            let kept = {
                let mut store = self.store().lock().await;
                self.rules_planned(&mut store, &session, &seen, &at, changed)
            };
            self.rules_published(&session, &kept).await;
        }
    }

    /// The row changed: find what happened to the Job since the last look, and hand it to its rules.
    pub async fn rules_looked_at(&self, record: &SessionRecord) {
        let session = record.id.as_str();
        // The Job's own steps, so a step it added or moved is the one its rules read.
        let step = match (record.manifest_id.as_ref(), record.workflow.as_deref(), record.workflow_step) {
            (Some(manifest), Some(workflow), Some(at)) => self
                .job_rail_steps(session, manifest.as_str(), workflow)
                .await
                .and_then(|steps| steps.get(at as usize).map(|one| one.id.clone())),
            _ => None,
        };
        let now = KeptSeen {
            step: None,
            pull_request_opened: opened_pull_request(&record.attachments),
            landed: landed(&record.attachments),
            ended: record.state == SessionState::Ended,
            events: 0,
        };
        let at = self.now().as_str().to_string();
        // What happened, for the forge to be read before the store is held; heard below from a fresh look.
        let happened: Vec<Occurrence> = {
            let store = self.store().lock().await;
            if !store.has_job_copy(session).unwrap_or(false) {
                return;
            }
            let before = store.job_seen(session).ok().flatten().unwrap_or_default();
            happened_between(&before, &now).into_iter().map(|happened| Occurrence::job(job_event(happened), "")).collect()
        };
        let changed = self.changed_files_asked(session, &happened).await;
        let kept = {
            let mut store = self.store().lock().await;
            if !store.has_job_copy(session).unwrap_or(false) {
                return;
            }
            let before = store.job_seen(session).ok().flatten().unwrap_or_default();
            if same_look(&before, &now) {
                return;
            }
            // The step is read for an `if` and is never kept or compared: a look is kept without it.
            let facts = facts_from(&KeptSeen { step, ..now.clone() }, record.workflow.as_deref(), changed);
            let writes = self.writes_for_job(&store, session);
            let mut kept = Vec::new();
            let mut counted = before.events;
            for happened in happened_between(&before, &now) {
                counted += 1;
                let stamp = format!("look-{counted}");
                let seen = Occurrence::job(job_event(happened), &stamp);
                let built_in = self.built_in_lifecycles_of_job(&store, session);
                kept.extend(plan_and_keep(&mut store, session, &seen, &facts, &at, &writes, built_in).unwrap_or_default());
            }
            let _ = store.keep_job_seen(session, &KeptSeen { events: counted, ..now });
            kept
        };
        self.rules_published(session, &kept).await;
    }

    /// Gates of the Job's plan closed just now (`closed` are rows written now, and none else). For each,
    /// in order: every group of the stretch it ends has its step end, the gate's kind closes, and every
    /// group of the next stretch has its step start. **A stretch is the groups from just after the
    /// previous gated group to this one**, so a group with no gate runs on into the next gated one.
    ///
    /// Each stamp names the row it came from, so a second hearing of one close plans nothing.
    pub async fn rules_gates_closed(&self, session: &str, closed: &[KeptGate]) {
        let at = self.now().as_str().to_string();
        let seen: Vec<Occurrence> = {
            let store = self.store().lock().await;
            if !store.has_job_copy(session).unwrap_or(false) {
                return;
            }
            let Some(plan) = store.session_plan(session).ok().flatten() else { return };
            closed.iter().flat_map(|row| gate_moments(&plan.groups, row)).collect()
        };
        let changed = self.changed_files_asked(session, &seen).await;
        let kept = {
            let mut store = self.store().lock().await;
            self.rules_planned(&mut store, session, &seen, &at, changed)
        };
        self.rules_published(session, &kept).await;
    }

    /// The first version of a plan was recorded: the first stretch starts.
    pub async fn rules_plan_first_recorded(&self, session: &str, groups: &[KeptPlanGroup]) {
        let at = self.now().as_str().to_string();
        let seen: Vec<Occurrence> = stretch_after(groups, None)
            .map(|group| Occurrence::step_started(StepId::new(&group.id), &format!("plan:first:{}", group.id)))
            .collect();
        let changed = self.changed_files_asked(session, &seen).await;
        let kept = {
            let mut store = self.store().lock().await;
            if !store.has_job_copy(session).unwrap_or(false) {
                return;
            }
            self.rules_planned(&mut store, session, &seen, &at, changed)
        };
        self.rules_published(session, &kept).await;
    }

    /// Hand each of `seen` to the Job's rules, in one hold of the store. The ids of the acts kept.
    fn rules_planned(&self, store: &mut Store, session: &str, seen: &[Occurrence], at: &str, changed: Option<Vec<String>>) -> Vec<i64> {
        if seen.is_empty() || !store.has_job_copy(session).unwrap_or(false) {
            return Vec::new();
        }
        let Ok(facts) = facts_of(store, session, changed) else { return Vec::new() };
        let writes = self.writes_for_job(store, session);
        let mut kept = Vec::new();
        for one in seen {
            let built_in = self.built_in_lifecycles_of_job(store, session);
            kept.extend(plan_and_keep(store, session, one, &facts, at, &writes, built_in).unwrap_or_default());
        }
        kept
    }

    /// The files the Job's pull request changes, where a rule heard at one of `seen` asks
    /// ([`asks_changed_files`]). `None` where none asks, the Job holds no pull request, or the forge
    /// would not say.
    async fn changed_files_asked(&self, session: &str, seen: &[Occurrence]) -> Option<Vec<String>> {
        if seen.is_empty() {
            return None;
        }
        let (manifest, number) = {
            let store = self.store().lock().await;
            let copy = copy_of(&store, session, self.built_in_lifecycles_of_job(&store, session))?;
            if !asks_changed_files(&copy.rules, seen) {
                return None;
            }
            let manifest = store.session(session).ok().flatten()?.manifest_id?;
            (manifest, latest_of(&pulls_held(&store, session).ok()?)?)
        };
        self.pull_request_files(&manifest, number).await.ok()
    }

    /// Draw the Job again where its rules kept something, so an Asks item reaches Bridge and the
    /// Workflow view shows an act at once, and wake whoever does what was planned.
    async fn rules_published(&self, session: &str, kept: &[i64]) {
        if !kept.is_empty() {
            self.rule_acts().wake();
            let _ = self.published_hosted(session).await;
            self.job_lifecycles_published(session).await;
        }
    }
}

/// The rule moment a thing the Job did is.
fn job_event(happened: Happened) -> JobEvent {
    match happened {
        Happened::PullRequestOpened => JobEvent::PullRequestOpened,
        Happened::Landed => JobEvent::Landed,
        Happened::Ended => JobEvent::Ended,
    }
}
