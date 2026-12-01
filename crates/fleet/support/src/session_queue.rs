//! A hosted session refused a slot because the pool is full waits in a line, and
//! is leased one and moved into it when one frees: in order, with the turn that
//! was refused already over, and not if it has ended meanwhile.

use std::sync::Arc;
use std::time::Duration;

use api::HostedSessions;
use ipc::{CloseSession, SessionId, SessionTurn};

use crate::session_host::{denied, eventually, reason, rig_placing, Rig};
use fleet::session_host::queueing::keep_granting_slots;

pub const OTHERS: &str = "an agent's session";

/// A rig whose pool is full but for slot 1, with a session standing in slot 1.
pub async fn with_slot_one_held() -> (Rig, SessionId) {
    let rig = rig_placing(None);
    for n in 2..=8 {
        rig.fleet.fake_vcs().hold_slot(&rig.root, n, OTHERS);
    }
    let holder = rig.start().await;
    rig.send(&holder, "hold a slot").await;
    let first = rig.stand_in.starts().len() - 1;
    rig.stand_in.init(first);
    let held = rig.gate(&holder, "Edit", &write_to_main(&rig)).await;
    assert!(denied(&held) && reason(&held).contains("Slot 1"));
    (rig, holder)
}

pub fn write_to_main(rig: &Rig) -> String {
    format!(r#"{{"file_path":"{}/src/lib.rs"}}"#, rig.root)
}

/// A session that has written, been queued, and stopped its turn as told.
pub async fn queued_and_idle(rig: &Rig, text: &str) -> (SessionId, String) {
    let id = rig.start().await;
    rig.send(&id, text).await;
    let at = rig.stand_in.starts().len() - 1;
    rig.stand_in.init(at);
    let answer = rig.gate(&id, "Edit", &write_to_main(rig)).await;
    assert!(denied(&answer));
    rig.stand_in.finishes(at, "waiting for a slot");
    eventually(|| async { rig.turn(&id).await == SessionTurn::Idle }).await;
    (id, reason(&answer))
}

pub async fn close(rig: &Rig, id: &SessionId) {
    Arc::clone(&rig.fleet)
        .close_session(CloseSession {
            session_id: id.clone(),
        })
        .await
        .expect("closed");
}

/// The starts of `id` that resumed it, which is how a move into a slot shows.
pub fn resumes(rig: &Rig, id: &SessionId) -> Vec<fleet::session_host::Start> {
    rig.stand_in
        .starts()
        .into_iter()
        .filter(|start| start.session == id.as_str() && start.resuming)
        .collect()
}

pub fn the_keeper(rig: &Rig) -> tokio::task::JoinHandle<()> {
    keep_granting_slots(Arc::clone(&rig.fleet), Duration::from_secs(3600))
}
