//! What a running Autopilot answers that is a repository's and not one item of a Job's: a green pull
//! request, an issue the picker was unsure of and a red main. And whose Jobs it answers for: those
//! it started, or with `running` every live Job of the repository. The call is the fake.

use std::sync::Arc;

use adapter_traits::{CiState, FollowedPull, PullQueue};
use api::{Autopilots, Sessions};
use fleet::main_ci::{MainChange, MainChanged};
use ipc::{AnswerFleetAsk, AutopilotDecision, AutopilotSettings, AutopilotWork, FleetAskKind, NeedsYouAct};
use testkit::{FakeJudge, FakeTracker, FakeTrackers};

use fleet_support::autopilot_decisions::{item, keep, rig_calling, started, told, waiting, SURE_OF_THE_FIRST};
use fleet_support::session_host::rig_fitted;
#[allow(unused_imports)]
use fleet_support::autopilot_decisions_repository::*;


#[tokio::test]
async fn a_green_pull_request_is_landed_the_way_auto_land_lands_it() {
    let (rig, judge, id) = holding(pull(CiState::Passed)).await;
    started(&rig, &[AutopilotDecision::Land]).await;

    assert_eq!(rig.fleet.decision_pass().await.expect("passed"), 1);
    assert_eq!(rig.fleet.decision_pass().await.expect("passed"), 0, "a commit is decided once");

    assert_eq!(rig.fleet.fake_vcs().times_asked_for_auto_merge(), 1);
    assert!(judge.asked().last().unwrap().contains("Take a draft out"), "the helper reads the pull request's title");
    let rows = rig.fleet.store().lock().await.autopilot_decisions_to_review().unwrap();
    assert_eq!((rows[0].kind.as_str(), rows[0].session_id.as_deref()), ("land", Some(id.as_str())));
}

#[tokio::test]
async fn a_pull_request_whose_checks_are_not_green_is_never_landed() {
    for read in [pull(CiState::Failed), pull(CiState::Pending), FollowedPull { checks: Vec::new(), ..pull(CiState::Passed) }] {
        let (rig, judge, _) = holding(read).await;
        started(&rig, &[AutopilotDecision::Land]).await;
        let before = judge.asked().len();

        assert_eq!(rig.fleet.decision_pass().await.expect("passed"), 0);

        assert_eq!(rig.fleet.fake_vcs().times_asked_for_auto_merge(), 0);
        assert_eq!(judge.asked().len(), before, "a pull request not green is not asked about");
    }
}

#[tokio::test]
async fn a_conflicting_one_a_merging_one_and_an_unchecked_land_are_left() {
    for (read, boxes) in [
        (FollowedPull { conflicting: true, ..pull(CiState::Passed) }, vec![AutopilotDecision::Land]),
        (FollowedPull { auto_merge: true, ..pull(CiState::Passed) }, vec![AutopilotDecision::Land]),
        (FollowedPull { queue: PullQueue::Waiting, ..pull(CiState::Passed) }, vec![AutopilotDecision::Land]),
        (pull(CiState::Passed), vec![AutopilotDecision::Plan]),
    ] {
        let (rig, _, _) = holding(read).await;
        started(&rig, &boxes).await;
        assert_eq!(rig.fleet.decision_pass().await.expect("passed"), 0);
        assert_eq!(rig.fleet.fake_vcs().times_asked_for_auto_merge(), 0);
    }
}

#[tokio::test]
async fn a_job_with_auto_land_on_is_left_to_auto_land() {
    let (rig, _, id) = holding(pull(CiState::Passed)).await;
    started(&rig, &[AutopilotDecision::Land]).await;
    fleet_support::auto_land::auto_land(&rig, &id, true).await;
    let asked = rig.fleet.fake_vcs().times_asked_for_auto_merge();

    assert_eq!(rig.fleet.decision_pass().await.expect("passed"), 0);

    assert_eq!(rig.fleet.fake_vcs().times_asked_for_auto_merge(), asked);
}

#[tokio::test]
async fn an_issue_the_picker_set_aside_is_started_when_unsure_is_checked_and_the_helper_is_sure() {
    let (rig, judge) = rig_calling("choice: 1\nsure: yes\nbecause: the instruction covers it");
    started(&rig, &[AutopilotDecision::Unsure]).await;
    let pick = set_aside(&rig, "Fix the reader").await;

    assert_eq!(rig.fleet.decision_pass().await.expect("passed"), 1);
    assert_eq!(rig.fleet.decision_pass().await.expect("passed"), 0, "it is started once");

    assert!(judge.asked().last().unwrap().contains("the instruction does not say whether it covers docs"));
    let started_as = rig.fleet.get_autopilot(rig.manifest.clone()).await.expect("held");
    let one = started_as.picks.iter().find(|one| one.pick_id == pick).expect("the pick");
    assert_eq!(one.state, ipc::AutopilotPickState::Started);
    assert!(one.session_id.is_some(), "a Job started on it");
}

