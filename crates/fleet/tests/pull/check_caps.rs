//! What a review tool's run costs and on which model: the tool's own model where its file names one, and the
//! rule's spend cap on one pull request, which holds the runs past it until the owner lets them go on until the
//! next push. **No model is called and no forge is reached**, as in `check_sets`. `docs/concepts/pull-review.md`.

use std::sync::Arc;
use std::time::Duration;

use adapter_traits::Effort;
use api::{HostedSessions, PullRequestPanel};
use ipc::{CheckLeftovers, PrChecksState, ReleaseCheckCap, ReviewRunKind, SessionId, SessionRow, StartReviewRun, WaitingSource};
use testkit::FakeJudge;

use crate::check_sets::{ended, rig_reading, through_a_rule, until_told, NONE};
use crate::check_triggers::{pushed, PUSHED};
use crate::review_runs::{a_fleet_judged_by, settled, HEAD};
use fleet::test_support::tmp::TempDir;
use fleet_support::pull_requesting::manifest;
use fleet_support::session_host::Rig;

const THIRD: &str = "5e4d3c2b5e4d3c2b5e4d3c2b5e4d3c2b5e4d3c2b";

/// `alpha` when the pull request opens and `beta` on a push, at most 50 cents a pull request.
const CAPPED: &str = "version: 1\nrule_id: checks\nname: Run the review tools\nwhen: { job: pull_request_opened }\ndo:\n  - run_review_tools:\n      cap_cents: 50\n      tools:\n        - alpha\n        - { id: beta, on: [push] }\n";

/// [`CAPPED`] with no cap.
const UNCAPPED: &str = "version: 1\nrule_id: checks\nname: Run the review tools\nwhen: { job: pull_request_opened }\ndo:\n  - run_review_tools:\n      tools:\n        - alpha\n        - { id: beta, on: [push] }\n";

fn a_run_of(name: &str) -> StartReviewRun {
    StartReviewRun { number: 12, kind: ReviewRunKind::Tool, name: name.into(), again: false, place: None, finding: None, since: None, harness: None, model: None }
}

#[tokio::test]
async fn a_tool_runs_on_the_model_its_file_names_and_one_naming_none_on_the_review_model() {
    let home = TempDir::new();
    let judge = Arc::new(FakeJudge::saying(NONE));
    let fleet = a_fleet_judged_by(&home, Arc::clone(&judge));
    let (id, root) = manifest(&fleet);
    let folder = std::path::Path::new(&root).join(".armada/review-tools");
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(folder.join("picky.md"), "---\nkind: tool\nname: Picky\nmodel: a-better-model\n---\nRead it for picky problems.\n").expect("a tool");

    Arc::clone(&fleet).start_review_run(id.clone(), a_run_of("picky")).await.expect("started");
    settled(&fleet, &id).await;
    Arc::clone(&fleet).start_review_run(id.clone(), a_run_of("risks")).await.expect("started");
    settled(&fleet, &id).await;

    assert_eq!(judge.models(), ["a-better-model", "a-model"], "the tool's own model, then models.review");
}

#[tokio::test]
async fn a_tool_runs_at_the_effort_its_file_names_and_one_naming_a_harness_fleet_does_not_run_is_refused() {
    let home = TempDir::new();
    let judge = Arc::new(FakeJudge::saying(NONE));
    let fleet = a_fleet_judged_by(&home, Arc::clone(&judge));
    let (id, root) = manifest(&fleet);
    let folder = std::path::Path::new(&root).join(".armada/review-tools");
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(folder.join("deep.md"), "---\nkind: tool\nname: Deep\neffort: high\nharness: a-harness\n---\nRead it closely.\n").expect("a tool");
    std::fs::write(folder.join("deeper.md"), "---\nkind: tool\nname: Deeper\nmodel: a-better-model\neffort: max\n---\nRead it closer.\n").expect("a tool");
    std::fs::write(folder.join("elsewhere.md"), "---\nkind: tool\nname: Elsewhere\nharness: another-harness\n---\nRead it.\n").expect("a tool");

    Arc::clone(&fleet).start_review_run(id.clone(), a_run_of("deep")).await.expect("started");
    settled(&fleet, &id).await;
    Arc::clone(&fleet).start_review_run(id.clone(), a_run_of("deeper")).await.expect("started");
    settled(&fleet, &id).await;
    let refused = Arc::clone(&fleet).start_review_run(id.clone(), a_run_of("elsewhere")).await;

    assert_eq!(judge.models(), ["a-model", "a-better-model"], "the review model, then the tool's own");
    assert_eq!(judge.efforts(), [Some(Effort::High), Some(Effort::Max)]);
    assert!(refused.is_err(), "Fleet runs one harness, and the file names another");
}

