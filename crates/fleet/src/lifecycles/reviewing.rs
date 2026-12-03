//! A rule's `run_review_tools`: one review run for each picked tool whose narrowing admits the Job, kept
//! as a set Fleet then tells the Job the end of. `crate::check_sets`; `docs/concepts/pull-review.md`.
//!
//! **Only the tools whose `on` holds `opened`, and only once.** The rule's own moment is `pull_request_opened`,
//! which is heard once for a Job. A push and the Job's `ready_for_checks` start the tools set `on` them, through
//! `crate::check_triggers`. A run kept for the head is reused, not spent again, so an act tried a second time
//! starts nothing new.

use std::sync::Arc;

use core_model::rule::{ReviewToolPick, ReviewTrigger};
use store::KeptRuleAct;

use super::keeping::PULL_REQUEST;
use crate::daemon::Fleet;

/// The pull request a rule's act is for: the one it is done to, else the one whose entering set it off, else
/// the pull request the Job holds, the latest if it holds several.
fn number_of(row: &KeptRuleAct, held: &[String]) -> Option<u64> {
    let named = row.on.iter().chain(row.entered.iter()).find(|(lifecycle, _)| lifecycle == PULL_REQUEST).map(|(_, key)| key.as_str());
    named
        .and_then(|key| key.trim_start_matches('#').parse::<u64>().ok())
        .or_else(|| held.iter().rev().find_map(|target| target.parse::<u64>().ok()))
}

impl Fleet {
    /// Start the runs and keep the set. `Ok` says what was started, `Err` why nothing was.
    pub async fn rule_review_tools_run(self: &Arc<Self>, row: &KeptRuleAct, picks: &[ReviewToolPick]) -> Result<String, String> {
        let job = row.session_id.as_str();
        let (manifest, workflow, held) = {
            let store = self.store().lock().await;
            let manifest = store.session(job).map_err(|why| why.to_string())?.and_then(|one| one.manifest_id).ok_or("the Job is in no repository")?;
            let workflow = store.hosting(job).map_err(|why| why.to_string())?.and_then(|one| one.workflow);
            let held: Vec<String> = store
                .attachments_of(&store::Holder::session(job))
                .map_err(|why| why.to_string())?
                .into_iter()
                .filter(|one| one.kind == crate::pull_requesting::PR && one.state != store::AttachmentState::GivenBack)
                .map(|one| one.target)
                .collect();
            (manifest, workflow, held)
        };
        let number = number_of(row, &held).ok_or("the Job has no pull request to run review tools on")?;
        let served = self.repositories().serving(&manifest).ok_or("the Job is in no repository this Fleet serves")?;
        let root = served.root().to_string();
        let diff = self
            .forge_asked(&root, move |vcs: &dyn crate::VersionControl, root: &str| vcs.pull_request_diff(root, &number.to_string()))
            .await
            .ok_or_else(|| format!("the forge would not give the files of pull request {number}"))?;
        // What a narrowing by feature reads is the library's, and only read where one asks.
        let features = match picks.iter().any(|pick| !pick.only.features.is_empty()) {
            true => self.feature_library().feature_slugs_of_paths(job, &manifest, &diff.files, &self.projects_held()).await,
            false => Vec::new(),
        };
        let paths: Vec<&str> = diff.files.iter().map(String::as_str).collect();
        let slugs: Vec<&str> = features.iter().map(String::as_str).collect();
        let mut admitted: Vec<&str> = Vec::new();
        for pick in picks.iter().filter(|pick| pick.on.contains(&ReviewTrigger::Opened)) {
            if pick.only.admits(workflow.as_deref(), &paths, &slugs) && !admitted.contains(&pick.id.as_str()) {
                admitted.push(pick.id.as_str());
            }
        }
        if admitted.is_empty() {
            return Ok(format!("No review tool applies to #{number}"));
        }
        let tools: Vec<String> = admitted.iter().map(|tool| tool.to_string()).collect();
        let started = self.check_tools_started(job, &manifest, number, &tools).await;
        if started.set.is_none() {
            return Err(started.refused.join(". "));
        }
        let (tools, refused) = (started.tools, started.refused);
        let mut said = format!("Started {} on #{number}", tools.join(", "));
        if !refused.is_empty() {
            said.push_str(&format!(". Not started: {}", refused.join(". ")));
        }
        Ok(said)
    }
}
