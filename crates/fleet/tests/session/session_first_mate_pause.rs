//! A project's first mate pausing and resuming a Job: **its pause lands where the Job's turn ends, and its Resume lifts
//! only a pause it made**. A pause the person made needs his Resume. `fleet::session_host::first_mate_pausing`.

use std::sync::Arc;

use api::{Caller, HostedSessions, Sessions};
use ipc::{SessionId, SessionRecord};

use crate::session_pause::{holding_slot_one, pause, resume};
use fleet_support::peer::Placing;
use fleet_support::project_session::{live, project_started};
use fleet_support::session_host::{eventually, rig_placing, Rig};

/// A rig that places callers, a Job from [`holding_slot_one`] mid-turn as process 0, and a project's first mate as
/// process 1 with a caller on its connection.
async fn a_job_and_its_first_mate() -> (Rig, SessionId, Caller) {
    let peers = Placing::nothing();
    let rig = rig_placing(Some(Arc::clone(&peers)));
    let job = holding_slot_one(&rig).await;
    project_started(&rig, "Home").await;
    let mate = live(&rig).await.expect("the first mate");
    eventually(|| async { rig.stand_in.process_of(&mate).is_some() }).await;
    let pid = rig.fleet.hosts().of(&mate).state().process.as_ref().and_then(|process| process.pid()).expect("a running process");
    let (from, relay) = (52_300_u16, 92_300_u32);
    peers.holding(relay, from, rig.fleet.host().port);
    peers.started(pid, relay);
    (rig, job, Caller::at(format!("127.0.0.1:{from}").parse().expect("an address")))
}

/// The Job's turn ends: its held edit moves it into the slot as process 2, whose turn then finishes.
async fn turn_ends(rig: &Rig) {
    rig.stand_in.finishes(0, "moving into the slot");
    eventually(|| async { rig.stand_in.starts().len() == 3 }).await;
    rig.stand_in.init(2);
    rig.stand_in.finishes(2, "done for now");
}

async fn row_of(rig: &Rig, id: &SessionId) -> SessionRecord {
    Arc::clone(&rig.fleet).get_session(id.clone()).await.expect("a session").session
}

fn paused(record: &SessionRecord) -> bool {
    record.hosted.as_ref().expect("hosted").paused.is_some()
}

fn code(refusal: api::Refusal) -> String {
    match refusal {
        api::Refusal::IllegalMove(why) | api::Refusal::Unacceptable(why) => why.code,
        other => panic!("not a refusal with a code: {other:?}"),
    }
}

#[tokio::test]
async fn the_first_mates_pause_lands_where_the_turn_ends_and_its_resume_lifts_it() {
    let (rig, job, caller) = a_job_and_its_first_mate().await;

    let asked = api::asked_by(Some(caller), rig.fleet.pause_session(pause(&job))).await.expect("asked");
    assert!(!paused(&asked), "the turn runs on");
    let kept = rig.fleet.store().lock().await.first_mate_pause(job.as_str()).expect("read").expect("kept as the first mate's");
    assert!(kept.paused_at.is_none(), "not made yet: {kept:?}");

    turn_ends(&rig).await;
    eventually(|| async { paused(&row_of(&rig, &job).await) }).await;
    let made = rig.fleet.store().lock().await.first_mate_pause(job.as_str()).expect("read").expect("still its own");
    assert!(made.paused_at.is_some(), "marked with the pause it made: {made:?}");

    api::asked_by(Some(caller), Arc::clone(&rig.fleet).resume_session(resume(&job))).await.expect("its own pause lifted");
    assert!(rig.fleet.store().lock().await.first_mate_pause(job.as_str()).expect("read").is_none(), "its mark goes with the Resume");
}

#[tokio::test]
async fn a_pause_still_waiting_for_the_turn_is_called_off_by_its_resume() {
    let (rig, job, caller) = a_job_and_its_first_mate().await;
    api::asked_by(Some(caller), rig.fleet.pause_session(pause(&job))).await.expect("asked");

    let resumed = api::asked_by(Some(caller), Arc::clone(&rig.fleet).resume_session(resume(&job))).await.expect("called off");
    assert!(!paused(&resumed));
    assert!(rig.fleet.store().lock().await.first_mate_pause(job.as_str()).expect("read").is_none());

    turn_ends(&rig).await;
    eventually(|| async { rig.turn(&job).await == ipc::SessionTurn::Idle }).await;
    assert!(!paused(&row_of(&rig, &job).await), "nothing lands at the turn's end");
}

/// **A pause he made needs his Resume**, whatever the first mate asks.
#[tokio::test]
async fn the_first_mate_cannot_lift_a_pause_the_person_made() {
    let (rig, job, caller) = a_job_and_its_first_mate().await;
    rig.fleet.pause_session(pause(&job)).await.expect("his pause");

    let refused = api::asked_by(Some(caller), Arc::clone(&rig.fleet).resume_session(resume(&job))).await.expect_err("his to lift");
    assert_eq!(code(refused), "fleet.not_the_first_mates_pause");
    assert!(paused(&row_of(&rig, &job).await), "still paused");

    Arc::clone(&rig.fleet).resume_session(resume(&job)).await.expect("his Resume lifts it");
}
