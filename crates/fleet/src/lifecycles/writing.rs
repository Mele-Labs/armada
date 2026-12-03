//! The writes a saved rule makes to a tracker and a forge: whether this Job's repository can make
//! each, and making it.
//!
//! **Fleet's half.** What a write is, and whether a repository carries it, is `fleet_lifecycles`';
//! what is left here reaches the trackers and the forge Fleet holds. **Only a rule or his press
//! reaches `Trackers::writer`**, which `only_a_rule_or_his_press_reaches_the_trackers_writes` holds
//! by name. Doing a rule's act is [`super::acting`]'s; asking is `session_host::rule_asks`'s; the
//! press is `session_host::page_actions`'.

use std::sync::Arc;

use adapter_traits::IssueWrite;
use core_model::rule::{Act, ForgeWrite, TrackerWrite};
use core_model::Lifecycle;
use store::{KeptRuleAct, Store};

use crate::daemon::Fleet;

pub use fleet_lifecycles::writing::{forge_written, tracker_write, tracker_written, IssuesClosed, Resolved, Writes};
use fleet_lifecycles::writing::closed_word;

impl Fleet {
    /// What a Job can write, where it is in `project`: **the project's tracker's** where it names one.
    pub fn writes_in(&self, manifest: Option<&str>, project: Option<&str>) -> Writes {
        let Some(served) = manifest.and_then(|id| self.repositories().serving(id)) else {
            return Writes::nowhere("the Job is in no repository this Fleet serves");
        };
        Writes::new(self.trackers().writer(&self.choice_in(&served, project)), self.vcs().can_request_reviewers())
    }

    /// What the Job `session` can write, as its repository and its project say.
    pub fn writes_for_job(&self, store: &Store, session: &str) -> Writes {
        let manifest = store.session(session).ok().flatten().and_then(|one| one.manifest_id);
        self.writes_in(manifest.as_deref(), crate::job_tracking::job_project(store, session).as_deref())
    }

    /// Whether the tracker of a Job in the repository `manifest` and `project` closes an issue, and why not.
    /// Runs nothing, so a page's close button is named as one that will not run when the page is kept.
    pub fn closes_in(&self, manifest: &str, project: Option<&str>) -> Result<(), String> {
        let served = self.repositories().serving(manifest).ok_or_else(|| String::from("it names no repository this Fleet serves"))?;
        let status = closed_word(&self.lifecycles_that_apply(manifest));
        self.trackers().writer(&self.choice_in(&served, project)).can(&IssueWrite::Close { status: status.as_deref() })
    }

    /// Close each of `issues` in the tracker of the repository `manifest` and `project`, **only on his press** of a
    /// page's `close` button, with the word for closed a saved rule's close writes. `Err` where it closes none.
    pub async fn issues_closed_on_his_press(&self, manifest: &str, project: Option<&str>, issues: &[String]) -> Result<IssuesClosed, String> {
        let served = self.repositories().serving(manifest).ok_or_else(|| String::from("it names no repository this Fleet serves"))?;
        let status = closed_word(&self.lifecycles_that_apply(manifest));
        let (root, tracker) = (served.root().to_string(), self.trackers().writer(&self.choice_in(&served, project)));
        tracker.can(&IssueWrite::Close { status: status.as_deref() })?;
        let issues = issues.to_vec();
        tokio::task::spawn_blocking(move || {
            let close = IssueWrite::Close { status: status.as_deref() };
            let mut done = IssuesClosed::default();
            for reference in issues {
                match tracker.write(&root, &reference, &close) {
                    Ok(()) => done.closed.push(reference),
                    Err(not) => done.failed.push((reference, not.said)),
                }
            }
            done
        })
        .await
        .map_err(|why| why.to_string())
    }

    /// Whether the repository the Job of `row` is in still carries `act`, and why not. Asked before
    /// each try, so an act is not tried against a tracker that can no longer make it.
    pub(super) fn rule_act_carried(&self, store: &Store, row: &KeptRuleAct, act: &Act, lifecycles: &[Lifecycle]) -> Result<(), String> {
        let on = row.on.as_ref().map(|(lifecycle, key)| (lifecycle.as_str(), key.as_str()));
        self.writes_for_job(store, &row.session_id).carries(act, on, lifecycles)
    }

    /// The repository the Job `row` belongs to.
    async fn rule_repository(&self, row: &KeptRuleAct) -> Result<(crate::repositories::Served, Option<String>), String> {
        let (manifest, project) = {
            let store = self.store().lock().await;
            let manifest = store.session(&row.session_id).map_err(|why| why.to_string())?.and_then(|one| one.manifest_id);
            (manifest, crate::job_tracking::job_project(&store, &row.session_id))
        };
        let served = manifest
            .as_deref()
            .and_then(|id| self.repositories().serving(id))
            .ok_or_else(|| String::from("the Job is in no repository this Fleet serves"))?;
        Ok((served, project))
    }

    /// Make the write to the ticket the act is done to, in the Job's repository's tracker.
    pub(super) async fn rule_tracker_written(
        self: &Arc<Self>,
        row: &KeptRuleAct,
        write: &TrackerWrite,
        lifecycles: &[Lifecycle],
    ) -> Result<String, String> {
        let (served, project) = self.rule_repository(row).await?;
        let (root, tracker) = (served.root().to_string(), self.trackers().writer(&self.choice_in(&served, project.as_deref())));
        let (write, lifecycles, on) = (write.clone(), lifecycles.to_vec(), row.on.clone());
        tokio::task::spawn_blocking(move || {
            let on = on.as_ref().map(|(lifecycle, key)| (lifecycle.as_str(), key.as_str()));
            tracker_written(&*tracker, &root, &write, on, &lifecycles)
        })
        .await
        .map_err(|why| why.to_string())?
    }

    /// Make the write to the pull request the act is done to, through the forge Fleet holds.
    pub(super) async fn rule_forge_written(self: &Arc<Self>, row: &KeptRuleAct, write: &ForgeWrite) -> Result<String, String> {
        let served = self.rule_repository(row).await?.0;
        // Landing waits on the review tools that hold it, as the merge acts do.
        if matches!(write, ForgeWrite::Merge | ForgeWrite::AutoMerge) {
            let number = row.on.as_ref().and_then(|(_, key)| key.trim_start_matches('#').parse::<u64>().ok());
            if let Some(held) = match number {
                Some(number) => self.checks_holding(served.manifest().id().as_str(), number).await,
                None => None,
            } {
                return Err(format!("{held}, so Armada does not land it"));
            }
        }
        let root = served.root().to_string();
        let (write, on) = (write.clone(), row.on.clone());
        self.forge_asked(&root, move |vcs: &dyn crate::VersionControl, root: &str| {
            let on = on.as_ref().map(|(lifecycle, key)| (lifecycle.as_str(), key.as_str()));
            forge_written(vcs, root, &write, on)
        })
        .await
    }
}
