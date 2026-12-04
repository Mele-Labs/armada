//! A start a Job asks for goes to its project's first mate: **one door for new work**, so twenty Jobs do not start at once
//! on one Mac. Where the first mate runs, `start_another_job` from a Job makes no Job: the start is kept here, the first mate
//! is told it once with the project's building cap and how many of its Jobs build now, and it starts the work, folds it
//! into a running Job, queues it past the cap or files it, and says so with `settle_start`. The asking Job is told each.
//!
//! **Nothing waits on the first mate alone**: a start it leaves for [`HOLD`](crate::started_jobs::HOLD), or queues and then
//! stops running, starts as it would have with no first mate, in the asking Job's name (`first_mate_starts_lapsed`). Not
//! held: a plan group marked `own_job`, the first mate's own starts, and every start the person makes, which never come
//! through `start_another_job` from a Job, nor relayed by one as `apart`. `.armada/documents/first-mate.html`, *What goes first*.

use std::sync::Arc;

use api::Refusal;
use ipc::{HeldStart, HeldStartState, HeldStarts, SessionHeld, SessionId, SettleStart, StartAnotherSession, StartOutcome, StartToFirstMate, WireError};
use store::KeptFirstMateStart;

use crate::daemon::Fleet;

/// The refusal for a start the project does not keep.
pub const NO_SUCH_START: &str = "fleet.no_such_start";
/// The refusal for a settle that would not keep.
pub const START_REFUSED: &str = "fleet.start_refused";
/// The refusal for a settle of a start settled or lapsed already.
pub const START_SETTLED: &str = "fleet.start_settled";

/// What the store keeps for each state of a start.
const HELD: &str = "held";
const QUEUED: &str = "queued";
const SETTLED: &str = "settled";
const LAPSED: &str = "lapsed";

/// What the asking Job is answered where its start went to the first mate.
const SAID: &str = "The start went to this project's first mate, which starts it, folds it into a running Job or files it. You are told what it does.";

fn state_of(state: &str) -> HeldStartState {
    match state {
        QUEUED => HeldStartState::Queued,
        SETTLED => HeldStartState::Settled,
        LAPSED => HeldStartState::Lapsed,
        _ => HeldStartState::Held,
    }
}

fn start_of(kept: KeptFirstMateStart) -> HeldStart {
    let asked = ipc::decode_body::<StartAnotherSession>("a held start", kept.start.as_bytes()).ok();
    let outcome = kept.outcome.as_deref().and_then(|outcome| ipc::decode_body::<StartOutcome>("a start settled", outcome.as_bytes()).ok());
    HeldStart {
        id: kept.id,
        project: kept.project,
        job: kept.job,
        title: kept.title,
        message: kept.message,
        kind: asked.as_ref().and_then(|one| one.kind.clone()),
        workflow: asked.and_then(|one| one.workflow),
        held_at: kept.held_at,
        state: state_of(&kept.state),
        outcome,
        settled_at: kept.settled_at,
    }
}

/// What the first mate is sent of a start held for it.
fn start_said(asker: &str, job: &str, id: &str, start: &StartAnotherSession, repository: &str, cap: Option<u32>, building: usize, lead: bool) -> String {
    let hold = crate::started_jobs::HOLD.as_secs() / 60;
    let cap = match cap {
        Some(cap) => format!("His building cap for this project is {cap} Jobs at once, and {building} of its Jobs are building now."),
        None => format!("He set no building cap for this project, and {building} of its Jobs are building now."),
    };
    format!(
        "Job \"{asker}\" ({job}) asked to start a Job, and the start is held for you as start {id}: \"{}\" in repository {repository}.\n\n\
         Its brief:\n{}\n\n{cap} Read get_vitals for the machine. \
         Start it with start_another_job naming the repository, fold it into a running Job with tell_session, file it with file_ask, \
         or start it later past the cap. Then settle it with settle_start naming start {id}, and a filed one with the ask_id file_ask answered. \
         Or settle it `allowed`, and Fleet starts it as the Job asked, in that Job's name. \
         Start nothing from a filed ask unasked. \
         If you do nothing it starts by itself after {hold} minutes.{led}",
        start.title.trim(),
        start.message.trim(),
        led = if lead {
            " This Job is a lead: a Job it starts is one of its own, so to start this one settle it `allowed` rather than starting it yourself."
        } else {
            ""
        },
    )
}

