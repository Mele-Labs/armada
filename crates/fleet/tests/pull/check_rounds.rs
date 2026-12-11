//! The Job's one fix round on what its review tools found: the tools its push touched run again once, what is
//! left goes to the owner as one card, and his three acts clear it. **No model is called and no forge is reached**,
//! as in `check_sets`. `docs/concepts/pull-review.md`, *Agent runs*.

use std::sync::Arc;
use std::time::Duration;

use api::{HostedSessions, PullRequestPanel, Sessions};
use ipc::{
    CheckLeftovers, DismissCheckFinding, DismissWaiting, FindingMark, MarkCheckFinding, RuleOnDispute, SendBackCheckFinding, SessionId, WaitingSource,
    WaiveCheckFinding,
};
use testkit::FakeJudge;

use crate::check_sets::{ended, mark, rig_reading, through_a_rule, told_of, until_told, FINDINGS, NONE};
use crate::check_triggers::{pushed, PUSHED};
use crate::review_runs::HEAD;
use fleet_support::session_host::Rig;

const THIRD: &str = "5e4d3c2b5e4d3c2b5e4d3c2b5e4d3c2b5e4d3c2b";

/// `alpha` scoped to `a.rs` and `beta` to `b.rs`, both run when the pull request opens.
const SCOPED: &str = "version: 1\nrule_id: checks\nname: Run the review tools\nwhen: { job: pull_request_opened }\ndo:\n  - run_review_tools:\n      tools:\n        - { id: alpha, only: { files: ['a.rs'] } }\n        - { id: beta, only: { files: ['b.rs'] } }\n";

/// `alpha` alone, run when the pull request opens.
const ALPHA: &str = "version: 1\nrule_id: checks\nname: Run the review tools\nwhen: { job: pull_request_opened }\ndo:\n  - run_review_tools: { tools: [alpha] }\n";

/// The cards of what the review tools left, as the Job's Needs you holds them now.
async fn cards(rig: &Rig, job: &SessionId) -> Vec<CheckLeftovers> {
    let record = Arc::clone(&rig.fleet).get_session(job.clone()).await.expect("a session").session;
    record.waiting_for.into_iter().filter(|one| one.source == WaitingSource::CheckLeftovers).filter_map(|one| one.check_leftovers).collect()
}

