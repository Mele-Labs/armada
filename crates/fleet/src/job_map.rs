//! The map of the Jobs a Job started, worked out from the records of the tree below it. `docs/concepts/session/a-job-that-started-jobs.md`.
//!
//! **[`map_of`] is a function of values**: the records, the step labels each workflow has, and the places. It reads
//! no store, so a test hands it a fixture. The Fleet half reads the tree as `list_started_sessions` walks it and
//! publishes `job_map.changed` for every Job above one whose row moved.

use std::collections::HashMap;
use std::sync::Arc;

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use api::Refusal;
use ipc::{
    AttachmentState, Event, JobMap, JobMapActivity, JobMapAsk, JobMapBand, JobMapChanged, JobMapEdge, JobMapNode, JobMapPull,
    JobMapPullState, JobMapState, JobMapTrack, PlanTaskState, SessionId, SessionPlan, SessionRecord, SessionState, SessionStanding,
    StartCondition, WaitingSource,
};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::daemon::Fleet;
use crate::started_jobs::{STARTED_BY, STARTED_TO};

/// How many Jobs run at once under a parent. A per-parent cap replaces it.
pub const PLACES: u8 = 2;

/// One Job below the map's own, as the builder reads it.
pub struct Below {
    pub record: SessionRecord,
    /// The Job that started it.
    pub started_by: String,
    /// The labels of its workflow's steps. Empty for a Job on none.
    pub steps: Vec<String>,
}

/// The attachment detail that names the plan group a Job was started for.
const GROUP: &str = "group";

/// The map of `root`, with `below` the Jobs under it as the tree walk lists them.
pub fn map_of(root: &SessionRecord, below: &[Below], places: u8) -> JobMap {
    let records: HashMap<&str, &SessionRecord> =
        std::iter::once((root.id.as_str(), root)).chain(below.iter().map(|one| (one.record.id.as_str(), &one.record))).collect();
    let mut nodes: Vec<JobMapNode> = Vec::new();
    let mut edges: Vec<JobMapEdge> = Vec::new();
    let mut queued = 0u32;
    for one in below {
        let record = &one.record;
        let (band, state) = stand_of(record);
        let order = (band == JobMapBand::Next).then(|| {
            queued += 1;
            queued
        });
        let running = band == JobMapBand::Now;
        nodes.push(JobMapNode {
            id: record.id.as_str().to_string(),
            session_id: Some(record.id.clone()),
            group: None,
            parent: SessionId::carried(&one.started_by),
            title: record.title.clone().unwrap_or_else(|| record.id.as_str().to_string()),
            band,
            state,
            order,
            track: (!one.steps.is_empty()).then(|| JobMapTrack { steps: one.steps.clone(), current: record.workflow_step }),
            activity: running.then(|| activity_of(record)).flatten(),
            ask: ask_of(record),
            pull: pull_of(record),
        });
        if let Some(wait) = record.waits.as_ref().filter(|_| record.state == SessionState::Live) {
            if let Some(upstream) = records.get(wait.on.id.as_str()) {
                edges.push(JobMapEdge {
                    from: wait.on.id.clone(),
                    to: record.id.as_str().to_string(),
                    condition: wait.condition.clone(),
                    part: wait.part_title.clone(),
                    met: met(&wait.condition, upstream),
                    held_on_you: ask_of(upstream).is_some() || held_on_card(upstream),
                });
            }
        }
    }
    for starter in std::iter::once(root).chain(below.iter().map(|one| &one.record)) {
        nodes.extend(planned_of(starter));
    }
    JobMap { session_id: root.id.clone(), places, nodes, edges }
}

/// Where a Job stands: its band and its state.
fn stand_of(record: &SessionRecord) -> (JobMapBand, JobMapState) {
    if record.state == SessionState::Ended {
        let merged = record.attachments.iter().any(|one| one.kind == "pr" && crate::after_following::merged(one));
        return (JobMapBand::Done, if merged { JobMapState::Merged } else { JobMapState::Ended });
    }
    // Its work landed and nothing else is open: it is done while it tidies up.
    if pull_of(record).is_some_and(|pull| pull.state == JobMapPullState::Merged) {
        return (JobMapBand::Done, JobMapState::Merged);
    }
    if record.waits.is_some() {
        return (JobMapBand::Next, JobMapState::Queued);
    }
    if held_on_card(record) {
        return (JobMapBand::Next, JobMapState::Held);
    }
    if record.hosted.as_ref().is_some_and(|hosted| hosted.paused.is_some()) {
        return (JobMapBand::Now, JobMapState::Paused);
    }
    if ask_of(record).is_some() {
        return (JobMapBand::Now, JobMapState::Asking);
    }
    if record.standing == Some(SessionStanding::Stuck) {
        return (JobMapBand::Now, JobMapState::Stuck);
    }
    (JobMapBand::Now, JobMapState::Working)
}

