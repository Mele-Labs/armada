//! The agent a review run is asked on: the run's, else its tool's, else `models.reviewHarness`.
//! One Fleet does not know, or one this machine has not installed, is refused before a bay is
//! leased or a model asked. `crate::review_harness`.

use std::sync::Arc;

use adapters::HostedHarness;
use api::PullRequestPanel;
use ipc::{ReviewRunKind, ReviewRunState, StartReviewRun};
use testkit::FakeJudge;

use crate::review_runs::{a_fleet_judged_by, settled};
use fleet::test_support::tmp::TempDir;
use fleet_support::pull_requesting::{code, manifest};

const FINDINGS: &str = r#"{"findings":[]}"#;

fn risks_on(harness: Option<&str>, model: Option<&str>) -> StartReviewRun {
    StartReviewRun {
        number: 12,
        kind: ReviewRunKind::Tool,
        name: "risks".into(),
        again: false,
        place: None,
        finding: None,
        since: None,
        harness: harness.map(str::to_string),
        model: model.map(str::to_string),
    }
}

#[tokio::test]
async fn a_run_on_an_agent_not_installed_or_not_known_is_refused_and_spends_nothing() {
    let home = TempDir::new();
    let judge = Arc::new(FakeJudge::saying(FINDINGS));
    let fleet = a_fleet_judged_by(&home, Arc::clone(&judge));
    let (id, _) = manifest(&fleet);

    let refused = Arc::clone(&fleet)
        .start_review_run(id.clone(), risks_on(Some(HostedHarness::Codex.name()), None))
        .await
        .expect_err("this machine has no Codex");
    assert_eq!(code(&refused), "fleet.review_harness_not_installed");
    assert!(refused.error().message.contains(HostedHarness::Codex.name()), "{}", refused.error().message);

    let refused = Arc::clone(&fleet)
        .start_review_run(id.clone(), risks_on(Some("another"), None))
        .await
        .expect_err("no agent is called that");
    assert_eq!(code(&refused), "fleet.review_harness_unknown");

    assert!(judge.asked().is_empty());
    assert!(fleet.fake_vcs().review_bays_leased().is_empty());
}

#[tokio::test]
async fn a_run_naming_its_agent_and_model_runs_again_on_that_model() {
    let home = TempDir::new();
    let judge = Arc::new(FakeJudge::saying(FINDINGS));
    let fleet = a_fleet_judged_by(&home, Arc::clone(&judge));
    let (id, _) = manifest(&fleet);

    Arc::clone(&fleet).start_review_run(id.clone(), risks_on(None, None)).await.expect("started");
    settled(&fleet, &id).await;
    // Kept, and still asked again: a run that names its agent is a different reading.
    let again = Arc::clone(&fleet)
        .start_review_run(id.clone(), risks_on(Some(HostedHarness::AgentCli.name()), Some("b-model")))
        .await
        .expect("started");
    assert_eq!(again.state, ReviewRunState::Queued);
    settled(&fleet, &id).await;

    assert_eq!(judge.models(), ["a-model", "b-model"], "models.review, then the run's own");
}
