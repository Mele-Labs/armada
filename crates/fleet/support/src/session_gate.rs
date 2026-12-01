//! The write gate's reading of a slot the session's own agent leased, and of a
//! shell line that names the main checkout. Since 23.71.
//!
//! A slot lives under the main checkout's path, so a path in it was once
//! refused as if it were the checkout. What decides now is who holds the lease
//! record beside the slot.

use std::process::Command;
use std::sync::Arc;

use api::HostedSessions;

use crate::session_host::{denied, eventually, reason, rig_fitted, rig_placing, Rig};
use crate::peer::Placing;

/// A lease record naming `pid` as its holder, as `armada worktree lease` writes
/// it: the pid and its start time together.
pub fn lease(rig: &Rig, slot: u32, pid: u32, started: &str) -> String {
    let at = adapter_traits::slot_path(&rig.root, slot);
    let directory = std::path::Path::new(&at);
    let _ = std::fs::create_dir_all(directory);
    std::fs::write(
        format!("{at}.lease"),
        format!("branch sessions/next\nholder {pid} {started}\nsince 1\n"),
    )
    .expect("a lease record");
    at
}

pub fn started(pid: u32) -> String {
    let said = Command::new("ps")
        .args(["-o", "lstart=", "-p", &pid.to_string()])
        .output()
        .expect("ps");
    String::from_utf8_lossy(&said.stdout).trim().to_string()
}

pub async fn in_its_slot(peers: &Arc<Placing>) -> (Rig, ipc::SessionId) {
    in_its_slot_fitted(peers, |_| {}).await
}

/// [`in_its_slot`] over fittings the test changes first: a Manifest that declares what the case is about.
pub async fn in_its_slot_fitted(
    peers: &Arc<Placing>,
    fit: impl FnOnce(&mut fleet::daemon::Fittings),
) -> (Rig, ipc::SessionId) {
    let rig = rig_fitted(|fittings| {
        fittings.peers = peers.clone();
        fit(fittings);
    });
    let id = rig.start().await;
    rig.send(&id, "change a file").await;
    rig.stand_in.init(0);
    let first = rig
        .gate(
            &id,
            "Edit",
            &format!(r#"{{"file_path":"{}/src/lib.rs"}}"#, rig.root),
        )
        .await;
    assert!(denied(&first));
    // The stand-in vcs writes no record; the real pool holds the slot for the
    // session by its id.
    let at = adapter_traits::slot_path(&rig.root, 1);
    std::fs::create_dir_all(&at).expect("a slot");
    std::fs::write(
        format!("{at}.lease"),
        format!("branch sessions/own\nholder job {}\nsince 1\n", id.as_str()),
    )
    .expect("a lease record");
    rig.stand_in.finishes(0, "stopping");
    eventually(|| async { rig.stand_in.starts().len() == 2 }).await;
    rig.stand_in.init(1);
    (rig, id)
}

#[derive(serde::Serialize)]
pub struct Quoted<'a> {
    pub command: &'a str,
}

pub async fn standing(rig: &Rig, id: &ipc::SessionId, kind: &str) -> Vec<String> {
    rig.fleet
        .store()
        .lock()
        .await
        .attachments_of(&store::Holder::session(id.as_str()))
        .expect("the ledger")
        .into_iter()
        .filter(|one| one.kind == kind && one.state == store::AttachmentState::Standing)
        .map(|one| one.target)
        .collect()
}

/// What the pool holds for a session, written as `armada worktree lease` writes it from a hosted
/// session's process: under the session's id, and not under any process.
pub fn leased_for(rig: &Rig, slot: u32, id: &ipc::SessionId) -> String {
    let at = adapter_traits::slot_path(&rig.root, slot);
    let _ = std::fs::create_dir_all(&at);
    std::fs::write(
        format!("{at}.lease"),
        format!("branch sessions/next\nholder job {}\nsince 1\n", id.as_str()),
    )
    .expect("a lease record");
    at
}
