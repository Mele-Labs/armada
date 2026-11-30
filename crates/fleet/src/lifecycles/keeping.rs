//! Marking a Job as one that holds instances, taking them on as its ledger names them, and reading
//! the events Fleet itself hears.
//!
//! **The tap hears every Job's row change**, as the rail's and the linked Sessions' do, and does its
//! work only when something a Job holds moved. A Job with no mark in `lifecycle_jobs` is left alone,
//! which is every Job that was running before lifecycles existed.

use std::collections::HashMap;
use std::sync::Arc;

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use core_model::{Lifecycle, Observed, StepId};
use ipc::{AttachmentState, Event, SessionRecord, SessionState};
use store::KeptRead;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use super::holding::{read_instance, rebuilt, subject_of, Transition};
use super::reading::{fleet_fact, JobSeen};
use super::taking_on::{holds, landed, opened_pull_request, started_by};
use crate::daemon::Fleet;

pub(super) const TICKET: &str = "ticket";
pub(super) const PULL_REQUEST: &str = "pr";
pub(super) const JOB: &str = "job";
pub(super) const DEPLOY: &str = "deploy";

/// What of a row decides whether anything a Job holds moved.
type Row = (String, String, AttachmentState, String, String);

#[derive(PartialEq, Eq)]
struct Fingerprint {
    rows: Vec<Row>,
    ended: bool,
    step: Option<u32>,
}

fn fingerprint(record: &SessionRecord) -> Fingerprint {
    let detail = |row: &ipc::Attachment, key: &str| row.detail.get(key).cloned().unwrap_or_default();
    Fingerprint {
        rows: record
            .attachments
            .iter()
            .filter(|row| matches!(row.kind.as_str(), "issue" | "pr" | "started_by"))
            .map(|row| (row.kind.clone(), row.target.clone(), row.state, detail(row, "pull_requests"), detail(row, "state")))
            .collect(),
        ended: record.state == SessionState::Ended,
        step: record.workflow_step,
    }
}

