//! A hosted Job whose process dies with a turn open is started again by Fleet and told to continue,
//! in words its thread does not show, three times inside five minutes at most, and not at all when
//! the person stopped, paused, snoozed or closed it or a limit holds it. At boot the same path starts
//! a Job whose keeper is gone. The stand-in process host is `session_host`'s, and the store's open
//! turn is read directly.

use std::sync::Arc;
use std::time::Duration;

use api::HostedSessions;
use ipc::{SessionId, SessionRow, StopSession};
use store::KeptOpenTurn;

use fleet_support::session_host::{eventually, rig_fitted, rig_placing, Rig};
use crate::session_pause::{holding_slot_one, pause};
use fleet_support::session_queue::close;
use fleet::session_host::Heard;

const WORD: &str = "Continue where you left off.";

fn rig() -> Rig {
    rig_fitted(|_| {})
}

async fn open_turn(rig: &Rig, id: &SessionId) -> Option<KeptOpenTurn> {
    rig.fleet.store().lock().await.open_turn(id.as_str()).expect("reads")
}

/// A Job whose first process has said its first line, so a turn is open.
async fn working(rig: &Rig) -> SessionId {
    let id = rig.start().await;
    rig.send(&id, "go").await;
    eventually(|| async { rig.stand_in.starts().len() == 1 }).await;
    rig.stand_in.init(0);
    eventually(|| async { open_turn(rig, &id).await.is_some() }).await;
    id
}

async fn told(rig: &Rig, index: usize) -> bool {
    eventually(|| async { rig.stand_in.starts().len() > index }).await;
    rig.stand_in.process(index).sent.lock().unwrap().iter().any(|line| line.contains(WORD))
}

/// Long enough for a start that was going to happen to have happened.
async fn settle() {
    tokio::time::sleep(Duration::from_millis(150)).await;
}

/// Whether any row of the thread is a message in Fleet's voice.
async fn fleet_spoke(rig: &Rig, id: &SessionId) -> bool {
    rig.rows(id).await.iter().any(|row| {
        matches!(row, SessionRow::Message { from: ipc::SessionVoice::Session { id, .. }, .. } if id == "fleet")
            || matches!(row, SessionRow::Message { text, .. } if text.contains(WORD))
    })
}

#[tokio::test]
async fn a_process_that_ends_in_a_turn_is_started_again_and_told_to_continue() {
    let rig = rig();
    let id = working(&rig).await;

    rig.stand_in.hears(0, Heard::Gone);

    eventually(|| async { rig.stand_in.starts().len() == 2 }).await;
    eventually(|| async { told(&rig, 1).await }).await;
    let kept = open_turn(&rig, &id).await.expect("the turn is still kept");
    assert_eq!(kept.started_again, 1);
    assert!(kept.ended_at.is_some());
}

#[tokio::test]
async fn three_deaths_inside_five_minutes_get_three_continues_and_the_fourth_none() {
    let rig = rig();
    let id = working(&rig).await;
    for death in 0..3 {
        rig.stand_in.hears(death, Heard::Gone);
        eventually(|| async { rig.stand_in.starts().len() == death + 2 }).await;
        assert!(told(&rig, death + 1).await, "continue {} sent", death + 1);
        rig.stand_in.init(death + 1);
    }

    rig.stand_in.hears(3, Heard::Gone);
    settle().await;

    assert_eq!(rig.stand_in.starts().len(), 4, "no fifth process");
    let kept = open_turn(&rig, &id).await.expect("the turn is still kept");
    assert_eq!((kept.started_again, kept.ended_at.is_some()), (3, true));
    let record = Arc::clone(&rig.fleet).get_session(id.clone()).await.expect("a session").session;
    assert_eq!(record.standing, Some(ipc::SessionStanding::Stopped), "left stopped");
}

#[tokio::test]
async fn the_continue_is_not_in_the_threads_visible_messages() {
    let rig = rig();
    let id = working(&rig).await;

    rig.stand_in.hears(0, Heard::Gone);
    eventually(|| async { told(&rig, 1).await }).await;
    settle().await;

    assert!(!fleet_spoke(&rig, &id).await, "the agent alone reads the continue");
}

/// What each restart leaves in the thread, in order: `None` restarted, `Some(n)` stopped after `n`.
async fn restarts(rig: &Rig, id: &SessionId) -> Vec<Option<u32>> {
    rig.rows(id).await.iter().filter_map(|row| match row {
        SessionRow::Restart { stopped_after, .. } => Some(*stopped_after),
        _ => None,
    }).collect()
}

#[tokio::test]
async fn each_restart_leaves_one_quiet_row_and_the_cap_says_it_stopped() {
    let rig = rig();
    let id = working(&rig).await;
    for death in 0..3 {
        rig.stand_in.hears(death, Heard::Gone);
        eventually(|| async { told(&rig, death + 1).await }).await;
        rig.stand_in.init(death + 1);
    }
    assert_eq!(restarts(&rig, &id).await, [None, None, None], "one row each");

    rig.stand_in.hears(3, Heard::Gone);
    eventually(|| async { restarts(&rig, &id).await.len() == 4 }).await;
    assert_eq!(restarts(&rig, &id).await, [None, None, None, Some(3)]);
    assert!(!fleet_spoke(&rig, &id).await, "and no message beside them");
}