#[tokio::test]
async fn an_issue_set_aside_waits_when_unsure_is_not_checked_or_the_helper_is_not_sure() {
    let (rig, _) = rig_calling("choice: 1\nsure: yes\nbecause: x");
    started(&rig, &[AutopilotDecision::Land]).await;
    set_aside(&rig, "Fix the reader").await;
    assert_eq!(rig.fleet.decision_pass().await.expect("passed"), 0);

    let (rig, _) = rig_calling("choice: 1\nsure: no\nbecause: it may need a decision");
    started(&rig, &[AutopilotDecision::Unsure]).await;
    set_aside(&rig, "Fix the reader").await;
    assert_eq!(rig.fleet.decision_pass().await.expect("passed"), 0);

    let (rig, judge) = rig_calling("choice: 1\nsure: yes\nbecause: x");
    started(&rig, &EVERY).await;
    set_aside(&rig, "Remove the legacy reader").await;
    assert_eq!(rig.fleet.decision_pass().await.expect("passed"), 0, "destructive waits");
    assert!(judge.asked().is_empty());
}

/// The owner's ruling of 13 Nov 2026: a red main's fix Job starts whatever the Autopilot switch says.
#[tokio::test]
async fn a_red_main_is_fixed_by_one_job_once_for_each_red_commit_with_autopilot_off() {
    let (rig, judge) = rig_calling(SURE_OF_THE_FIRST);
    red_main(&rig, &"b".repeat(40)).await;

    assert_eq!(rig.fleet.reds_fixed().await, 1);
    assert_eq!(rig.fleet.reds_fixed().await, 0, "a Job holds it, and it was started for");

    assert_eq!(jobs_titled(&rig, "Fix main").await, 1);
    assert!(judge.asked().is_empty(), "no call is made for a red");
    let main = rig.fleet.store().lock().await.main_ci(&rig.root).unwrap().unwrap();
    assert!(rig.fleet.taking(&main).await.is_some(), "the red is claimed for the Job it started");
}

/// A red nobody is on, as one whose fix Job ended without fixing it leaves, is Fleet's own row of To review.
#[tokio::test]
async fn a_red_main_nobody_is_on_is_a_row_of_to_review_whose_start_a_fix_starts_the_fix_and_puts_it_away() {
    let (rig, _) = rig_calling(SURE_OF_THE_FIRST);
    red_main(&rig, &"b".repeat(40)).await;
    let main = rig.fleet.store().lock().await.main_ci(&rig.root).unwrap().unwrap();
    let changed = [MainChanged { change: MainChange::WentRed, now: main }];
    rig.fleet.red_asks_kept(&changed).await;
    rig.fleet.red_asks_kept(&changed).await;

    let listed = rig.fleet.list_to_review(None).await.expect("listed").fleet;
    assert_eq!(listed.len(), 1, "asked once for its commit");
    let ask = &listed[0];
    assert_eq!((ask.kind, ask.row.text.as_str()), (FleetAskKind::RedMain, "Main is red"));
    assert!(ask.why.starts_with("Main is red at bbbbbbb."), "{}", ask.why);
    let NeedsYouAct::Answer { options, other: false } = &ask.row.act else { panic!("a row with choices: {:?}", ask.row.act) };
    assert_eq!(options.iter().map(|one| one.label.as_str()).collect::<Vec<_>>(), ["Start a fix"]);

    let answered = rig.fleet.fleet_ask_answered(AnswerFleetAsk { id: ask.row.id.clone(), choice: 0 }).await.expect("pressed");
    assert!(answered.started.is_some(), "the fix Job's id comes back");
    assert_eq!(jobs_titled(&rig, "Fix main").await, 1);
    assert!(rig.fleet.list_to_review(None).await.expect("listed").fleet.is_empty(), "his pick puts it away");
    rig.fleet.red_asks_kept(&changed).await;
    assert!(rig.fleet.list_to_review(None).await.expect("listed").fleet.is_empty(), "a Job is on it, so it is not asked again");
}

