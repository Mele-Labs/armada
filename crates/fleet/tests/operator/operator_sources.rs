//! Work from outside a Job's own run, with the Operator's session not running: a report is told to nobody and
//! stays where it is, an issue is new only after the first read of its tracker, and a Later item handed over
//! that no open issue covers is refused whatever the Operator is, so the Job settles it itself. A red main
//! reaches the Autopilot that finds it, and a red a Job already holds never does.

use std::sync::Arc;

use adapter_traits::{FromOutside, OpenIssue};
use api::Sessions;
use ipc::{AutopilotDecision, LaterHow, ReportBug, SessionId, SettleLater};
use testkit::{FakeBeads, FakeBeadsRemote, FakeTracker, FakeTrackers};

use fleet_support::autopilot_decisions::{rig_calling, started, SURE_OF_THE_FIRST};
use fleet_support::autopilot_decisions_repository::{jobs_titled, red_main};
use fleet_support::backlog::{machine, manifest};
use fleet_support::session_host::{rig_fitted, Rig};
#[allow(unused_imports)]
use fleet_support::operator_sources::*;


#[tokio::test]
async fn a_report_is_told_to_nobody_while_the_operators_session_is_not_running_and_stays_where_it_is() {
    let rig = rig_listing();
    on(&rig).await;
    let id = rig.start_titled(Some("Build the pane")).await;
    let report = reported(&rig, &id, "Terminal scrollback lost on redraw").await;

    rig.fleet.sources_handed().await;
    rig.fleet.sources_handed().await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;

    assert!(rulings(&rig).await.is_empty());
    assert_eq!(rig.fleet.store().lock().await.bug_report_issue(&report).expect("read"), None);
    assert_eq!(jobs_titled(&rig, "Terminal scrollback lost on redraw").await, 0, "no Job starts from a report");
}

#[tokio::test]
async fn an_issue_is_new_only_after_the_first_read_and_one_assigned_is_not_new() {
    let rig = rig_listing();
    on(&rig).await;
    let seat = rig.fleet.operator_seat();
    let manifest = rig.manifest.as_str();

    seat.issues_read(manifest, &listed(&[(5, SCROLLBACK)]));
    let mut assigned = FakeTracker::issue(8, "Somebody's own work");
    assigned.assignees = vec![FromOutside::verbatim("someone")];
    let mut read = listed(&[(5, SCROLLBACK), (7, "Usage meter shows yesterday's tokens")]);
    read.push(assigned);
    seat.issues_read(manifest, &read);
    rig.fleet.sources_handed().await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;

    assert!(rulings(&rig).await.is_empty(), "nothing is ruled, and nothing starts");
    assert_eq!(jobs_titled(&rig, "Usage meter shows yesterday's tokens").await, 0);
}

#[tokio::test]
async fn a_later_item_cannot_be_handed_over_with_the_operator_on_or_off_and_the_job_settles_it_itself() {
    let sentence = "I will move the fixture loader into its own crate.";
    let (rig, id) = keeping_one(sentence).await;

    let refused = rig.fleet.settle_later(None, handing(&id, "later-1")).await.expect_err("refused off");
    assert!(format!("{refused:?}").contains("handed is not a way to settle it"), "{refused:?}");

    on(&rig).await;
    let refused = rig.fleet.settle_later(None, handing(&id, "later-1")).await.expect_err("refused on, as it is off");
    assert!(format!("{refused:?}").contains("handed is not a way to settle it"), "{refused:?}");
    rig.fleet.sources_handed().await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert!(rulings(&rig).await.is_empty(), "nothing in the Log");
    let open = rig.fleet.open_issues(&manifest(&rig)).await.expect("read");
    assert!(!open.iter().any(|one| one.title.as_written() == sentence), "nothing is filed: {open:#?}");

    let dropped = SettleLater { how: LaterHow::Dropped, ..handing(&id, "later-1") };
    rig.fleet.settle_later(None, dropped).await.expect("the Job settles it itself");
}

/// The owner's ruling of 13 Nov 2026: a red main's fix Job starts at once, with no go-ahead to press.
#[tokio::test]
async fn a_red_main_starts_its_fix_at_once_with_the_operator_on_and_asks_nothing() {
    let (rig, judge) = rig_calling(SURE_OF_THE_FIRST);
    switched(&rig, "features.operator", true).await;
    let commit = "b".repeat(40);
    red_main(&rig, &commit).await;
    let item = format!("red:{}:{commit}", rig.manifest.as_str());

    assert_eq!(rig.fleet.reds_fixed().await, 1);
    assert_eq!(jobs_titled(&rig, "Fix main").await, 1);
    let main = rig.fleet.store().lock().await.main_ci(&rig.root).unwrap().unwrap();
    rig.fleet.red_item_offered(&main).await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let page = rig.fleet.operator_page_wire().await.expect("page");
    assert!(!page.turn.iter().any(|one| one.item.id == item), "no go-ahead for a red a Job has");
    assert!(judge.asked().is_empty(), "no call is made for a red");
}

#[tokio::test]
async fn a_red_main_a_job_already_holds_starts_no_second_fix() {
    let (rig, _) = rig_calling(SURE_OF_THE_FIRST);
    switched(&rig, "features.operator", true).await;
    let holder = rig.start().await;
    started(&rig, &[AutopilotDecision::Red]).await;
    red_main(&rig, &"b".repeat(40)).await;
    let main = rig.fleet.store().lock().await.main_ci(&rig.root).unwrap().unwrap();
    rig.fleet.recorded_session_take(&main, holder.as_str(), store::TakenHow::Took, None).await;

    assert_eq!(rig.fleet.decision_pass().await.expect("passed"), 0);
    rig.fleet.decision_pass().await.expect("passed");
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;

    assert!(rulings(&rig).await.is_empty(), "nothing in the Log");
    assert_eq!(jobs_titled(&rig, "Fix main").await, 0);
}