#[tokio::test]
async fn a_finished_turn_deletes_the_row_so_a_later_death_starts_again() {
    let rig = rig();
    let id = working(&rig).await;
    rig.stand_in.hears(0, Heard::Gone);
    eventually(|| async { rig.stand_in.starts().len() == 2 }).await;
    rig.stand_in.init(1);
    rig.stand_in.finishes(1, "done");
    eventually(|| async { open_turn(&rig, &id).await.is_none() }).await;

    rig.send(&id, "more").await;
    rig.stand_in.init(1);
    eventually(|| async { open_turn(&rig, &id).await.is_some() }).await;
    rig.stand_in.hears(1, Heard::Gone);

    eventually(|| async { rig.stand_in.starts().len() == 3 }).await;
    assert_eq!(open_turn(&rig, &id).await.expect("kept").started_again, 1, "counted anew");
}

#[tokio::test]
async fn a_job_the_person_stopped_is_not_started() {
    let rig = rig();
    let id = working(&rig).await;

    rig.fleet.stop_session(StopSession { session_id: id.clone() }).await.expect("stopped");
    assert!(open_turn(&rig, &id).await.is_none(), "the turn is closed");
    rig.stand_in.hears(0, Heard::Gone);
    settle().await;

    assert_eq!(rig.stand_in.starts().len(), 1);
}

#[tokio::test]
async fn a_job_the_person_paused_is_not_started() {
    let rig = rig_placing(None);
    let id = holding_slot_one(&rig).await;

    rig.fleet.pause_session(pause(&id)).await.expect("paused");
    assert!(open_turn(&rig, &id).await.is_none(), "the turn is closed");
    rig.stand_in.hears(0, Heard::Gone);
    settle().await;

    assert_eq!(rig.stand_in.starts().len(), 1);
}

#[tokio::test]
async fn a_snoozed_job_gets_no_continue() {
    let rig = rig();
    let id = working(&rig).await;
    // The row a snooze raced past: kept, with the turn still open.
    rig.fleet.store().lock().await.keep_session_snooze(id.as_str(), Some("2099-01-01T00:00:00.000Z")).expect("kept");

    rig.stand_in.hears(0, Heard::Gone);
    eventually(|| async { open_turn(&rig, &id).await.is_none() }).await;
    settle().await;

    assert_eq!(rig.stand_in.starts().len(), 1);
}

#[tokio::test]
async fn a_job_the_person_closed_is_not_started() {
    let rig = rig_placing(None);
    let id = working(&rig).await;

    close(&rig, &id).await;
    assert!(open_turn(&rig, &id).await.is_none(), "the turn is closed");
    rig.stand_in.hears(0, Heard::Gone);
    settle().await;

    assert_eq!(rig.stand_in.starts().len(), 1);
}

#[tokio::test]
async fn a_job_held_for_a_limit_is_not_started_and_its_turn_is_closed() {
    let rig = rig();
    let id = working(&rig).await;
    rig.fleet.store().lock().await.keep_session_limit(id.as_str(), "2026-11-04T00:00:00Z").expect("kept");

    rig.stand_in.hears(0, Heard::Gone);
    eventually(|| async { open_turn(&rig, &id).await.is_none() }).await;
    settle().await;

    assert_eq!(rig.stand_in.starts().len(), 1);
}

#[tokio::test]
async fn after_a_restart_a_job_with_an_open_turn_and_no_keeper_is_told_to_continue_quietly() {
    let (rig, id) = working_then_restarted().await;

    Arc::clone(&rig.fleet).open_turns_started().await;

    eventually(|| async { rig.stand_in.starts().len() == 1 }).await;
    eventually(|| async { told(&rig, 0).await }).await;
    assert!(!fleet_spoke(&rig, &id).await, "no note and no message");
}

#[tokio::test]
async fn after_a_restart_a_paused_job_is_not_started_and_gets_no_note() {
    let rig = rig_placing(None);
    let id = holding_slot_one(&rig).await;
    rig.fleet.pause_session(pause(&id)).await.expect("paused");
    // The row a pause raced past: open, with the Job paused.
    rig.fleet.store().lock().await.turn_opened(id.as_str(), "2026-11-03T10:00:00Z").expect("opened");
    let rig = rig.restarted(|_| {});

    Arc::clone(&rig.fleet).open_turns_started().await;
    settle().await;

    assert!(rig.stand_in.starts().is_empty());
    assert!(open_turn(&rig, &id).await.is_none(), "the turn is closed");
    assert!(
        !rig.rows(&id).await.iter().any(|row| matches!(row, SessionRow::Message { text, .. } if text.contains("while Fleet was down"))),
        "no note"
    );
}

async fn working_then_restarted() -> (Rig, SessionId) {
    let rig = rig();
    let id = working(&rig).await;
    (rig.restarted(|_| {}), id)
}
