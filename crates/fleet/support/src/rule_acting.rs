//! What a rule planned is done through the doors Fleet has, tried again up to the rule's cap, and
//! the owner or the agent is told where it still fails. **A watch a rule starts for a deploy is the
//! deploy's**: its readings move the instance the Job took on with it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use api::HostedSessions;
use core_model::{ForgeFact, Observed};
use ipc::{SessionId, SessionRow};
use store::rule_act_standing as standing;

use crate::repositories::Planted;
use crate::session_host::{rig_fitted, Rig};

pub const DEPLOYS_ON_APPROVAL: &str = "version: 1
rule_id: deploy_on_approval
name: Follow the web deploy
when: { enters: { lifecycle: pr, state: approved } }
do:
  - start_watch: { recipe: qa-deploy, values: { sha: abc }, deploy: web }
  - tell_agent: { message: \"Deploying.\" }
";

pub fn qa_deploy() -> config::WatchRecipeWritten {
    config::WatchRecipeWritten::in_repository(
        PathBuf::from(".armada/watches/qa.yml"),
        "name: qa-deploy\ncommand: [/bin/cat, \"{sha}\"]\nevery: 2m\n".to_string(),
    )
}

pub fn a_rig() -> Rig {
    let planted = Arc::new(Planted::nothing());
    planted.will_offer_recipes(vec![qa_deploy()]);
    rig_fitted(move |fittings| fittings.locating = planted)
}

pub fn save(rig: &Rig, name: &str, text: &str) {
    let folder = Path::new(&rig.fleet.host().kit_home).join("rules");
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(folder.join(name), text).expect("a rule file");
}

pub async fn approved(rig: &Rig, job: &SessionId) {
    let at = rig.fleet.now().as_str().to_string();
    rig.fleet.store().lock().await.take_on_lifecycle_instance(job.as_str(), "pr", "812", &[], &at).expect("taken on");
    assert!(rig.fleet.lifecycle_seen(job.as_str(), "pr", "812", Observed::Forge(ForgeFact::Approved)).await.is_some());
}

pub async fn acts(rig: &Rig, job: &SessionId) -> Vec<(String, String, u32)> {
    let kept = rig.fleet.store().lock().await.rule_acts_of(job.as_str()).expect("reads");
    kept.into_iter().map(|one| (one.text, one.state, one.attempts)).collect()
}

pub async fn notices_in(rig: &Rig, job: &SessionId) -> Vec<(Option<String>, String)> {
    let rows = Arc::clone(&rig.fleet).get_session(job.clone()).await.expect("a session").rows;
    rows.into_iter()
        .filter_map(|row| match row {
            SessionRow::Message { notice, text, .. } => Some((notice, text)),
            _ => None,
        })
        .collect()
}

pub fn failing(then: &str, retries: u32) -> String {
    format!(
        "version: 1\nrule_id: watch_nothing\nname: Watch a recipe nobody wrote\nwhen: {{ enters: {{ lifecycle: pr, state: approved }} }}\ndo:\n  - start_watch: {{ recipe: nope, values: {{}} }}\non_failure: {{ retries: {retries}, then: {then} }}\n"
    )
}

/// A rig whose repository holds the `bug` and `feature` workflows.
pub fn a_rig_with_workflows() -> Rig {
    rig_fitted(|fittings| {
        fittings.locating = Arc::new(Planted::nothing());
        fittings.starting().workflows =
            ["bug", "feature"].into_iter().map(crate::daemon::workflow_named).map(|one| (one.id().clone(), one)).collect();
    })
}

pub fn starts_on(workflow: &str) -> String {
    format!("version: 1\nrule_id: hand_off\nname: Hand off\nwhen: {{ enters: {{ lifecycle: pr, state: approved }} }}\nautonomy: acts\ndo:\n  - start_job: {{ workflow: {workflow}, prompt: Look at the deploy }}\n")
}

pub async fn started_from(rig: &Rig, job: &SessionId) -> Vec<SessionId> {
    let rows = Arc::clone(&rig.fleet).get_session(job.clone()).await.expect("a session").rows;
    rows.into_iter().filter_map(|row| match row {
        SessionRow::Started { session, .. } => Some(session.id),
        _ => None,
    }).collect()
}