#[tokio::test]
async fn a_red_is_not_autopilots_and_a_live_job_holding_it_gets_no_second_fix() {
    let (rig, _) = rig_calling(SURE_OF_THE_FIRST);
    started(&rig, &[AutopilotDecision::Red]).await;
    red_main(&rig, &"b".repeat(40)).await;
    assert_eq!(rig.fleet.decision_pass().await.expect("passed"), 0, "Autopilot starts nothing for a red");
    assert_eq!(jobs_titled(&rig, "Fix main").await, 0);

    let (rig, _) = rig_calling(SURE_OF_THE_FIRST);
    let holder = rig.start().await;
    red_main(&rig, &"b".repeat(40)).await;
    let main = rig.fleet.store().lock().await.main_ci(&rig.root).unwrap().unwrap();
    rig.fleet.recorded_session_take(&main, holder.as_str(), store::TakenHow::Took, None).await;
    assert_eq!(rig.fleet.reds_fixed().await, 0, "a live Job holds it");
    assert_eq!(jobs_titled(&rig, "Fix main").await, 0);
}

// ---- Whose Jobs ----

#[tokio::test]
async fn without_running_only_the_jobs_autopilot_started_are_answered() {
    let (rig, judge) = rig_calling(SURE_OF_THE_FIRST);
    let id = rig.start().await;
    let settings = |running| AutopilotSettings {
        instruction: "Fix what is open".into(),
        at_once: 1,
        until: None,
        spend_cap_micros: None,
        session_cap: None,
        weekly_cap_percent: None,
        on_autopilot: AutopilotWork { backlog: false, running, reports: false },
        decisions: [AutopilotDecision::Recommended].into_iter().collect(),
        project: None,
    };
    rig.fleet.start_autopilot(rig.manifest.clone(), settings(false)).await.expect("started");
    keep(&rig, &id, &[item("a", "Which clock?", &["Frozen (Recommended)", "Fake"])]).await;

    assert_eq!(rig.fleet.decision_pass().await.expect("passed"), 0, "a Job Autopilot did not start is not its to answer");
    assert!(judge.asked().is_empty());

    rig.fleet.stop_autopilot(rig.manifest.clone()).await.expect("stopped");
    rig.fleet.start_autopilot(rig.manifest.clone(), settings(true)).await.expect("started");
    assert_eq!(rig.fleet.decision_pass().await.expect("passed"), 1, "with running it brings every live Job under the rules");
    assert!(told(&rig, &id).await.last().unwrap().starts_with("Re: Which clock?"));
    assert!(waiting(&rig, &id).await.is_empty());
}

#[tokio::test]
async fn an_autopilot_answers_for_the_jobs_it_started_by_a_pick() {
    let (rig, _) = rig_calling("choice: 1\nsure: yes\nbecause: the instruction covers it");
    started(&rig, &[AutopilotDecision::Unsure, AutopilotDecision::Recommended]).await;
    set_aside(&rig, "Fix the reader").await;
    rig.fleet.decision_pass().await.expect("passed");
    let session = rig.fleet.store().lock().await.autopilot_decisions_to_review().unwrap()[0].session_id.clone().expect("a Job");
    let session = ipc::SessionId::carried(session);
    keep(&rig, &session, &[item("a", "Which clock?", &["Frozen (Recommended)", "Fake"])]).await;

    assert_eq!(rig.fleet.decision_pass().await.expect("passed"), 1);

    assert!(waiting(&rig, &session).await.is_empty());
}

// ---- The backlog ----

#[tokio::test]
async fn with_the_backlog_off_the_pass_picks_no_issues() {
    for (backlog, picks) in [(false, false), (true, true)] {
        let judge = Arc::new(FakeJudge::saying("issue: none\nworkflow: none\nsure: no\nbecause: nothing fits"));
        let held = Arc::clone(&judge);
        let rig = rig_fitted(move |fittings| {
            fittings.judge = held;
            fittings.trackers = Arc::new(FakeTrackers::empty().tracker(Arc::new(FakeTracker::listing(vec![FakeTracker::issue(5, "Fix the reader")]))));
        });
        let settings = AutopilotSettings {
            instruction: "Fix what is open".into(),
            at_once: 1,
            until: None,
            spend_cap_micros: None,
            session_cap: None,
            weekly_cap_percent: None,
            on_autopilot: AutopilotWork { backlog, running: false, reports: false },
            decisions: Default::default(),
            project: None,
        };
        rig.fleet.start_autopilot(rig.manifest.clone(), settings).await.expect("started");

        rig.fleet.autopilot_pass().await.expect("passed");

        let asked = judge.asked().iter().any(|question| question.contains("You choose the next issue"));
        assert_eq!(asked, picks, "backlog {backlog}");
    }
}