/// What the asking Job is told of a start the first mate settled.
fn outcome_said(title: &str, outcome: &StartOutcome) -> String {
    match outcome {
        StartOutcome::Started { session_id } => format!("This project's first mate started Job {session_id} for your start \"{title}\"."),
        StartOutcome::Folded { session_id } => format!("This project's first mate folded your start \"{title}\" into Job {session_id}, which takes the work on."),
        StartOutcome::Filed { reference } => format!("This project's first mate filed your start \"{title}\" as ask {reference} and started no Job."),
        StartOutcome::Queued => format!("This project's first mate queued your start \"{title}\" and starts it later, when the project's Jobs building allow."),
        StartOutcome::Allowed => format!("This project's first mate let your start \"{title}\" run as you asked."),
        StartOutcome::Dropped { reason } => format!("This project's first mate started nothing for your start \"{title}\": {reason}"),
    }
}

impl Fleet {
    /// Where `me`'s start goes to its project's first mate, the start kept, the first mate told and the answer for `me`.
    /// **`None` starts it as before**: `me` is the first mate, the start is `apart`, which is his own ask a Job relays, the
    /// start hands a group of its plan marked `own_job`, or `me`'s project has no first mate running.
    pub(crate) async fn start_held_for_first_mate(self: &Arc<Self>, me: &str, start: &StartAnotherSession) -> Result<Option<SessionHeld>, Refusal> {
        if start.apart || self.session_is_the_operator(me) || self.starts_own_job(me, start.group.as_deref()).await {
            return Ok(None);
        }
        let Some(project) = self.project_of_job(me).await else { return Ok(None) };
        let Some(mate) = self.first_mate_to_wake(&project).await else { return Ok(None) };
        let id = self.mint().ulid().as_str().to_lowercase();
        let encoded = ipc::encode(start).map_err(|why| Refusal::Fault(WireError::raised(START_REFUSED, why.to_string(), self.run_id())))?;
        let kept = KeptFirstMateStart {
            id: id.clone(),
            project: project.clone(),
            job: me.to_string(),
            title: start.title.trim().to_string(),
            message: start.message.trim().to_string(),
            start: encoded,
            held_at: self.now().as_str().to_string(),
            state: HELD.to_string(),
            outcome: None,
            settled_at: None,
        };
        let (asker, repository, lead) = {
            let mut store = self.store().lock().await;
            store.keep_first_mate_start(&kept).map_err(|why| self.ledger_fault(why))?;
            let asker = store.session(me).ok().flatten().and_then(|one| one.title).unwrap_or_else(|| me.to_string());
            let own = store.hosting(me).ok().flatten().map(|one| one.manifest_id).unwrap_or_default();
            let lead = store.sub_project_orchestrated_by(me).ok().flatten().is_some();
            (asker, start.manifest_id.as_ref().map_or(own, |named| named.as_str().to_string()), lead)
        };
        let cap = self.first_mate_of(&project).await.ok().and_then(|contract| contract.building_cap);
        let building = self.jobs_building(&project, &mate).await;
        let _ = self.told_the_first_mate(&mate, &start_said(&asker, me, &id, start, &repository, cap, building, lead)).await;
        Ok(Some(SessionHeld {
            session_id: SessionId::carried(""),
            title: kept.title,
            fork: false,
            held: true,
            to_first_mate: Some(StartToFirstMate { start: id, said: SAID.to_string() }),
        }))
    }

    /// Whether `group` names a group of `me`'s plan that goes to a Job of its own.
    async fn starts_own_job(&self, me: &str, group: Option<&str>) -> bool {
        let Some(group) = group.map(str::trim).filter(|group| !group.is_empty()) else { return false };
        let plan = self.store().lock().await.session_plan(me).ok().flatten();
        plan.is_some_and(|plan| plan.groups.iter().any(|one| one.id == group && one.own_job))
    }

