//! A live Job that waits on another Job: it pauses when its turn ends and Fleet resumes it when the
//! condition holds. `docs/concepts/session/pausing-a-job.md`, *A wait on another Job*.

use std::sync::Arc;

use api::{HostedSessions, Sessions};
use ipc::{ClearWait, CloseSession, LiveWaitStanding, SessionId, SessionRecord, ShowWindow, StartCondition, WaitOnJob};

use crate::session_pause::{holding_slot_one, pause, resume};
use fleet_support::session_host::{eventually, rig_placing, Rig};

/// A rig with the watcher production starts beside it, which reads a wait against the Job it waits on.
fn rig() -> Rig {
    let rig = rig_placing(None);
    fleet::after_following::keep_the_waiting(Arc::clone(&rig.fleet));
    rig
}

/// The turn of a Job from [`holding_slot_one`] ends. Its edit was held for the slot, so the process ends
/// its turn, Fleet moves it into the slot, and the turn ends where the process resumed there finishes.
async fn turn_ends(rig: &Rig, said: &str) {
    rig.stand_in.finishes(0, "moving into the slot");
    eventually(|| async { rig.stand_in.starts().len() == 2 }).await;
    rig.stand_in.init(1);
    rig.stand_in.finishes(1, said);
}

fn wait_on(id: &SessionId, on: &SessionId) -> WaitOnJob {
    WaitOnJob { session_id: Some(id.clone()), on: on.as_str().to_string(), condition: StartCondition::Ends }
}

async fn row_of(rig: &Rig, id: &SessionId) -> SessionRecord {
    Arc::clone(&rig.fleet).get_session(id.clone()).await.expect("a session").session
}

fn paused(record: &SessionRecord) -> bool {
    record.hosted.as_ref().expect("hosted").paused.is_some()
}

fn standing(record: &SessionRecord) -> Option<LiveWaitStanding> {
    record.live_wait.as_ref().map(|wait| wait.standing)
}

fn code(refusal: api::Refusal) -> String {
    match refusal {
        api::Refusal::IllegalMove(why) | api::Refusal::Unacceptable(why) => why.code,
        other => panic!("not a refusal with a code: {other:?}"),
    }
}

async fn close(rig: &Rig, id: &SessionId) {
    Arc::clone(&rig.fleet).close_session(CloseSession { session_id: id.clone() }).await.expect("closed");
}

fn walk(id: &SessionId) -> ShowWindow {
    ShowWindow { url: "http://localhost:5173/walk".into(), title: None, session_id: Some(id.clone()), variations: Vec::new(), ..Default::default() }
}

/// Job `a` mid-turn, waiting on `b`, and paused where its turn ends.
async fn paused_by_its_wait(rig: &Rig) -> (SessionId, SessionId) {
    let a = holding_slot_one(rig).await;
    let b = rig.start().await;
    Arc::clone(&rig.fleet).wait_on_job(None, wait_on(&a, &b)).await.expect("set");
    turn_ends(rig, "done for now").await;
    eventually(|| async { paused(&row_of(rig, &a).await) }).await;
    (a, b)
}

#[tokio::test]
async fn a_working_job_pauses_where_its_turn_ends_and_not_before() {
    let rig = rig();
    let a = holding_slot_one(&rig).await;
    let b = rig.start().await;

    let set = Arc::clone(&rig.fleet).wait_on_job(None, wait_on(&a, &b)).await.expect("set");
    assert!(!paused(&set), "the turn runs on");
    assert_eq!(standing(&set), Some(LiveWaitStanding::Due));

    turn_ends(&rig, "done for now").await;
    eventually(|| async { paused(&row_of(&rig, &a).await) }).await;
    assert_eq!(standing(&row_of(&rig, &a).await), Some(LiveWaitStanding::Paused), "the pause is the wait's");
}

#[tokio::test]
async fn the_condition_holding_resumes_a_job_its_wait_paused() {
    let rig = rig();
    let (a, b) = paused_by_its_wait(&rig).await;

    close(&rig, &b).await;

    eventually(|| async { !paused(&row_of(&rig, &a).await) }).await;
    assert_eq!(row_of(&rig, &a).await.live_wait, None, "the wait is over");
}

