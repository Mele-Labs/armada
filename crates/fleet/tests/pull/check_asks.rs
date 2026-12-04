//! Review checks set to Ask me: a moment that matches raises one ask a pull request and runs nothing of it, another
//! adds to the same ask, the owner's run and skip answer it, and a blocking check waiting holds the merge. **No model is
//! called and no forge is written to**, as in `check_sets`. `docs/concepts/pull-review.md`, *Ask me*.

use std::sync::Arc;

use adapter_traits::{UnderReview, WhatTheForgeRan};
use api::{HostedSessions, PullRequestPanel, PullRequests, Refusal, Sessions};
use ipc::{AllDone, CheckAsk, RunAskedChecks, SessionId, SkipAskedChecks, WaitingSource};
use testkit::FakeJudge;

use crate::check_sets::{ended, rig_reading, through_a_rule, until_told, NONE};
use crate::check_triggers::{pushed, PUSHED};
use crate::review_runs::HEAD;
use fleet_support::session_host::Rig;

/// `alpha` blocking and Ask me at the opening and on a push, `beta` on its own at the opening, `gamma` Ask me on a push.
const ASKING: &str = "version: 1\nrule_id: checks\nname: Run the review tools\nwhen: { job: pull_request_opened }\ndo:\n  - run_review_tools:\n      tools:\n        - { id: alpha, on: [opened, push], blocking: true, ask: true }\n        - { id: beta }\n        - { id: gamma, on: [push], ask: true }\n";

async fn opened() -> (Rig, SessionId) {
    let rig = rig_reading(FakeJudge::saying(NONE), &["a.rs"], &["alpha", "beta", "gamma"]);
    rig.fleet.fake_vcs().now_under_review(UnderReview { checks: WhatTheForgeRan::AllPassed { checks: 1 }, ..UnderReview::unreadable() });
    let job = through_a_rule(&rig, ASKING).await;
    until_told(&rig, &job).await;
    ended(&rig).await;
    (rig, job)
}

async fn asks_of(rig: &Rig, job: &SessionId) -> Vec<(String, CheckAsk)> {
    let record = Arc::clone(&rig.fleet).get_session(job.clone()).await.expect("a session").session;
    record.waiting_for.into_iter().filter(|one| one.source == WaitingSource::CheckAsk).filter_map(|one| Some((one.text, one.check_ask?))).collect()
}

fn ids(ask: &CheckAsk) -> Vec<&str> {
    ask.checks.iter().map(|one| one.id.as_str()).collect()
}

async fn names_run(rig: &Rig) -> Vec<(String, String)> {
    let mut runs: Vec<(String, String)> = ended(rig).await.into_iter().map(|run| (run.name, run.head)).collect();
    runs.sort();
    runs
}

fn run(tool: &str, head: &str) -> (String, String) {
    (tool.to_string(), head.to_string())
}

fn code(refusal: &Refusal) -> String {
    refusal.error().code.to_string()
}

#[tokio::test]
async fn an_ask_me_check_that_matched_raises_one_ask_and_does_not_run() {
    let (rig, job) = opened().await;

    assert_eq!(names_run(&rig).await, [run("beta", HEAD)], "alpha waits for the owner");
    let asks = asks_of(&rig, &job).await;
    assert_eq!(asks.len(), 1, "{asks:?}");
    let (text, ask) = &asks[0];
    assert_eq!((ask.number, ids(ask)), (12, vec!["alpha"]));
    assert!(ask.checks[0].blocking && ask.merge_held, "{ask:?}");
    assert_eq!(ask.checks[0].name, "alpha");
    assert!(!ask.checks[0].model.is_empty());
    assert!(text.starts_with("Run alpha on #12") && text.ends_with('?'), "{text}");
}

#[tokio::test]
async fn a_second_matching_trigger_adds_to_the_same_ask_once() {
    let (rig, job) = opened().await;

    pushed(&rig, HEAD, PUSHED, &["a.rs"]);
    rig.fleet.check_head_seen(rig.manifest.as_str(), 12, PUSHED).await;

    assert_eq!(names_run(&rig).await, [run("beta", HEAD)], "nothing set to Ask me ran on the push");
    let asks = asks_of(&rig, &job).await;
    assert_eq!(asks.len(), 1, "one ask a pull request: {asks:?}");
    assert_eq!(ids(&asks[0].1), ["alpha", "gamma"], "alpha matched the push too, and is asked once");
}

#[tokio::test]
async fn run_asked_with_a_subset_runs_those_and_skips_the_rest() {
    let (rig, job) = opened().await;
    pushed(&rig, HEAD, PUSHED, &["a.rs"]);
    rig.fleet.check_head_seen(rig.manifest.as_str(), 12, PUSHED).await;
    let repository = asks_of(&rig, &job).await[0].1.repository.clone();

    let answered = Arc::clone(&rig.fleet).run_asked_checks(RunAskedChecks { repository, number: 12, tools: vec!["gamma".into()] }).await.expect("run");

    assert_eq!((answered.started.as_slice(), answered.skipped.as_slice()), (["gamma".to_string()].as_slice(), ["alpha".to_string()].as_slice()));
    assert_eq!(answered.head.as_deref(), Some(PUSHED));
    assert_eq!(names_run(&rig).await, [run("beta", HEAD), run("gamma", PUSHED)]);
    assert!(asks_of(&rig, &job).await.is_empty(), "the ask is answered whole");
}

#[tokio::test]
async fn a_blocking_asked_check_holds_the_merge_and_all_done_until_it_is_answered() {
    let (rig, job) = opened().await;

    let refused = Arc::clone(&rig.fleet).merge_pull_request_by_number(rig.manifest.clone(), 12).await.expect_err("held");
    assert_eq!(code(&refused), "fleet.merge_held_by_checks");
    assert!(refused.error().message.contains("#12 is held: alpha waits for your OK"), "{}", refused.error().message);
    let done = rig.fleet.all_done(None, AllDone { session_id: Some(job.clone()), summary: None, sign_off: None }).await.expect_err("held");
    assert_eq!(code(&done), "fleet.done_held_by_checks");
    assert!(done.error().message.contains("alpha waits for your OK"), "{}", done.error().message);
    assert_eq!(rig.fleet.fake_vcs().times_asked_to_merge(), 0);

    let repository = asks_of(&rig, &job).await[0].1.repository.clone();
    let answered = Arc::clone(&rig.fleet).skip_asked_checks(SkipAskedChecks { repository, number: 12, tools: None }).await.expect("skipped");
    assert_eq!(answered.skipped, ["alpha"]);
    assert!(asks_of(&rig, &job).await.is_empty());

    Arc::clone(&rig.fleet).merge_pull_request_by_number(rig.manifest.clone(), 12).await.expect("merged");
    assert_eq!(rig.fleet.fake_vcs().times_asked_to_merge(), 1);
}
