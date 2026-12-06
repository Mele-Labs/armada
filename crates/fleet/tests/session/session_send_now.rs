//! The claim: **Send now cuts a running turn off with the agent's interrupt line**, so the message he
//! wrote behind it is the next turn, and the process is left running. With no turn running it writes
//! nothing. A stand-in process, as `session_host` has: the lines Fleet wrote are what is read.

use std::sync::atomic::Ordering;

use api::HostedSessions;
use ipc::{SendNow, SessionId, SessionRow, SessionTurn};

use fleet_support::session_host::{eventually, Rig};
use fleet_support::session_plan::{read, running};

const INTERRUPT: &str = r#""request":{"subtype":"interrupt"}"#;

/// The process said its turn started. `Working` alone is set when the line is written, before then,
/// and words written before the turn begins are a plain next turn, with no turn to cut off.
async fn begun(rig: &Rig, id: &SessionId) {
    eventually(|| async { read(rig, id).await.turn_since.is_some() }).await;
}

fn interrupts(rig: &Rig) -> usize {
    rig.stand_in.process(0).sent.lock().unwrap().iter().filter(|line| line.contains(INTERRUPT)).count()
}

async fn queued(rig: &Rig, id: &SessionId, text: &str) -> Option<bool> {
    rig.rows(id).await.into_iter().find_map(|row| match row {
        SessionRow::Message { text: said, queued, .. } if said == text => Some(queued),
        _ => None,
    })
}

async fn send_now(rig: &Rig, id: &SessionId) {
    rig.fleet.send_now(SendNow { session_id: id.clone() }).await.expect("answered");
}

#[tokio::test]
async fn send_now_interrupts_the_turn_his_message_is_queued_behind_and_keeps_the_process() {
    let rig = fleet_support::session_host::rig_placing(None);
    let id = running(&rig).await;
    begun(&rig, &id).await;

    rig.send(&id, "use the other branch").await;
    assert_eq!(queued(&rig, &id, "use the other branch").await, Some(true), "written behind the running turn");
    assert_eq!(interrupts(&rig), 0);

    send_now(&rig, &id).await;
    let sent = rig.stand_in.process(0).sent.lock().unwrap().clone();
    let message = sent.iter().position(|line| line.contains("use the other branch")).expect("his message was written");
    let interrupt = sent.iter().position(|line| line.contains(INTERRUPT)).expect("the interrupt was written");
    assert!(message < interrupt, "his words wait on the input, and the interrupt frees the turn for them");
    assert_eq!(interrupts(&rig), 1);
    assert!(!rig.stand_in.process(0).ended.load(Ordering::SeqCst), "an interrupt, not a stop");
    send_now(&rig, &id).await;
    assert_eq!(interrupts(&rig), 1, "a second press before the turn ends would cut off the turn his message starts");

    // The cut-off turn ends as any turn ends, and his message is the next one.
    rig.stand_in.finishes(0, "Stopped there.");
    eventually(|| async { queued(&rig, &id, "use the other branch").await == Some(false) }).await;
    assert!(matches!(rig.turn(&id).await, SessionTurn::Working { .. }), "his message is the turn after");
}

#[tokio::test]
async fn send_now_with_no_turn_running_writes_no_interrupt() {
    let rig = fleet_support::session_host::rig_placing(None);
    let id = running(&rig).await;
    rig.stand_in.finishes(0, "Planned.");
    eventually(|| async { rig.turn(&id).await == SessionTurn::Idle }).await;

    send_now(&rig, &id).await;
    assert_eq!(interrupts(&rig), 0, "nothing is queued, so the send was a plain send");
    assert_eq!(rig.turn(&id).await, SessionTurn::Idle);
}

#[tokio::test]
async fn send_now_with_a_turn_running_and_nothing_of_his_queued_writes_no_interrupt() {
    let rig = fleet_support::session_host::rig_placing(None);
    let id = running(&rig).await;
    begun(&rig, &id).await;

    send_now(&rig, &id).await;
    assert_eq!(interrupts(&rig), 0, "Send now is for his queued words, never a stop of its own");
}
