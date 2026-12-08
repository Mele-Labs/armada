//! A blocking review tool holds Armada's own landing of a pull request, and the Job's `all_done`, while what it
//! found is open or while it failed to run. **No model is called and no forge is written to**, as in `check_sets`.
//! `docs/concepts/pull-review.md`, *Agent runs*.

use std::sync::Arc;

use adapter_traits::{UnderReview, WhatTheForgeRan};
use api::{PullRequestPanel, PullRequests, Refusal, Sessions};
use ipc::{AllDone, SessionId, WaiveCheckFinding};
use testkit::FakeJudge;

use crate::check_sets::{ended, mark, rig_reading, through_a_rule, until_told, FINDINGS};
use fleet_support::session_host::Rig;

/// `alpha` blocking and `beta` advisory, both run when the pull request opens.
const BLOCKING: &str = "version: 1\nrule_id: checks\nname: Run the review tools\nwhen: { job: pull_request_opened }\ndo:\n  - run_review_tools:\n      tools:\n        - { id: alpha, blocking: true }\n        - { id: beta }\n";

async fn told(judge: FakeJudge) -> (Rig, SessionId) {
    let rig = rig_reading(judge, &["a.rs"], &["alpha", "beta"]);
    rig.fleet.fake_vcs().now_under_review(UnderReview { checks: WhatTheForgeRan::AllPassed { checks: 2 }, ..UnderReview::unreadable() });
    let job = through_a_rule(&rig, BLOCKING).await;
    until_told(&rig, &job).await;
    ended(&rig).await;
    (rig, job)
}

fn code(refusal: &Refusal) -> String {
    refusal.error().code.to_string()
}

async fn merged(rig: &Rig) -> Result<ipc::PullRequestState, Refusal> {
    Arc::clone(&rig.fleet).merge_pull_request_by_number(rig.manifest.clone(), 12).await
}

#[tokio::test]
async fn an_open_blocking_finding_refuses_the_merge_and_all_done_until_the_owner_waives_it() {
    let (rig, job) = told(FakeJudge::answering(&[("alpha problems", FINDINGS), ("beta problems", FINDINGS)])).await;
    Arc::clone(&rig.fleet).mark_check_finding(None, mark(&job, "alpha-1", None, true, Some("A call for the owner."))).await.expect("marked");
    Arc::clone(&rig.fleet).mark_check_finding(None, mark(&job, "beta-1", None, true, Some("A call for the owner."))).await.expect("marked");

    let refused = merged(&rig).await.expect_err("held");
    assert_eq!(code(&refused), "fleet.merge_held_by_checks");
    assert!(refused.error().message.contains("#12 is held by alpha-1 \"Overflow\""), "{}", refused.error().message);
    assert_eq!(rig.fleet.fake_vcs().times_asked_to_merge(), 0);
    let done = rig.fleet.all_done(None, AllDone { session_id: Some(job.clone()), summary: None, sign_off: None }).await.expect_err("held");
    assert_eq!(code(&done), "fleet.done_held_by_checks");
    assert!(done.error().message.contains("#12") && done.error().message.contains("alpha-1"), "{}", done.error().message);

    let card = cards_repository(&rig, &job).await;
    rig.fleet.waive_check_finding(WaiveCheckFinding { repository: card, number: 12, finding: "alpha-1".into(), reason: "Checked upstream.".into() }).await.expect("waived");

    // beta's finding is still open, and holds nothing: beta is advisory.
    merged(&rig).await.expect("merged");
    assert_eq!(rig.fleet.fake_vcs().times_asked_to_merge(), 1);
}

#[tokio::test]
async fn a_blocking_tool_that_failed_to_run_holds_the_merge_and_an_advisory_one_does_not() {
    let (rig, job) = told(FakeJudge::answering(&[("alpha problems", "This is not the shape asked for."), ("beta problems", "Nor this.")])).await;

    let refused = merged(&rig).await.expect_err("held");
    assert_eq!(code(&refused), "fleet.merge_held_by_checks");
    assert!(refused.error().message.contains("alpha, a blocking tool that failed to run"), "{}", refused.error().message);
    assert!(!refused.error().message.contains("beta"), "{}", refused.error().message);

    let card = cards_repository(&rig, &job).await;
    rig.fleet.waive_check_finding(WaiveCheckFinding { repository: card, number: 12, finding: "alpha".into(), reason: "The tool is down today.".into() }).await.expect("waived");
    merged(&rig).await.expect("merged");
}

/// The repository as the Job's card names it, which the owner's acts take back.
async fn cards_repository(rig: &Rig, job: &SessionId) -> String {
    for _ in 0..500 {
        let cards = rig.fleet.store().lock().await.check_cards_of(job.as_str()).expect("reads");
        if let Some(kept) = cards.first() {
            let card: ipc::CheckLeftovers = ipc::decode("a card", kept.card.as_bytes()).expect("a card");
            return card.repository;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("no card was raised within five seconds");
}
