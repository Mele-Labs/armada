//! When a rule's review tools run beside the pull request opening: a push that touches a tool's scope, and the
//! Job saying its pull request is ready. **No model is called and no forge is reached**, as in `check_sets`.
//! `docs/concepts/pull-review.md`, *Agent runs*.

use adapter_traits::{ComparedPatches, PatchedFile, PullRequestPageFacts};
use api::{PullRequestPanel, Sessions};
use ipc::{ReadyForChecks, ReviewRunState, SessionId};
use testkit::FakeJudge;

use crate::check_sets::{ended, rig_reading, through_a_rule, told_of, until_told, NONE};
use crate::pull_request_panel::a_page;
use crate::review_runs::HEAD;
use fleet_support::session_host::Rig;

pub(super) const PUSHED: &str = "9a8b7c6d9a8b7c6d9a8b7c6d9a8b7c6d9a8b7c6d";

/// A rule whose `alpha` runs on a push under `src/`, `beta` on a push under `docs/`, and `gamma` when the Job is ready.
const ON_PUSH: &str = "version: 1\nrule_id: checks\nname: Run the review tools\nwhen: { job: pull_request_opened }\ndo:\n  - run_review_tools:\n      tools:\n        - { id: alpha, on: [push], only: { files: ['src/**'] } }\n        - { id: beta, on: [push], only: { files: ['docs/**'] } }\n        - { id: gamma, on: [ready] }\n";

/// The forge now says pull request 12 is at `head`, and that the push from `before` changed `paths`.
pub(super) fn pushed(rig: &Rig, before: &str, head: &str, paths: &[&str]) {
    let vcs = rig.fleet.fake_vcs();
    vcs.now_pull_request_page(Some(PullRequestPageFacts { head: Some(head.to_string()), ..a_page() }));
    vcs.reading_pull_requests_at(head);
    let files = paths.iter().map(|path| PatchedFile { path: path.to_string(), patch: None, blob: None }).collect();
    vcs.now_pull_request_compare(before, head, ComparedPatches::Patches(files));
}

async fn runs_named(rig: &Rig) -> Vec<(String, String)> {
    let mut runs: Vec<(String, String)> = rig.fleet.get_review_runs(rig.manifest.clone(), 12).await.expect("read").runs.into_iter().map(|run| (run.name, run.head)).collect();
    runs.sort();
    runs
}

async fn job_on_push(rig: &Rig) -> SessionId {
    through_a_rule(rig, ON_PUSH).await
}

#[tokio::test]
async fn a_push_runs_only_the_tools_set_on_push_whose_scope_it_touched_and_tells_the_job() {
    let rig = rig_reading(FakeJudge::saying(NONE), &["src/a.rs"], &["alpha", "beta", "gamma"]);
    let job = job_on_push(&rig).await;
    // The pull request opening runs none of them: none is set on `opened`.
    assert!(runs_named(&rig).await.is_empty());
    // The first head read is only kept.
    rig.fleet.check_head_seen(rig.manifest.as_str(), 12, HEAD).await;
    assert!(runs_named(&rig).await.is_empty());

    pushed(&rig, HEAD, PUSHED, &["src/a.rs"]);
    rig.fleet.check_head_seen(rig.manifest.as_str(), 12, PUSHED).await;
    ended(&rig).await;
    // A second reading of the same head is the same push.
    rig.fleet.check_head_seen(rig.manifest.as_str(), 12, PUSHED).await;

    assert_eq!(runs_named(&rig).await, [("alpha".to_string(), PUSHED.to_string())], "beta's scope and gamma's moment were not touched");
    let told = until_told(&rig, &job).await;
    assert_eq!(told.len(), 1);
    assert!(told[0].starts_with("The review tools finished on #12 at 9a8b7c6d."), "{}", told[0]);
}