    /// How many of `project`'s Jobs build now: live, not paused, not held on a start card and **mid-turn**, its first mate's
    /// own session left out. A Job idle between turns, on an open pull request say, is not building and fills none of the cap.
    pub(super) async fn jobs_building(&self, project: &str, mate: &str) -> usize {
        let live = self.store().lock().await.live_hostings_of_project(project).unwrap_or_default();
        live.iter()
            .filter(|one| one.session_id != mate && one.paused_at.is_none() && !one.start_held)
            .filter(|one| matches!(self.hosts().of(&one.session_id).state().turn, ipc::SessionTurn::Working { .. }))
            .count()
    }

    /// `list_held_starts`.
    pub async fn held_starts_listed(&self, project: String) -> Result<HeldStarts, Refusal> {
        let project = self.operator_project_known(&project).await?;
        let kept = self.store().lock().await.first_mate_starts_of(&project).map_err(|why| self.ledger_fault(why))?;
        Ok(HeldStarts { starts: kept.into_iter().map(start_of).collect() })
    }

    /// `settle_start`: what the first mate did with a start, kept, and the asking Job told once.
    pub async fn start_settled(self: &Arc<Self>, project: String, start: String, settle: SettleStart) -> Result<HeldStart, Refusal> {
        let project = self.operator_project_known(&project).await?;
        let kept = self.store().lock().await.first_mate_start(&start).map_err(|why| self.ledger_fault(why))?.filter(|one| one.project == project);
        let Some(kept) = kept else {
            return Err(Refusal::NotFound(WireError::raised(NO_SUCH_START, format!("project {project} keeps no start {start}"), self.run_id())));
        };
        let refused = |why: String| Refusal::Unacceptable(WireError::raised(START_REFUSED, format!("nothing was kept: {why}"), self.run_id()));
        match &settle.outcome {
            StartOutcome::Started { session_id } | StartOutcome::Folded { session_id } => {
                if session_id.trim().is_empty() {
                    return Err(refused("the Job is blank".to_string()));
                }
                if self.store().lock().await.session(session_id.trim()).map_err(|why| self.ledger_fault(why))?.is_none() {
                    return Err(refused(format!("no Job {} is known", session_id.trim())));
                }
            }
            StartOutcome::Filed { reference } => {
                // The ask `file_ask` answered, filed in this project.
                let filed = self.store().lock().await.ask(reference.trim()).map_err(|why| self.ledger_fault(why))?;
                if !filed.is_some_and(|ask| ask.project.as_deref() == Some(project.as_str())) {
                    return Err(refused(format!("no ask `{}` is filed in this project; file it with file_ask and give the ask_id it answers", reference.trim())));
                }
            }
            StartOutcome::Dropped { reason } if reason.trim().is_empty() => return Err(refused("the reason is blank".to_string())),
            _ => {}
        }
        let queued = settle.outcome == StartOutcome::Queued;
        let outcome = ipc::encode(&settle.outcome).map_err(|why| refused(why.to_string()))?;
        let at = self.now().as_str().to_string();
        let state = if queued { QUEUED } else { SETTLED };
        let moved = self.store().lock().await.move_first_mate_start(&kept.id, state, Some(&outcome), &at).map_err(|why| self.ledger_fault(why))?;
        if !moved {
            let said = format!("start {} is {} already, and nothing changed", kept.id, kept.state);
            return Err(Refusal::IllegalMove(WireError::raised(START_SETTLED, said, self.run_id())));
        }
        // Let run: Fleet starts it now, as the Job's own call would have, and the Job is told what came of it.
        if settle.outcome == StartOutcome::Allowed {
            Arc::clone(self).allowed_start_begun(kept.clone()).await;
            let read = self.store().lock().await.first_mate_start(&kept.id).map_err(|why| self.ledger_fault(why))?;
            return Ok(start_of(read.unwrap_or(kept)));
        }
        // A start queued again changes nothing the Job does not know.
        if !queued || kept.state != QUEUED {
            let _ = self.told_of_its_start(&kept.job, &outcome_said(&kept.title, &settle.outcome)).await;
        }
        let read = self.store().lock().await.first_mate_start(&kept.id).map_err(|why| self.ledger_fault(why))?;
        Ok(start_of(read.unwrap_or(kept)))
    }

