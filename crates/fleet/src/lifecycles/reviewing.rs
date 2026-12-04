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

use super::pulling::{number_of, pulls_held};
use crate::daemon::Fleet;

impl Fleet {
    /// Start the runs and keep the set. `Ok` says what was started, `Err` why nothing was.
    pub async fn rule_review_tools_run(self: &Arc<Self>, row: &KeptRuleAct, picks: &[ReviewToolPick]) -> Result<String, String> {
        let job = row.session_id.as_str();
        let (manifest, held) = {
            let store = self.store().lock().await;
            let manifest = store.session(job).map_err(|why| why.to_string())?.and_then(|one| one.manifest_id).ok_or("the Job is in no repository")?;
            let held = pulls_held(&store, job).map_err(|why| why.to_string())?;
            (manifest, held)
        };
        let number = number_of(row, &held).ok_or("the Job has no pull request to run review tools on")?;
        let opened: Vec<&ReviewToolPick> = picks.iter().filter(|pick| !pick.off && pick.on.contains(&ReviewTrigger::Opened)).collect();
        let admitted = self.tools_admitted(job, &manifest, number, &opened).await?;
        if admitted.is_empty() {
            return Ok(format!("No review tool applies to #{number}"));
        }
        let matched = admitted.clone();
        let admitted = self.check_asks_split(job, &manifest, number, admitted).await;
        if admitted.is_empty() {
            return Ok(format!("{} wait for the owner's OK on #{number}", matched.join(", ")));
        }
        let started = self.check_tools_started(job, &manifest, number, &admitted, false).await;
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