/// The set at `head` once its round has ended: told with nothing to mark, it ends at once.
async fn round_ended_at(rig: &Rig, job: &SessionId, head: &str) -> i64 {
    for _ in 0..500 {
        let sets = rig.fleet.store().lock().await.check_sets_of(job.as_str()).expect("reads");
        if let Some(set) = sets.into_iter().find(|set| set.head == head && set.round_ended_at.is_some()) {
            return set.id;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("the round did not end within five seconds");
}

#[tokio::test]
async fn a_push_while_a_round_with_nothing_to_mark_is_ending_still_runs_the_tools_set_on_push() {
    const THIRD: &str = "5e4d3c2b5e4d3c2b5e4d3c2b5e4d3c2b5e4d3c2b";
    let rig = rig_reading(FakeJudge::saying(NONE), &["src/a.rs"], &["alpha", "beta", "gamma"]);
    let job = job_on_push(&rig).await;
    rig.fleet.check_head_seen(rig.manifest.as_str(), 12, HEAD).await;
    pushed(&rig, HEAD, PUSHED, &["src/a.rs"]);
    rig.fleet.check_head_seen(rig.manifest.as_str(), 12, PUSHED).await;
    ended(&rig).await;
    // The moment between the Job being told a set with nothing to mark and its round ending, held still.
    let set = round_ended_at(&rig, &job, PUSHED).await;
    rig.fleet.store().lock().await.reopen_check_round(set).expect("reopened");

    pushed(&rig, PUSHED, THIRD, &["src/a.rs"]);
    rig.fleet.check_head_seen(rig.manifest.as_str(), 12, THIRD).await;
    ended(&rig).await;

    let alpha = |head: &str| ("alpha".to_string(), head.to_string());
    assert_eq!(runs_named(&rig).await, [alpha(THIRD), alpha(PUSHED)], "a round with nothing to mark takes no push in");
}

#[tokio::test]
async fn a_push_that_touches_no_tools_scope_runs_nothing() {
    let rig = rig_reading(FakeJudge::saying(NONE), &["src/a.rs"], &["alpha", "beta", "gamma"]);
    let job = job_on_push(&rig).await;
    rig.fleet.check_head_seen(rig.manifest.as_str(), 12, HEAD).await;

    pushed(&rig, HEAD, PUSHED, &["README.md"]);
    rig.fleet.check_head_seen(rig.manifest.as_str(), 12, PUSHED).await;
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;

    assert!(runs_named(&rig).await.is_empty());
    assert!(told_of(&rig, &job).await.is_empty());
    assert!(rig.fleet.store().lock().await.check_sets_of(job.as_str()).expect("reads").is_empty());
}

#[tokio::test]
async fn the_opened_act_runs_only_the_tools_set_on_opened() {
    let rig = rig_reading(FakeJudge::saying(NONE), &["src/a.rs"], &["alpha", "beta", "gamma"]);
    let rule = "version: 1\nrule_id: checks\nname: Run the review tools\nwhen: { job: pull_request_opened }\ndo:\n  - run_review_tools:\n      tools:\n        - alpha\n        - { id: beta, on: [push] }\n        - { id: gamma, on: [opened, ready] }\n";

    through_a_rule(&rig, rule).await;
    let runs = ended(&rig).await;

    let mut names: Vec<&str> = runs.iter().filter(|run| run.state == ReviewRunState::Done).map(|run| run.name.as_str()).collect();
    names.sort();
    assert_eq!(names, ["alpha", "gamma"], "beta runs on a push alone");
}

/// A rule whose `beta` is switched off but set up to run on opened and on a push under `src/`.
const BETA_OFF: &str = "version: 1\nrule_id: checks\nname: Run the review tools\nwhen: { job: pull_request_opened }\ndo:\n  - run_review_tools:\n      tools:\n        - { id: alpha, on: [opened, push] }\n        - { id: beta, on: [opened, push], off: true, only: { files: ['src/**'] } }\n";

#[tokio::test]
async fn a_tool_switched_off_starts_no_run_on_opened() {
    let rig = rig_reading(FakeJudge::saying(NONE), &["src/a.rs"], &["alpha", "beta"]);
    through_a_rule(&rig, BETA_OFF).await;
    let runs = ended(&rig).await;

    let names: Vec<&str> = runs.iter().map(|run| run.name.as_str()).collect();
    assert_eq!(names, ["alpha"], "beta is off");
}

#[tokio::test]
async fn a_tool_switched_off_starts_no_run_on_a_push_in_its_scope() {
    let rig = rig_reading(FakeJudge::saying(NONE), &["src/a.rs"], &["alpha", "beta"]);
    through_a_rule(&rig, BETA_OFF).await;
    ended(&rig).await;
    rig.fleet.check_head_seen(rig.manifest.as_str(), 12, HEAD).await;

    pushed(&rig, HEAD, PUSHED, &["src/a.rs"]);
    rig.fleet.check_head_seen(rig.manifest.as_str(), 12, PUSHED).await;
    ended(&rig).await;

    let named = runs_named(&rig).await;
    assert!(named.iter().all(|(name, _)| name == "alpha"), "beta is off: {named:?}");
    assert!(named.contains(&("alpha".to_string(), PUSHED.to_string())), "alpha runs on the push: {named:?}");
}

#[tokio::test]
async fn ready_for_checks_runs_the_tools_set_on_ready_at_the_head_and_tells_the_job() {
    let rig = rig_reading(FakeJudge::saying(NONE), &["src/a.rs"], &["alpha", "beta", "gamma"]);
    let job = job_on_push(&rig).await;

    let started = std::sync::Arc::clone(&rig.fleet).ready_for_checks(None, ReadyForChecks { session_id: Some(job.clone()) }).await.expect("started");
    ended(&rig).await;

    assert_eq!((started.number, started.head.as_deref(), started.tools.as_slice()), (12, Some(HEAD), ["gamma".to_string()].as_slice()));
    assert_eq!(runs_named(&rig).await, [("gamma".to_string(), HEAD.to_string())], "only the tool set on ready");
    let told = until_told(&rig, &job).await;
    assert!(told[0].contains("gamma found nothing."), "{}", told[0]);
}

#[tokio::test]
async fn ready_for_checks_from_a_job_with_no_pull_request_is_refused() {
    let rig = rig_reading(FakeJudge::saying(NONE), &["src/a.rs"], &["gamma"]);
    let job = rig.start().await;

    let refused = std::sync::Arc::clone(&rig.fleet).ready_for_checks(None, ReadyForChecks { session_id: Some(job) }).await.expect_err("refused");

    assert_eq!(refused.error().code.to_string(), "fleet.checks_not_started");
}