/// It waits on its start card for the person to press Start.
fn held_on_card(record: &SessionRecord) -> bool {
    record.hosted.as_ref().is_some_and(|hosted| hosted.start.is_some())
}

/// What the Now panel reads: the account a small model wrote, else the latest tool call.
fn activity_of(record: &SessionRecord) -> Option<JobMapActivity> {
    let activity = record.activity.as_ref()?;
    if let Some(account) = activity.account.as_ref() {
        if let Some(now) = account.now.as_ref().filter(|now| !now.is_empty()) {
            return Some(JobMapActivity { text: now.clone(), since: Some(account.at.clone()) });
        }
    }
    activity.now.as_ref().filter(|now| !now.is_empty()).map(|now| JobMapActivity { text: now.clone(), since: None })
}

/// The first item that asks the person: the start card and a finished Job are states, not asks.
fn ask_of(record: &SessionRecord) -> Option<JobMapAsk> {
    if record.state == SessionState::Ended {
        return None;
    }
    record
        .waiting_for
        .iter()
        .find(|item| !matches!(item.source, WaitingSource::FirstMessage | WaitingSource::Done))
        .map(|item| JobMapAsk { id: item.id.clone(), text: item.text.clone() })
}

/// The Job's open pull request with its checks, else the newest it merged.
fn pull_of(record: &SessionRecord) -> Option<JobMapPull> {
    let pulls = || record.attachments.iter().filter(|one| one.kind == "pr" && one.state != AttachmentState::GivenBack);
    let open = pulls()
        .filter(|one| !crate::after_following::merged(one) && one.detail.get("state").map(String::as_str) != Some("closed"))
        .max_by(|a, b| a.changed_at.as_str().cmp(b.changed_at.as_str()));
    if let Some(one) = open {
        let state = match one.detail.get("checks").map(String::as_str) {
            Some("passed") => JobMapPullState::Passed,
            Some("failed") => JobMapPullState::Failed,
            _ => JobMapPullState::Running,
        };
        return Some(JobMapPull { number: one.target.parse().ok()?, state });
    }
    let merged = pulls().filter(|one| crate::after_following::merged(one)).max_by(|a, b| a.changed_at.as_str().cmp(b.changed_at.as_str()))?;
    Some(JobMapPull { number: merged.target.parse().ok()?, state: JobMapPullState::Merged })
}

/// Whether `condition` holds of the Job waited on, read as Fleet reads it to start the waiting one.
fn met(condition: &StartCondition, upstream: &SessionRecord) -> bool {
    let pulls = || upstream.attachments.iter().filter(|one| one.kind == "pr" && one.state != AttachmentState::GivenBack);
    let plan = upstream.plan.as_ref();
    match condition {
        StartCondition::Ends => upstream.state == SessionState::Ended,
        StartCondition::PrPushed => pulls().next().is_some(),
        StartCondition::PrLands => pulls().any(crate::after_following::merged),
        StartCondition::GroupDone { group } => plan
            .and_then(|plan| plan.groups.iter().find(|one| &one.id == group))
            .is_some_and(|group| !group.tasks.is_empty() && group.tasks.iter().all(|task| task.state == PlanTaskState::Done)),
        StartCondition::TaskDone { task } => plan
            .into_iter()
            .flat_map(|plan| plan.groups.iter())
            .flat_map(|group| group.tasks.iter())
            .any(|one| &one.id == task && one.state == PlanTaskState::Done),
    }
}