/// The thread's row of the set at `head`.
async fn row_at(rig: &Rig, job: &SessionId, head: &str) -> Option<(PrChecksState, Vec<ipc::PrCheckTool>)> {
    let rows = Arc::clone(&rig.fleet).get_session(job.clone()).await.expect("a session").rows;
    rows.into_iter().find_map(|row| match row {
        SessionRow::PrChecks { head: at, state, tools, .. } if at == head => Some((state, tools)),
        _ => None,
    })
}

async fn card_of(rig: &Rig, job: &SessionId) -> Option<CheckLeftovers> {
    let record = Arc::clone(&rig.fleet).get_session(job.clone()).await.expect("a session").session;
    record.waiting_for.into_iter().find(|one| one.source == WaitingSource::CheckLeftovers).and_then(|one| one.check_leftovers)
}

async fn names_run(rig: &Rig) -> Vec<(String, String)> {
    let mut runs: Vec<(String, String)> = ended(rig).await.into_iter().map(|run| (run.name, run.head)).collect();
    runs.sort();
    runs
}

fn run(tool: &str, head: &str) -> (String, String) {
    (tool.to_string(), head.to_string())
}

/// The opening's run costs 60 cents, past the rule's 50.
async fn past_the_cap(rule: &str) -> (Rig, SessionId) {
    let rig = rig_reading(FakeJudge::saying(NONE).costing(0.60), &["a.rs"], &["alpha", "beta"]);
    let job = through_a_rule(&rig, rule).await;
    until_told(&rig, &job).await;
    ended(&rig).await;
    (rig, job)
}

#[tokio::test]
async fn past_the_cap_a_run_is_held_on_the_card_until_the_owner_lets_it_go_on_and_the_next_push_holds_again() {
    let (rig, job) = past_the_cap(CAPPED).await;

    pushed(&rig, HEAD, PUSHED, &["a.rs"]);
    rig.fleet.check_head_seen(rig.manifest.as_str(), 12, PUSHED).await;

    assert_eq!(names_run(&rig).await, [run("alpha", HEAD)], "beta is held, not run");
    let (state, tools) = row_at(&rig, &job, PUSHED).await.expect("a row for the push");
    assert_eq!((state, tools.len()), (PrChecksState::HeldAtCap, 1));
    let card = card_of(&rig, &job).await.expect("a card");
    assert!(card.held_at_cap && card.findings.is_empty(), "{card:?}");

    let started = Arc::clone(&rig.fleet).release_check_cap(ReleaseCheckCap { repository: card.repository, number: 12 }).await.expect("let go");

    assert_eq!((started.head.as_deref(), started.tools.as_slice()), (Some(PUSHED), ["beta".to_string()].as_slice()));
    assert_eq!(names_run(&rig).await, [run("alpha", HEAD), run("beta", PUSHED)]);
    for _ in 0..500 {
        if card_of(&rig, &job).await.is_none() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(card_of(&rig, &job).await.is_none(), "nothing is held or left");

    // The release was for that head: the next push is held again.
    pushed(&rig, PUSHED, THIRD, &["a.rs"]);
    rig.fleet.check_head_seen(rig.manifest.as_str(), 12, THIRD).await;
    assert_eq!(names_run(&rig).await.len(), 2);
    assert_eq!(row_at(&rig, &job, THIRD).await.map(|(state, _)| state), Some(PrChecksState::HeldAtCap));
    assert!(card_of(&rig, &job).await.is_some_and(|card| card.held_at_cap));
}

#[tokio::test]
async fn a_rule_with_no_cap_runs_whatever_the_runs_cost() {
    let (rig, job) = past_the_cap(UNCAPPED).await;

    pushed(&rig, HEAD, PUSHED, &["a.rs"]);
    rig.fleet.check_head_seen(rig.manifest.as_str(), 12, PUSHED).await;

    assert_eq!(names_run(&rig).await, [run("alpha", HEAD), run("beta", PUSHED)]);
    assert!(card_of(&rig, &job).await.is_none());
}