/// Start taking instances on and reading Fleet's own events. Production starts it beside the
/// rail's, and a test starts it itself.
pub fn keep_the_lifecycles<H, V, W>(fleet: Arc<Fleet<H, V, W>>) -> JoinHandle<()>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    let (tell, mut heard) = mpsc::unbounded_channel::<SessionRecord>();
    let (clear, mut cleared) = mpsc::unbounded_channel::<String>();
    fleet.events().tap(move |event| match event {
        Event::SessionChanged(record) => {
            if record.manifest_id.is_some() && !fingerprint(record).rows.is_empty() {
                let _ = tell.send(record.clone());
            }
        }
        // What a Job holds moved: whether that was the last thing holding it open is asked of the store.
        Event::JobLifecyclesChanged(held) => {
            let _ = clear.send(held.session_id.as_str().to_string());
        }
        _ => {}
    });
    let telling = Arc::clone(&fleet);
    tokio::spawn(async move {
        // A Job told to wait may have nothing holding it by now, with no move left to say so.
        let told_to_wait = telling.store().lock().await.lifecycle_jobs_held().unwrap_or_default();
        for job in told_to_wait {
            telling.lifecycles_clear_told(&job).await;
        }
        while let Some(job) = cleared.recv().await {
            telling.lifecycles_clear_told(&job).await;
        }
    });
    tokio::spawn(async move {
        let mut last: HashMap<String, Fingerprint> = HashMap::new();
        while let Some(record) = heard.recv().await {
            let (id, print) = (record.id.as_str().to_string(), fingerprint(&record));
            if last.get(&id) == Some(&print) {
                continue;
            }
            fleet.lifecycles_moved(record).await;
            last.insert(id, print);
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
    /// What a Job's row says it holds now: instances taken on, and a Job it started read.
    pub(crate) async fn lifecycles_moved(self: &Arc<Self>, record: SessionRecord) {
        let id = record.id.as_str().to_string();
        if self.store().lock().await.is_lifecycle_job(&id).unwrap_or(false) {
            self.lifecycles_taken_on(&id, &record).await;
        }
        if let Some(parent) = started_by(&record.attachments) {
            self.job_started_by(parent, &record).await;
        }
    }

    /// The tickets and pull requests the Job's ledger names, taken on once each. **A pull request
    /// is linked to the tickets it is for**, and takes a link a later row names.
    async fn lifecycles_taken_on(&self, id: &str, record: &SessionRecord) {
        let held = holds(&record.attachments);
        let at = self.now().as_str().to_string();
        let changed = {
            let mut store = self.store().lock().await;
            let before = store.lifecycle_instances_of(id).unwrap_or_default();
            for ticket in &held.tickets {
                let _ = store.take_on_lifecycle_instance(id, TICKET, ticket, &[], &at);
            }
            for pull in &held.pull_requests {
                let links: Vec<(&str, &str)> = pull.tickets.iter().map(|ticket| (TICKET, ticket.as_str())).collect();
                let _ = store.take_on_lifecycle_instance(id, PULL_REQUEST, &pull.number, &links, &at);
            }
            store.lifecycle_instances_of(id).unwrap_or_default() != before
        };
        if changed {
            self.job_lifecycles_published(id).await;
        }
    }

    /// A Job another Job started: the parent takes it on as an instance of the Job lifecycle, linked
    /// to itself, and it is handed what Fleet's events say of it. **Only a parent that holds
    /// instances does**, and no other Job is looked at.
    async fn job_started_by(&self, parent: &str, child: &SessionRecord) {
        let at = self.now().as_str().to_string();
        let child_id = child.id.as_str();
        let taken = {
            let mut store = self.store().lock().await;
            if !store.is_lifecycle_job(parent).unwrap_or(false) {
                return;
            }
            store.take_on_lifecycle_instance(parent, JOB, child_id, &[(JOB, parent)], &at).unwrap_or(false)
        };
        if taken {
            self.job_lifecycles_published(parent).await;
        }
        self.ticket_handed(parent, child).await;
        let Some(manifest) = self.store().lock().await.session(parent).ok().flatten().and_then(|one| one.manifest_id) else {
            return;
        };
        let step = match child.workflow.as_deref().zip(child.workflow_step).zip(child.manifest_id.as_ref()) {
            Some(((workflow, step), manifest)) => self
                .job_rail_steps(child.id.as_str(), manifest.as_str(), workflow)
                .await
                .and_then(|steps| steps.get(step as usize).map(|one| one.id.clone())),
            None => None,
        }
        .map(|id| StepId::new(&id));
        // A landed pull request is not the end while the Job's plan has a gate still open: its next
        // group is work the parent's `jobs_ended` gate and `all_done` must keep waiting on.
        let plan_open = crate::gate_holding::gate_open(&*self.store().lock().await, child_id);
        let seen = JobSeen {
            step,
            opened_pull_request: opened_pull_request(&child.attachments),
            landed: landed(&child.attachments) && !plan_open,
            ended: child.state == SessionState::Ended,
        };
        let lifecycles = self.lifecycles_of_job(&*self.store().lock().await, parent, &manifest);
        let Some(job) = lifecycles.iter().find(|one| one.id().as_str() == JOB) else { return };
        if let Some(fact) = fleet_fact(job, &seen) {
            self.lifecycle_seen(parent, JOB, child_id, Observed::Fleet(fact)).await;
        }
    }

    /// Hand a thing a Job holds what was seen, and keep the move it makes. **Every reader comes
    /// here**, so the Job's instances are rebuilt, read through `observe` and written in one hold of
    /// the store, and two readers cannot both record the same entering of a state. `None` where the
    /// Job does not hold it or it stood there already.
    pub(crate) async fn lifecycle_seen(
        &self,
        session: &str,
        lifecycle: &str,
        key: &str,
        seen: Observed<'_>,
    ) -> Option<Transition> {
        self.lifecycle_seen_since(session, lifecycle, key, seen, None).await
    }

    /// [`lifecycle_seen`](Self::lifecycle_seen), with the Job's instances rebuilt against `before`, the
    /// lifecycles it read until one was just changed. **Rebuilt against the new ones, a word already
    /// seen stands where they put it**, so reading it again would move nothing and record nothing.
    pub(crate) async fn lifecycle_seen_since(
        &self,
        session: &str,
        lifecycle: &str,
        key: &str,
        seen: Observed<'_>,
        before: Option<&[Lifecycle]>,
    ) -> Option<Transition> {
        let at = self.now().as_str().to_string();
        let mut store = self.store().lock().await;
        let manifest = store.session(session).ok().flatten()?.manifest_id?;
        let lifecycles = self.lifecycles_of_job(&store, session, &manifest);
        let kept = store.lifecycle_instances_of(session).ok()?;
        // Ending the Job ended it: what its source says of it now moves nothing.
        if kept.iter().any(|one| one.lifecycle == lifecycle && one.key == key && !one.ended_at.is_empty()) {
            return None;
        }
        let mut held = rebuilt(before.unwrap_or(&lifecycles), &kept);
        let subject = subject_of(&held, lifecycle, key)?;
        let transition = read_instance(&mut held, &lifecycles, &subject, &seen, &at)?;
        let (from, to) = (transition.moved.from.as_wire(), transition.moved.to.as_wire());
        let kept = store
            .keep_lifecycle_read(&KeptRead {
                session_id: session,
                lifecycle,
                key,
                seen_source: transition.source.as_wire(),
                seen: &transition.seen,
                moved: Some((&from, &to)),
                at: &at,
            })
            .ok()?;
        drop(store);
        // The Job's rules hear the move once it is kept, outside the hold that kept it.
        if let Some(move_id) = kept {
            self.rules_heard_move(session, &transition, move_id).await;
        }
        self.job_lifecycles_published(session).await;
        self.lifecycle_wakes(session).await;
        Some(transition)
    }
}
