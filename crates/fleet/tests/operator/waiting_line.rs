//! Waiting to start is first come, first served. **Nothing orders the line now**: a drag is refused, and the route stays
//! for the first mate. `crates/ipc/operations/move_in_line.toml`.

use std::sync::Arc;

use api::HostedSessions;
use ipc::{LinePlace, MoveInLine, SessionId};

use fleet_support::session_host::Rig;
use fleet_support::session_queue::{queued_and_idle, with_slot_one_held};

/// The line for a slot, in its order.
async fn line(rig: &Rig) -> Vec<String> {
    rig.fleet.store().lock().await.slot_lines().expect("read").into_iter().map(|one| one.session_id).collect()
}

fn ids(of: &[&SessionId]) -> Vec<String> {
    of.iter().map(|one| one.as_str().to_string()).collect()
}

fn dragged(id: &SessionId, place: LinePlace) -> MoveInLine {
    MoveInLine { session_id: id.clone(), place }
}

#[tokio::test]
async fn waiting_to_start_is_first_come_first_served_and_a_drag_is_refused() {
    let (rig, _holder) = with_slot_one_held().await;
    let (first, _) = queued_and_idle(&rig, "first").await;
    let (second, _) = queued_and_idle(&rig, "second").await;

    let refused = Arc::clone(&rig.fleet).move_in_line(dragged(&second, LinePlace::Ahead { session_id: first.clone() })).await;

    let refused = refused.expect_err("no drag moves the line");
    assert!(format!("{refused:?}").contains("fleet.line_unordered"), "{refused:?}");
    assert_eq!(line(&rig).await, ids(&[&first, &second]), "in the order they came");
}