    /// Once a tick: each start held past [`HOLD`](crate::started_jobs::HOLD), and each queued one whose first mate no longer
    /// runs, marked lapsed and started as it would have been with no first mate, in the asking Job's name. The Job is told.
    pub async fn first_mate_starts_lapsed(self: &Arc<Self>) {
        let Some(now) = self.now().epoch_millis() else { return };
        let open = self.store().lock().await.first_mate_starts_open().unwrap_or_default();
        for kept in open {
            let goes = match kept.state.as_str() {
                QUEUED => self.first_mate_to_wake(&kept.project).await.is_none(),
                // A time nothing can read lapses at once, so nothing stays hidden.
                _ => crate::started_jobs::lapses_at(&kept.held_at).is_none_or(|lapses| lapses <= now),
            };
            if !goes {
                continue;
            }
            let at = self.now().as_str().to_string();
            if !self.store().lock().await.move_first_mate_start(&kept.id, LAPSED, None, &at).unwrap_or(false) {
                continue;
            }
            self.lapsed_start_begun(kept).await;
        }
    }

    /// A start the first mate let run, started in the asking Job's name, and the Job told what came of it. Boxed, so
    /// starting a Job does not grow `start_settled`'s frame past a test thread's stack.
    fn allowed_start_begun(self: Arc<Self>, kept: KeptFirstMateStart) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
        Box::pin(async move { self.allowed_start_run(&kept).await })
    }

    async fn allowed_start_run(self: &Arc<Self>, kept: &KeptFirstMateStart) {
        let said = outcome_said(&kept.title, &StartOutcome::Allowed);
        let said = match ipc::decode_body::<StartAnotherSession>("a held start", kept.start.as_bytes()) {
            Ok(start) => match self.another_session_started_by(kept.job.clone(), start).await {
                Ok(held) if held.held => format!("{said} It is Job {}, waiting on his Start.", held.session_id.as_str()),
                Ok(held) => format!("{said} It started as Job {}.", held.session_id.as_str()),
                Err(refusal) => format!("{said} Starting it was refused: {}", refusal.error().message),
            },
            Err(fault) => {
                self.warned("a start held for a first mate did not read, so it was not started", format!("{}: {fault}", kept.id));
                format!("{said} It could not be started. Start it again.")
            }
        };
        let _ = self.told_of_its_start(&kept.job, &said).await;
    }

    /// A lapsed start, started in the asking Job's name as its own call would have, and the Job told what came of it.
    async fn lapsed_start_begun(self: &Arc<Self>, kept: KeptFirstMateStart) {
        let why = match kept.state.as_str() {
            QUEUED => "This project's first mate queued your start and then stopped".to_string(),
            _ => format!("This project's first mate did not settle your start in {} minutes", crate::started_jobs::HOLD.as_secs() / 60),
        };
        let said = match ipc::decode_body::<StartAnotherSession>("a held start", kept.start.as_bytes()) {
            Ok(start) => match self.another_session_started_by(kept.job.clone(), start).await {
                Ok(held) if held.held => format!("{why}, so \"{}\" is Job {}, waiting on his Start.", kept.title, held.session_id.as_str()),
                Ok(held) => format!("{why}, so \"{}\" started as Job {}.", kept.title, held.session_id.as_str()),
                Err(refusal) => format!("{why}, and starting \"{}\" was refused: {}", kept.title, refusal.error().message),
            },
            Err(fault) => {
                self.warned("a start held for a first mate did not read, so it was not started", format!("{}: {fault}", kept.id));
                format!("{why}, and \"{}\" could not be started. Start it again.", kept.title)
            }
        };
        let _ = self.told_of_its_start(&kept.job, &said).await;
    }
}
