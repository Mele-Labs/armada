//! A rule's `run_review_tools`: one review run for each picked tool whose narrowing admits the Job, kept
//! as a set Fleet then tells the Job the end of. `crate::check_sets`; `docs/concepts/pull-review.md`.
//!
//! **Only on the pull request opening, and only once.** The rule's own moment is `pull_request_opened`, which
//! is heard once for a Job, so a push to the pull request runs nothing. A run kept for the head is reused
//! by the runner, not spent again, so an act tried a second time starts nothing new.

use std::sync::Arc;

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use core_model::rule::ReviewToolPick;
use ipc::{ManifestId, ReviewRunKind, StartReviewRun};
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
    /// Start the runs and keep the set. `Ok` says what was started, `Err` why nothing was.
    pub(crate) async fn rule_review_tools_run(self: &Arc<Self>, row: &KeptRuleAct, picks: &[ReviewToolPick]) -> Result<String, String> {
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
            .forge_asked(&root, move |vcs: &V, root: &str| vcs.pull_request_diff(root, &number.to_string()))
            .await
            .ok_or_else(|| format!("the forge would not give the files of pull request {number}"))?;
        // What a narrowing by feature reads is the library's, and only read where one asks.
        let features = match picks.iter().any(|pick| !pick.only.features.is_empty()) {
            true => self.feature_slugs_of_paths(job, &manifest, &diff.files).await,
            false => Vec::new(),
        };
        let paths: Vec<&str> = diff.files.iter().map(String::as_str).collect();
        let slugs: Vec<&str> = features.iter().map(String::as_str).collect();
        let mut admitted: Vec<&str> = Vec::new();
        for pick in picks {
            if pick.only.admits(workflow.as_deref(), &paths, &slugs) && !admitted.contains(&pick.id.as_str()) {
                admitted.push(pick.id.as_str());
            }
        }
        if admitted.is_empty() {
            return Ok(format!("No review tool applies to #{number}"));
        }
        let mut started = Vec::new();
        let mut refused = Vec::new();
        for tool in &admitted {
            let start = StartReviewRun { number, kind: ReviewRunKind::Tool, name: (*tool).to_string(), again: false, place: None, finding: None, since: None };
            match Arc::clone(self).review_run_started(ManifestId::carried(manifest.clone()), start).await {
                Ok(run) => started.push(run),
                Err(why) => refused.push(format!("{tool}: {}", why.error().message)),
            }
        }
        // Runs read the head the forge says as each starts, so a push between two starts leaves one off the set.
        let Some(head) = started.first().map(|run| run.head.clone()) else {
            return Err(refused.join(". "));
        };
        let tools: Vec<String> = started.iter().filter(|run| run.head == head).map(|run| run.name.clone()).collect();
        let at = self.now().as_str().to_string();
        let set = self.store().lock().await.keep_check_set(job, &manifest, number, &head, &tools, &at).map_err(|why| why.to_string())?;
        // A run kept for this head answers at once and moves nothing, so the set is read now and not only when one moves.
        self.check_set_settled(set.id).await;
        let mut said = format!("Started {} on #{number}", tools.join(", "));
        if !refused.is_empty() {
            said.push_str(&format!(". Not started: {}", refused.join(". ")));
        }
        Ok(said)
    }
}
