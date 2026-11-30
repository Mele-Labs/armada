//! Stopping one subagent or background command a Job's agent has running, from its row:
//! `stop_running`. **The turn is left running.** A command's process is ended as `stop_process` ends
//! one; a subagent lives in the agent's process, so only the agent can stop it, and it is asked.

use std::sync::Arc;

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use api::Refusal;
use ipc::{ManifestId, RunningKind, RunningStopped, StopRunning};
use store::{AttachmentState, Holder};

use super::processes::{Process, GRACE};
use crate::daemon::Fleet;
use crate::peer::started_within;

const RUNNING_UNKNOWN: &str = "fleet.running_unknown";
const RUNNING_UNHEARD: &str = "fleet.running_unheard";
const RUNNING_READ_FAILED: &str = "fleet.running_read_failed";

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
    /// `stop_running`: the command's process and what it started ended where Fleet finds them, else
    /// the agent asked to stop the task. Refused for an id the record's `running` does not hold.
    pub(crate) async fn running_stopped(self: Arc<Self>, stop: StopRunning) -> Result<RunningStopped, Refusal> {
        let id = stop.session_id.as_str().trim().to_string();
        let (session, hosting) = self.session_and_hosting(&id).await?;
        if session.state == store::SessionState::Ended {
            return Err(self.closed(&id));
        }
        let held = self.store().lock().await.attachments_of(&Holder::session(&id)).unwrap_or_default();
        let Some(work) = self.running_of(&id, &held).into_iter().find(|one| one.id == stop.id) else {
            return Err(self.hosted_refusal(RUNNING_UNKNOWN, &format!("{} is not running in this job, so nothing was stopped", stop.id)));
        };
        if work.kind == RunningKind::BackgroundTask {
            let served = self.served_named(Some(&ManifestId::carried(&hosting.manifest_id)))?;
            let (fleet, session, task) = (Arc::clone(&self), id.clone(), work.id.clone());
            let found = tokio::task::spawn_blocking(move || {
                let directories = fleet.process_directories(&session, &served, &hosting);
                fleet.task_processes(&session, &directories, &task)
            })
            .await
            .map_err(|_| self.hosted_fault(RUNNING_READ_FAILED, "the readings of this job's processes did not finish"))?;
            if let Some(first) = found.first() {
                let (pid, command) = (first.pid, first.command.clone());
                let pids: Vec<u32> = found.iter().map(|one| one.pid).collect();
                tokio::task::spawn_blocking(move || adapters::leasing::end_pids(&pids, GRACE));
                return Ok(RunningStopped::Ended { pid, command });
            }
        }
        let text = adapters::asked_to_stop_task(&work.id, work.kind == RunningKind::Subagent, &work.what);
        if !self.told_to_stop_one(&id, &text).await? {
            return Err(self.hosted_refusal(RUNNING_UNHEARD, &format!("this job's agent cannot be told now, so \"{}\" runs on", work.what)));
        }
        Ok(RunningStopped::Asked {})
    }

    /// The Job's processes that run background task `task`: the one the harness started for it
    /// first, then what it started. **Found by the task's output file**, which the command's shell
    /// writes to; none where no process of the Job does. Blocking: it runs `ps` and `lsof`.
    pub(crate) fn task_processes(&self, id: &str, held: &[String], task: &str) -> Vec<Process> {
        let ours = self.processes_of(id, held);
        let pids: Vec<u32> = ours.iter().map(|one| one.pid).collect();
        let writing = adapters::writing_task_output(&pids, task);
        let peers = self.peers().as_ref();
        let started_by_another = |pid: u32| writing.iter().any(|other| *other != pid && started_within(&[*other], pid, peers));
        let Some(first) = writing.iter().copied().find(|pid| !started_by_another(*pid)) else {
            return Vec::new();
        };
        let mut tree: Vec<Process> = ours.into_iter().filter(|one| started_within(&[first], one.pid, peers)).collect();
        tree.sort_by_key(|one| one.pid != first);
        tree
    }

    /// The process a background task just started runs in, kept on its row as `pid` for the
    /// record's `running`. **Read once, as the task starts**, so a listing never runs `lsof`; the
    /// agent's tree alone is read, as the harness starts the command's shell in it. A task no process
    /// of the Job writes for keeps none, and `stop_running` reads again whatever the row keeps.
    pub(super) async fn task_pid_kept(self: &Arc<Self>, id: &str, task: &str) {
        let (fleet, session, named) = (Arc::clone(self), id.to_string(), task.to_string());
        let found = tokio::task::spawn_blocking(move || fleet.task_processes(&session, &[], &named).first().map(|one| one.pid));
        let Some(pid) = found.await.ok().flatten() else { return };
        let holder = Holder::session(id);
        let now = self.now().as_str().to_string();
        let changed = {
            let mut store = self.store().lock().await;
            let held = store.attachments_of(&holder).unwrap_or_default();
            let row = held.into_iter().find(|one| one.kind == super::backgrounding::KIND && one.target == task && one.state == AttachmentState::Standing);
            let Some(row) = row else { return };
            let mut detail = row.detail.clone();
            detail.insert("pid".into(), pid.to_string());
            matches!(store.follow(&row, AttachmentState::Standing, &detail, &now), Ok(true))
        };
        if changed {
            let _ = self.published_hosted(id).await;
        }
    }
}
