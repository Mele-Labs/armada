//! Standing rules: a live Job is told each active rule once, a new Job is handed the whole active
//! list as it starts and told none of it again, and a retired rule is told to no one.

use std::sync::Arc;

use api::{HostedSessions, StandingRulesKept};
use ipc::{AddStandingRule, RetireStandingRule, SessionId, SessionRow};

use fleet_support::session_host::{rig, Rig};

/// The Job has had its process, as a Job told before has.
async fn running(rig: &Rig, job: &SessionId) {
    let mut store = rig.fleet.store().lock().await;
    let mut hosting = store.hosting(job.as_str()).expect("read").expect("hosted");
    hosting.ran = true;
    store.keep_hosting(&hosting).expect("kept");
}

async fn rule(rig: &Rig, text: &str) -> String {
    rig.fleet.add_standing_rule(AddStandingRule { text: text.to_string(), added_by: None }).await.expect("kept").id
}

/// What Fleet told the Job as a standing rule, oldest first.
async fn told(rig: &Rig, job: &SessionId) -> Vec<String> {
    let rows = Arc::clone(&rig.fleet).get_session(job.clone()).await.expect("read").rows;
    rows.into_iter()
        .filter_map(|row| match row {
            SessionRow::Message { text, notice: Some(notice), .. } if notice == "standing_rule" => Some(text),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_live_job_is_told_each_rule_once() {
    let rig = rig();
    let job = rig.start().await;
    running(&rig, &job).await;
    rule(&rig, "Say what you decided.").await;
    rig.fleet.standing_rules_told().await;
    rig.fleet.standing_rules_told().await;
    let said = told(&rig, &job).await;
    assert_eq!(said.len(), 1, "told once across two passes: {said:?}");
    assert!(said[0].contains("Say what you decided."));
    rule(&rig, "Commit often.").await;
    rig.fleet.standing_rules_told().await;
    let said = told(&rig, &job).await;
    assert_eq!(said.len(), 2, "a later rule is news");
    assert!(said[1].contains("Commit often.") && !said[1].contains("Say what you decided."), "only the new rule: {}", said[1]);
}

#[tokio::test]
async fn a_new_job_gets_the_whole_active_list_at_start_and_is_not_told_it_again() {
    let rig = rig();
    rule(&rig, "One.").await;
    let gone = rule(&rig, "Two, retired.").await;
    rule(&rig, "Three.").await;
    rig.fleet.retire_standing_rule(RetireStandingRule { id: gone }).await.expect("retired");
    let job = rig.start().await;
    let note = rig.fleet.standing_rules_note(job.as_str()).await.expect("a note");
    assert!(note.contains("One.") && note.contains("Three."), "{note}");
    assert!(!note.contains("Two, retired."), "{note}");
    running(&rig, &job).await;
    rig.fleet.standing_rules_told().await;
    assert!(told(&rig, &job).await.is_empty(), "the start note was the telling");
}

#[tokio::test]
async fn a_retired_rule_is_told_to_no_one() {
    let rig = rig();
    let job = rig.start().await;
    running(&rig, &job).await;
    let id = rule(&rig, "Soon gone.").await;
    let retired = rig.fleet.retire_standing_rule(RetireStandingRule { id: id.clone() }).await.expect("retired");
    assert!(retired.retired_at.is_some());
    assert!(rig.fleet.retire_standing_rule(RetireStandingRule { id }).await.is_err(), "retired once");
    rig.fleet.standing_rules_told().await;
    assert!(told(&rig, &job).await.is_empty());
    assert!(rig.fleet.standing_rules_note(job.as_str()).await.is_none());
}