/// The groups of `starter`'s approved plan written for a Job of their own that no Job was started for.
fn planned_of(starter: &SessionRecord) -> Vec<JobMapNode> {
    let Some(plan): Option<&SessionPlan> = starter.plan.as_ref().filter(|plan| plan.approved && plan.set_aside_at.is_none()) else {
        return Vec::new();
    };
    if starter.state == SessionState::Ended {
        return Vec::new();
    }
    let handed: Vec<&str> = starter
        .attachments
        .iter()
        .filter(|one| one.kind == STARTED_TO && one.state != AttachmentState::GivenBack)
        .filter_map(|one| one.detail.get(GROUP).map(String::as_str))
        .collect();
    plan.groups
        .iter()
        .filter(|group| group.own_job && !handed.contains(&group.id.as_str()))
        .map(|group| JobMapNode {
            id: format!("plan:{}:{}", starter.id.as_str(), group.id),
            session_id: None,
            group: Some(group.id.clone()),
            parent: starter.id.clone(),
            title: group.title.clone(),
            band: JobMapBand::Later,
            state: JobMapState::Planned,
            order: None,
            track: None,
            activity: None,
            ask: None,
            pull: None,
        })
        .collect()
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
    /// `get_job_map`.
    pub(crate) async fn job_map_read(&self, session: &SessionId) -> Result<JobMap, Refusal> {
        let id = session.as_str();
        let root = {
            let store = self.store().lock().await;
            let kept = store.session(id).map_err(|why| self.ledger_fault(why))?.ok_or_else(|| {
                Refusal::NotFound(ipc::WireError::raised(
                    crate::session_host::serving::NO_SUCH_SESSION,
                    format!("no Job Fleet hosts is named {id}"),
                    self.run_id(),
                ))
            })?;
            self.ledger_row(&store, &kept)?
        };
        let mut below = Vec::new();
        for (child, started_by) in self.started_tree(id).await? {
            let record = {
                let store = self.store().lock().await;
                let Some(kept) = store.session(&child).map_err(|why| self.ledger_fault(why))? else { continue };
                self.ledger_row(&store, &kept)?
            };
            let steps = match (record.manifest_id.as_ref(), record.workflow.as_deref()) {
                (Some(manifest), Some(workflow)) => self
                    .job_rail_steps(&child, manifest.as_str(), workflow)
                    .await
                    .map(|steps| steps.into_iter().map(|step| step.label).collect())
                    .unwrap_or_default(),
                _ => Vec::new(),
            };
            below.push(Below { record, started_by, steps });
        }
        Ok(map_of(&root, &below, PLACES))
    }

    /// The Jobs above `id`, nearest first, from each one's `started_by` row. A Job met twice ends the walk.
    async fn job_map_ancestors(&self, id: &str) -> Vec<String> {
        let mut above: Vec<String> = Vec::new();
        let mut at = id.to_string();
        let store = self.store().lock().await;
        while let Some(parent) = store
            .attachments_of(&store::Holder::session(&at))
            .unwrap_or_default()
            .into_iter()
            .find(|one| one.kind == STARTED_BY && one.state != store::AttachmentState::GivenBack)
            .map(|one| crate::session_host::replacing::handed_to(&store, &one.target).unwrap_or(one.target))
        {
            if parent == id || above.contains(&parent) {
                break;
            }
            above.push(parent.clone());
            at = parent;
        }
        above
    }
}

/// Start telling clients that a map moved: for each Job above one whose row changed, and for a Job that
/// holds children or plans a group for one. Production starts it beside the linked Jobs', a test starts it itself.
pub fn keep_the_job_maps<H, V, W>(fleet: Arc<Fleet<H, V, W>>) -> JoinHandle<()>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    let (tell, mut heard) = mpsc::unbounded_channel::<(String, bool, bool)>();
    fleet.events().tap(move |event| {
        if let Event::SessionChanged(record) = event {
            let below = record.attachments.iter().any(|one| one.kind == STARTED_BY);
            let own = record.attachments.iter().any(|one| one.kind == STARTED_TO)
                || record.plan.as_ref().is_some_and(|plan| plan.groups.iter().any(|group| group.own_job));
            if below || own {
                let _ = tell.send((record.id.as_str().to_string(), below, own));
            }
        }
    });
    tokio::spawn(async move {
        while let Some((id, below, own)) = heard.recv().await {
            let mut moved: Vec<String> = Vec::new();
            if own {
                moved.push(id.clone());
            }
            if below {
                moved.extend(fleet.job_map_ancestors(&id).await);
            }
            for session in moved {
                fleet.publish(Event::JobMapChanged(JobMapChanged { session_id: SessionId::carried(session) }));
            }
        }
    })
}
