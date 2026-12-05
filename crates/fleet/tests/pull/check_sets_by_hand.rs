//! A review tool the owner starts by hand from a pull request's Review tab: the Job that holds the pull request is
//! told when it ends, once, in the words of a rule's set, and can mark its findings. A pull request no Job holds tells
//! nobody. **No model is called and no forge is reached**, as in `check_sets`.
//! `docs/practices/protocol/the-checks-a-rule-runs-on-a-pull-request.md`.

use std::sync::Arc;
use std::time::Duration;

use api::{PullRequestPanel, Sessions};
use ipc::{FindingMark, PrCheckToolState, PrChecksState, ReviewRunKind, SessionId, StartReviewRun};
use store::{AttachmentState, Holder, KeptAttachment};
use testkit::FakeJudge;

use crate::check_sets::{answering_one_and_failing_the_other, ended, mark, rig_reading, row_of_set, told_of, until_told, NONE};
use fleet_support::session_host::Rig;

/// The Job holds pull request `number`.
async fn holds(rig: &Rig, job: &SessionId, number: u64) {
    let now = rig.fleet.now().as_str().to_string();
    let held = KeptAttachment {
        holder: Holder::session(job.as_str()),
        kind: "pr".into(),
        manifest_id: rig.manifest.as_str().into(),
        target: number.to_string(),
        state: AttachmentState::Standing,
        detail: Default::default(),
        since: now.clone(),
        changed_at: now,
    };
    rig.fleet.store().lock().await.attach(&held, false).expect("kept");
}

/// The owner presses `tool` on pull request 12.
async fn pressed(rig: &Rig, tool: &str, again: bool) {
    let start = StartReviewRun { number: 12, kind: ReviewRunKind::Tool, name: tool.into(), again, place: None, finding: None, since: None, harness: None, model: None };
    Arc::clone(&rig.fleet).start_review_run(rig.manifest.clone(), start).await.expect("started");
}

async fn until_told_times(rig: &Rig, job: &SessionId, times: usize) -> Vec<String> {
    for _ in 0..500 {
        let told = told_of(rig, job).await;
        if told.len() >= times {
            return told;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the Job was not told {times} times within five seconds");
}

#[tokio::test]
async fn a_tool_pressed_on_a_pull_request_a_job_holds_tells_the_job_once_when_it_ends() {
    let rig = rig_reading(answering_one_and_failing_the_other(), &["a.rs"], &["alpha", "beta"]);
    let job = rig.start().await;
    holds(&rig, &job, 12).await;

    pressed(&rig, "alpha", false).await;
    let told = until_told(&rig, &job).await;
    ended(&rig).await;
    Arc::clone(&rig.fleet).check_sets_resumed().await;
    tokio::time::sleep(Duration::from_millis(100)).await;

    let told_again = told_of(&rig, &job).await;
    assert_eq!(told_again.len(), 1, "told once, and a second reading of the set tells nothing: {told_again:#?}");
    assert_eq!(told, told_again);
    let text = &told[0];
    assert!(text.starts_with("The review tools finished on #12 at 3f9c1d2e."), "{text}");
    assert!(text.contains("alpha, 1 finding\nalpha-1  a.rs lines 1 to 2  Overflow  This can wrap past its limit. Check the bound first."), "{text}");
    assert!(!text.contains("beta"), "only the tool pressed is in it: {text}");
    let (number, state, tools) = row_of_set(&rig, &job).await;
    assert_eq!((number, state), (12, PrChecksState::Finished));
    assert_eq!(tools.iter().map(|tool| (tool.id.as_str(), tool.state)).collect::<Vec<_>>(), [("alpha", PrCheckToolState::Done)]);
}

#[tokio::test]
async fn a_finding_of_a_tool_pressed_by_hand_is_marked_like_one_of_a_rule() {
    let rig = rig_reading(answering_one_and_failing_the_other(), &["a.rs"], &["alpha", "beta"]);
    let job = rig.start().await;
    holds(&rig, &job, 12).await;
    pressed(&rig, "alpha", false).await;
    until_told(&rig, &job).await;

    let marked = Arc::clone(&rig.fleet).mark_check_finding(None, mark(&job, "alpha-1", Some("b42a108"), false, Some("Bounded the loop."))).await.expect("marked");

    assert_eq!((marked.number, marked.finding.as_str(), marked.mark.clone()), (12, "alpha-1", FindingMark::Fixed { commit: "b42a108".into() }));
    let (_, _, tools) = row_of_set(&rig, &job).await;
    assert_eq!(tools[0].findings[0].mark, FindingMark::Fixed { commit: "b42a108".into() });
}

#[tokio::test]
async fn a_tool_pressed_on_a_pull_request_no_live_job_holds_tells_nobody_and_keeps_no_set() {
    let rig = rig_reading(FakeJudge::saying(NONE), &["a.rs"], &["alpha"]);
    let over = rig.start().await;
    let elsewhere = rig.start().await;
    let idle = rig.start().await;
    holds(&rig, &over, 12).await;
    holds(&rig, &elsewhere, 13).await;
    {
        let mut store = rig.fleet.store().lock().await;
        let mut kept = store.session(over.as_str()).expect("read").expect("kept");
        kept.state = store::SessionState::Ended;
        store.keep_session(&kept).expect("kept");
    }

    pressed(&rig, "alpha", false).await;
    ended(&rig).await;
    tokio::time::sleep(Duration::from_millis(100)).await;

    for id in [&elsewhere, &idle] {
        assert!(told_of(&rig, id).await.is_empty(), "{id:?} is told nothing");
    }
    for id in [&over, &elsewhere, &idle] {
        assert!(rig.fleet.store().lock().await.check_sets_of(id.as_str()).expect("reads").is_empty(), "{id:?} keeps no set");
    }
}

#[tokio::test]
async fn a_second_tool_pressed_after_the_first_was_told_tells_the_job_again_once_with_both() {
    let rig = rig_reading(answering_one_and_failing_the_other(), &["a.rs"], &["alpha", "beta"]);
    let job = rig.start().await;
    holds(&rig, &job, 12).await;
    pressed(&rig, "alpha", false).await;
    until_told(&rig, &job).await;
    ended(&rig).await;

    pressed(&rig, "beta", false).await;
    let told = until_told_times(&rig, &job, 2).await;
    ended(&rig).await;
    Arc::clone(&rig.fleet).check_sets_resumed().await;
    tokio::time::sleep(Duration::from_millis(100)).await;

    let told_again = told_of(&rig, &job).await;
    assert_eq!(told_again.len(), 2, "told once more, and no more: {told_again:#?}");
    assert_eq!(told, told_again);
    assert!(!told[0].contains("beta"), "{}", told[0]);
    assert!(told[1].contains("alpha, 1 finding"), "{}", told[1]);
    assert!(told[1].contains("beta failed: the answer was refused"), "{}", told[1]);
    assert_eq!(rig.fleet.store().lock().await.check_sets_of(job.as_str()).expect("reads").len(), 1, "one set for the head");
}

#[tokio::test]
async fn a_kept_result_pressed_a_second_time_does_not_tell_a_job_that_was_told() {
    let rig = rig_reading(answering_one_and_failing_the_other(), &["a.rs"], &["alpha", "beta"]);
    let job = rig.start().await;
    holds(&rig, &job, 12).await;
    pressed(&rig, "alpha", false).await;
    until_told(&rig, &job).await;
    ended(&rig).await;

    pressed(&rig, "alpha", false).await;
    tokio::time::sleep(Duration::from_millis(100)).await;

    assert_eq!(told_of(&rig, &job).await.len(), 1);
}