async fn until_card(rig: &Rig, job: &SessionId) -> CheckLeftovers {
    for _ in 0..500 {
        if let Some(card) = cards(rig, job).await.pop() {
            return card;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no card was raised within five seconds");
}

/// Every run kept for pull request 12, by tool and head, sorted.
async fn runs_named(rig: &Rig) -> Vec<(String, String)> {
    let mut runs: Vec<(String, String)> = ended(rig).await.into_iter().map(|run| (run.name, run.head)).collect();
    runs.sort();
    runs
}

fn left(card: &CheckLeftovers) -> Vec<(&str, FindingMark)> {
    card.findings.iter().map(|one| (one.id.as_str(), one.mark.clone())).collect()
}

/// A Job through `rule`, told what its tools found.
async fn told_round(judge: FakeJudge, rule: &str) -> (Rig, SessionId) {
    let rig = rig_reading(judge, &["a.rs", "b.rs"], &["alpha", "beta"]);
    let job = through_a_rule(&rig, rule).await;
    until_told(&rig, &job).await;
    ended(&rig).await;
    (rig, job)
}

#[tokio::test]
async fn the_round_ends_on_the_last_mark_after_a_push_and_reruns_only_the_tool_whose_scope_the_fix_touched_once() {
    let (rig, job) = told_round(FakeJudge::answering(&[("alpha problems", FINDINGS), ("beta problems", FINDINGS)]), SCOPED).await;

    // The Job pushes its fix before marking: the push is the round's, and starts nothing of its own.
    pushed(&rig, HEAD, PUSHED, &["a.rs"]);
    rig.fleet.check_head_seen(rig.manifest.as_str(), 12, PUSHED).await;
    Arc::clone(&rig.fleet).mark_check_finding(None, mark(&job, "alpha-1", Some("b42a108"), false, Some("Bounded the loop."))).await.expect("marked");
    assert!(cards(&rig, &job).await.is_empty(), "no card while a finding is unmarked");
    Arc::clone(&rig.fleet).mark_check_finding(None, mark(&job, "beta-1", None, true, Some("A call for the owner."))).await.expect("marked");

    let card = until_card(&rig, &job).await;
    let run = |tool: &str, head: &str| (tool.to_string(), head.to_string());
    assert_eq!(runs_named(&rig).await, [run("alpha", HEAD), run("alpha", PUSHED), run("beta", HEAD)], "beta's scope was not touched");
    assert_eq!(left(&card), [("alpha-1", FindingMark::Unmarked), ("beta-1", FindingMark::ForOwner)], "alpha found it again, and beta's stands as the Job left it");
    assert_eq!((card.number, card.fixed, card.title.as_str()), (12, 1, "Take a draft out"));

    // A later push is no second round.
    pushed(&rig, PUSHED, THIRD, &["a.rs", "b.rs"]);
    rig.fleet.check_head_seen(rig.manifest.as_str(), 12, THIRD).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(runs_named(&rig).await.len(), 3, "nothing ran on the second push");
    assert_eq!(told_of(&rig, &job).await.len(), 1, "the re-run is told to nobody");
}

/// `alpha` run when the pull request opens, and `beta` on a push.
const BETA_ON_PUSH: &str = "version: 1\nrule_id: checks\nname: Run the review tools\nwhen: { job: pull_request_opened }\ndo:\n  - run_review_tools:\n      tools:\n        - { id: alpha }\n        - { id: beta, on: [push] }\n";

#[tokio::test]
async fn a_push_the_round_took_in_runs_the_tools_set_on_push_when_the_round_ends_with_no_fix() {
    let (rig, job) = told_round(FakeJudge::answering(&[("alpha problems", FINDINGS), ("beta problems", NONE)]), BETA_ON_PUSH).await;
    rig.fleet.check_head_seen(rig.manifest.as_str(), 12, HEAD).await;

    // A push while alpha's finding is unmarked is the round's, and starts nothing of its own.
    pushed(&rig, HEAD, PUSHED, &["a.rs"]);
    rig.fleet.check_head_seen(rig.manifest.as_str(), 12, PUSHED).await;
    assert_eq!(runs_named(&rig).await, [("alpha".to_string(), HEAD.to_string())]);
    // The round ends with nothing fixed, so nothing found re-runs, and the push still has its own tools.
    Arc::clone(&rig.fleet).mark_check_finding(None, mark(&job, "alpha-1", None, true, Some("A call for the owner."))).await.expect("marked");
    until_card(&rig, &job).await;

    let run = |tool: &str, head: &str| (tool.to_string(), head.to_string());
    for _ in 0..500 {
        if runs_named(&rig).await.len() > 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(runs_named(&rig).await, [run("alpha", HEAD), run("beta", PUSHED)], "beta is set on push; alpha found something and nothing was fixed");
}

#[tokio::test]
async fn a_round_that_leaves_nothing_raises_no_card_and_a_tool_that_failed_to_run_raises_one() {
    let (clean, job) = told_round(FakeJudge::saying(NONE), ALPHA).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(cards(&clean, &job).await.is_empty(), "a clean round raises no card");

    let (failed, job) = told_round(FakeJudge::answering(&[("alpha problems", "This is not the shape asked for.")]), ALPHA).await;
    let card = until_card(&failed, &job).await;
    assert_eq!(left(&card), [("alpha", FindingMark::Unmarked)]);
    assert!(card.findings[0].detail.starts_with("the answer was refused"), "{:?}", card.findings[0].detail);
}

fn git(root: &str, args: &[&str]) -> String {
    let done = std::process::Command::new("git")
        .args(["-c", "user.name=armada", "-c", "user.email=armada@example.invalid"])
        .args(args)
        .current_dir(root)
        .output()
        .expect("git runs");
    assert!(done.status.success(), "{args:?}: {}", String::from_utf8_lossy(&done.stderr));
    String::from_utf8_lossy(&done.stdout).trim().to_string()
}

#[tokio::test]
async fn the_card_carries_the_lines_each_finding_names_at_the_head_its_tool_read() {
    let rig = rig_reading(FakeJudge::answering(&[("alpha problems", FINDINGS)]), &["a.rs", "b.rs"], &["alpha", "beta"]);
    git(&rig.root, &["init", "--quiet"]);
    std::fs::write(std::path::Path::new(&rig.root).join("a.rs"), "let x = 2;\nlet y = x + 1;\nlet z = 3;\n").expect("a file");
    git(&rig.root, &["add", "a.rs"]);
    git(&rig.root, &["commit", "--quiet", "-m", "a"]);
    let head = git(&rig.root, &["rev-parse", "HEAD"]);
    // The pull request's page and the review bay both stand at that commit, so the set is kept at it.
    rig.fleet.fake_vcs().now_pull_request_page(Some(adapter_traits::PullRequestPageFacts { head: Some(head.clone()), ..crate::pull_request_panel::a_page() }));
    rig.fleet.fake_vcs().reading_pull_requests_at(&head);
    let job = through_a_rule(&rig, ALPHA).await;
    until_told(&rig, &job).await;
    ended(&rig).await;
    Arc::clone(&rig.fleet).mark_check_finding(None, mark(&job, "alpha-1", None, true, None)).await.expect("marked");

    let card = until_card(&rig, &job).await;
    assert_eq!(card.findings[0].lines.as_deref(), Some("let x = 2;\nlet y = x + 1;"), "lines 1 to 2 of a.rs at the head");
}

#[tokio::test]
async fn a_waive_keeps_the_owners_reason_and_takes_the_card_down_when_nothing_is_left() {
    let (rig, job) = told_round(FakeJudge::answering(&[("alpha problems", FINDINGS)]), ALPHA).await;
    Arc::clone(&rig.fleet).mark_check_finding(None, mark(&job, "alpha-1", None, true, Some("Needs a call."))).await.expect("marked");
    let card = until_card(&rig, &job).await;
    assert_eq!(left(&card), [("alpha-1", FindingMark::ForOwner)]);

    let blank = rig.fleet.waive_check_finding(WaiveCheckFinding { repository: card.repository.clone(), number: 12, finding: "alpha-1".into(), reason: " ".into() }).await.expect_err("refused");
    assert_eq!(blank.error().code.to_string(), "fleet.check_act_refused");
    let waived = rig.fleet.waive_check_finding(WaiveCheckFinding { repository: card.repository, number: 12, finding: "alpha-1".into(), reason: "The bound is checked upstream.".into() }).await.expect("waived");

    assert_eq!(waived.mark, FindingMark::Waived { reason: "The bound is checked upstream.".into() });
    assert!(cards(&rig, &job).await.is_empty(), "nothing is left, so the card is gone");
}

#[tokio::test]
async fn agreeing_with_a_dispute_waives_it_with_the_jobs_reason() {
    let (rig, job) = told_round(FakeJudge::answering(&[("alpha problems", FINDINGS)]), ALPHA).await;
    let dispute = MarkCheckFinding { disputed: true, ..mark(&job, "alpha-1", None, false, Some("The value is a u64 and cannot wrap here.")) };
    Arc::clone(&rig.fleet).mark_check_finding(None, dispute).await.expect("marked");
    let card = until_card(&rig, &job).await;
    assert_eq!(left(&card), [("alpha-1", FindingMark::Disputed)]);
    assert_eq!(card.findings[0].why.as_deref(), Some("The value is a u64 and cannot wrap here."));

    let ruled = Arc::clone(&rig.fleet).rule_on_dispute(RuleOnDispute { repository: card.repository, number: 12, finding: "alpha-1".into(), agree: true }).await.expect("ruled");

    assert_eq!(ruled.mark, FindingMark::Waived { reason: "The value is a u64 and cannot wrap here.".into() });
    assert!(cards(&rig, &job).await.is_empty());
}

#[tokio::test]
async fn disagreeing_sends_it_back_and_its_tool_runs_again_once_the_job_pushes_its_fix() {
    let (rig, job) = told_round(FakeJudge::answering_in_turn(&[FINDINGS, NONE]), ALPHA).await;
    Arc::clone(&rig.fleet).mark_check_finding(None, MarkCheckFinding { disputed: true, ..mark(&job, "alpha-1", None, false, Some("It cannot wrap.")) }).await.expect("marked");
    let card = until_card(&rig, &job).await;

    let ruled = Arc::clone(&rig.fleet).rule_on_dispute(RuleOnDispute { repository: card.repository.clone(), number: 12, finding: "alpha-1".into(), agree: false }).await.expect("ruled");
    assert_eq!(ruled.mark, FindingMark::SentBack);
    let told = told_of(&rig, &job).await;
    assert_eq!(told.len(), 2, "{told:#?}");
    assert!(told[1].starts_with("The owner sent alpha-1 on #12 back to you: Overflow."), "{}", told[1]);
    assert_eq!(left(&until_card(&rig, &job).await), [("alpha-1", FindingMark::SentBack)]);

    // Marked fixed with no push yet: nothing runs.
    Arc::clone(&rig.fleet).mark_check_finding(None, mark(&job, "alpha-1", Some("b42a108"), false, None)).await.expect("marked");
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(runs_named(&rig).await.len(), 1);

    pushed(&rig, HEAD, PUSHED, &["a.rs"]);
    rig.fleet.check_head_seen(rig.manifest.as_str(), 12, PUSHED).await;
    let runs = runs_named(&rig).await;
    for _ in 0..500 {
        if cards(&rig, &job).await.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    assert_eq!(runs, [("alpha".to_string(), HEAD.to_string()), ("alpha".to_string(), PUSHED.to_string())]);
    assert!(cards(&rig, &job).await.is_empty(), "the re-run came back clean, so nothing is left");
}

#[tokio::test]
async fn an_owner_act_on_a_finding_no_set_has_is_refused() {
    let (rig, job) = told_round(FakeJudge::answering(&[("alpha problems", FINDINGS)]), ALPHA).await;
    Arc::clone(&rig.fleet).mark_check_finding(None, mark(&job, "alpha-1", None, true, None)).await.expect("marked");
    let card = until_card(&rig, &job).await;

    let refused = Arc::clone(&rig.fleet).send_back_check_finding(SendBackCheckFinding { repository: card.repository.clone(), number: 12, finding: "alpha-9".into() }).await.expect_err("refused");
    assert_eq!(refused.error().code.to_string(), "fleet.check_act_refused");
    let not_disputed = Arc::clone(&rig.fleet).rule_on_dispute(RuleOnDispute { repository: card.repository, number: 12, finding: "alpha-1".into(), agree: true }).await.expect_err("refused");
    assert_eq!(not_disputed.error().code.to_string(), "fleet.check_act_refused");
}

#[tokio::test]
async fn a_dismissed_finding_and_a_dismissed_card_stay_off_needs_you_and_the_job_is_told_nothing() {
    let (rig, job) = told_round(FakeJudge::answering(&[("alpha problems", FINDINGS), ("beta problems", FINDINGS)]), SCOPED).await;
    for finding in ["alpha-1", "beta-1"] {
        Arc::clone(&rig.fleet).mark_check_finding(None, mark(&job, finding, None, true, None)).await.expect("marked");
    }
    let card = until_card(&rig, &job).await;
    assert_eq!(left(&card), [("alpha-1", FindingMark::ForOwner), ("beta-1", FindingMark::ForOwner)]);
    let told = told_of(&rig, &job).await;

    // One finding: off the card, and still off once Fleet works the card out again from the store.
    let one = DismissCheckFinding { repository: card.repository.clone(), number: 12, finding: "alpha-1".into() };
    assert_eq!(rig.fleet.dismiss_check_finding(one.clone()).await.expect("dismissed"), one);
    assert_eq!(left(&until_card(&rig, &job).await), [("beta-1", FindingMark::ForOwner)]);
    rig.fleet.check_card_kept(job.as_str(), rig.manifest.as_str(), 12).await;
    assert_eq!(left(&until_card(&rig, &job).await), [("beta-1", FindingMark::ForOwner)], "the dismissal is kept");

    // The whole card: gone from Needs you and from the store, and still gone on the next read.
    let item = format!("check_leftovers:{}#12", card.repository);
    let dismiss = DismissWaiting { session_id: job.clone(), item_id: item, reason: None, misread: false };
    Arc::clone(&rig.fleet).dismiss_waiting(dismiss).await.expect("dismissed");
    assert!(cards(&rig, &job).await.is_empty(), "the card is off Needs you");
    rig.fleet.check_card_kept(job.as_str(), rig.manifest.as_str(), 12).await;
    assert!(cards(&rig, &job).await.is_empty(), "and stays off");
    assert!(rig.fleet.store().lock().await.check_cards_of(job.as_str()).expect("reads").is_empty(), "nothing undismissed is left on it");

    assert_eq!(told_of(&rig, &job).await, told, "the Job is told nothing");
}