#[tokio::test]
async fn a_pause_the_person_made_still_needs_his_resume() {
    let rig = rig();
    let a = holding_slot_one(&rig).await;
    let b = rig.start().await;
    rig.fleet.pause_session(pause(&a)).await.expect("paused by him");
    let set = Arc::clone(&rig.fleet).wait_on_job(None, wait_on(&a, &b)).await.expect("set");
    assert_eq!(standing(&set), Some(LiveWaitStanding::PausedByYou));

    close(&rig, &b).await;

    eventually(|| async { row_of(&rig, &a).await.live_wait.is_none() }).await;
    assert!(paused(&row_of(&rig, &a).await), "his pause stays");
}

#[tokio::test]
async fn his_resume_drops_the_wait() {
    let rig = rig();
    let (a, _b) = paused_by_its_wait(&rig).await;

    let resumed = Arc::clone(&rig.fleet).resume_session(resume(&a)).await.expect("resumed");

    assert!(!paused(&resumed));
    assert_eq!(resumed.live_wait, None, "the Job runs on, waiting on nothing");
}

#[tokio::test]
async fn clearing_resumes_a_job_its_wait_paused() {
    let rig = rig();
    let (a, _b) = paused_by_its_wait(&rig).await;

    let cleared = Arc::clone(&rig.fleet).clear_wait(None, ClearWait { session_id: Some(a.clone()) }).await.expect("cleared");

    assert!(!paused(&cleared));
    assert_eq!(cleared.live_wait, None);
}

#[tokio::test]
async fn a_wait_that_closes_a_loop_is_refused() {
    let rig = rig();
    let (a, b, c) = (rig.start().await, rig.start().await, rig.start().await);
    Arc::clone(&rig.fleet).wait_on_job(None, wait_on(&a, &b)).await.expect("a waits on b");
    Arc::clone(&rig.fleet).wait_on_job(None, wait_on(&b, &c)).await.expect("b waits on c");

    let refused = Arc::clone(&rig.fleet).wait_on_job(None, wait_on(&c, &a)).await.expect_err("c, a, b, c is a loop");

    assert_eq!(code(refused), "fleet.wait_loop");
    assert_eq!(row_of(&rig, &c).await.live_wait, None, "nothing changes");
}

#[tokio::test]
async fn a_wait_is_refused_while_a_walk_of_the_job_is_open() {
    let rig = rig();
    let (a, b) = (rig.start().await, rig.start().await);
    rig.fleet.show_window(None, walk(&a)).await.expect("shown");

    let refused = Arc::clone(&rig.fleet).wait_on_job(None, wait_on(&a, &b)).await.expect_err("walked");

    assert_eq!(code(refused), "fleet.wait_walked");
}

#[tokio::test]
async fn a_walk_opened_later_holds_the_pause_until_it_ends() {
    let rig = rig();
    let a = holding_slot_one(&rig).await;
    let b = rig.start().await;
    Arc::clone(&rig.fleet).wait_on_job(None, wait_on(&a, &b)).await.expect("set");
    rig.fleet.show_window(None, walk(&a)).await.expect("shown");

    turn_ends(&rig, "look at this").await;
    eventually(|| async { standing(&row_of(&rig, &a).await) == Some(LiveWaitStanding::HeldForWalk) }).await;
    assert!(!paused(&row_of(&rig, &a).await), "held for the walk");

    rig.fleet.walk_ended(a.as_str(), "http://localhost:5173/walk").await;
    rig.send(&a, "carry on").await;
    rig.stand_in.init(1);
    rig.stand_in.finishes(1, "carried on");
    eventually(|| async { paused(&row_of(&rig, &a).await) }).await;
}

#[tokio::test]
async fn a_wait_on_a_job_that_has_ended_is_refused() {
    let rig = rig();
    let (a, b) = (rig.start().await, rig.start().await);
    close(&rig, &b).await;

    let refused = Arc::clone(&rig.fleet).wait_on_job(None, wait_on(&a, &b)).await.expect_err("over");

    assert_eq!(code(refused), "fleet.wait_over");
}

#[tokio::test]
async fn a_job_cannot_wait_on_itself() {
    let rig = rig();
    let a = rig.start().await;

    let refused = Arc::clone(&rig.fleet).wait_on_job(None, wait_on(&a, &a)).await.expect_err("itself");

    assert_eq!(code(refused), "fleet.wait_on_itself");
}
