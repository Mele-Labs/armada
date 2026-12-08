//! A hosted session giving back what it is finished with in one call: the slots the pool holds for
//! it, and nothing of anyone else's. `docs/concepts/session.md`.

use std::sync::Arc;

use api::{HostedSessions, Sessions, Settings};
use ipc::{FinishUp, SaveSettings, SessionId, SettingValue};
use store::{AttachmentState, Holder, KeptAttachment};

use fleet_support::session_host::rig_placing;

const OTHERS: &str = "0b0b0b0b-0000-0000-0000-000000000000";

fn finish(id: &SessionId) -> FinishUp {
    FinishUp { session_id: Some(id.clone()) }
}

#[tokio::test]
async fn every_slot_held_for_the_session_is_released_and_nobody_elses() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.fleet.fake_vcs().hold_slot(&rig.root, 2, id.as_str());
    rig.fleet.fake_vcs().hold_slot(&rig.root, 3, OTHERS);
    rig.fleet.fake_vcs().hold_slot(&rig.root, 4, id.as_str());

    let done = rig.fleet.finish_up(None, finish(&id)).await.unwrap();

    assert_eq!(done.released, vec![2, 4]);
    assert!(done.kept.is_empty(), "{:?}", done.kept);
    let held = rig.fleet.fake_vcs().slot_holders(&rig.root);
    assert_eq!(held[1], None);
    assert_eq!(held[2].as_deref(), Some(OTHERS));
    assert_eq!(held[3], None);
}

/// A release trims the slot's build folders to the age and size settings.json holds now, not to
/// what ships (armada-i5fa).
#[tokio::test]
async fn a_released_slot_is_trimmed_as_the_settings_say_now() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.fleet.fake_vcs().hold_slot(&rig.root, 2, id.as_str());
    let changes = std::collections::BTreeMap::from([
        ("limits.slotBuildTrimAfterDays".to_string(), Some(SettingValue::Integer(3))),
        ("limits.slotBuildCeilingGib".to_string(), Some(SettingValue::Integer(50))),
    ]);
    rig.fleet.save_settings(SaveSettings { changes }).await.expect("saved");

    let done = rig.fleet.finish_up(None, finish(&id)).await.unwrap();

    assert_eq!(done.released, vec![2]);
    let trim = adapter_traits::SlotTrim {
        older_than: std::time::Duration::from_secs(3 * 24 * 60 * 60),
        ceiling_bytes: 50 * 1024 * 1024 * 1024,
    };
    assert_eq!(rig.fleet.fake_vcs().release_trims(), vec![Some(trim)]);
}

#[tokio::test]
async fn a_slot_the_pool_refuses_stays_held_and_is_named() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.fleet.fake_vcs().hold_slot(&rig.root, 2, id.as_str());
    rig.fleet.fake_vcs().keep_next_release("2 files are uncommitted");

    let done = rig.fleet.finish_up(None, finish(&id)).await.unwrap();

    assert!(done.released.is_empty());
    assert_eq!(done.kept, vec!["slot 2: 2 files are uncommitted".to_string()]);
    assert_eq!(rig.fleet.fake_vcs().slot_holders(&rig.root)[1].as_deref(), Some(id.as_str()));
}

#[tokio::test]
async fn a_session_with_nothing_held_has_nothing_to_give_back() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let done = rig.fleet.finish_up(None, finish(&id)).await.unwrap();
    assert_eq!(done, ipc::FinishedUp::default());
}

#[tokio::test]
async fn an_ended_session_and_a_call_that_places_none_are_refused() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    assert!(rig.fleet.finish_up(None, FinishUp { session_id: None }).await.is_err());
    Arc::clone(&rig.fleet)
        .close_session(ipc::CloseSession { session_id: id.clone() })
        .await
        .unwrap();
    assert!(rig.fleet.finish_up(None, finish(&id)).await.is_err());
}

/// A pull request's branch the session cut in its slot and switched off before the merge: no slot
/// is on it and it is not the one leased, but the ledger's pull request names it (#2343).
#[tokio::test]
async fn the_branch_of_a_pull_request_the_session_held_is_deleted_though_no_slot_is_on_it() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let at = rig.fleet.now().as_str().to_string();
    let manifest = rig.fleet.repositories().first().unwrap().manifest().id().as_str().to_string();
    let row = KeptAttachment {
        holder: Holder::session(id.as_str()),
        kind: "pr".into(),
        manifest_id: manifest,
        target: "2343".into(),
        state: AttachmentState::Spent,
        detail: [(String::from("branch"), String::from("bridge/session-id-links"))].into(),
        since: at.clone(),
        changed_at: at,
    };
    rig.fleet.store().lock().await.attach(&row, false).unwrap();

    let done = rig.fleet.finish_up(None, finish(&id)).await.unwrap();

    assert_eq!(done.deleted_branches, vec![String::from("bridge/session-id-links")]);
    assert!(rig.fleet.fake_vcs().deleted_branches().contains(&String::from("bridge/session-id-links")));
}

#[tokio::test]
async fn a_released_slot_with_a_branch_leaves_a_release_row_in_the_thread() {
    let (rig, id) = fleet_support::session_gate::in_its_slot(&fleet_support::peer::Placing::nothing()).await;

    rig.fleet.finish_up(None, finish(&id)).await.unwrap();

    assert!(rig
        .rows(&id)
        .await
        .iter()
        .any(|row| matches!(row, ipc::SessionRow::Release { slot: 1, .. })));
}

/// One `all_done` does what `finish_up` does, then ends: the slot and the merged branch are given back
/// and the done is stamped, with no `finish_up` before it.
#[tokio::test]
async fn all_done_gives_back_a_merged_slot_and_its_branch_and_ends_in_one_call() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.fleet.fake_vcs().hold_slot(&rig.root, 2, id.as_str());
    let at = rig.fleet.now().as_str().to_string();
    let manifest = rig.fleet.repositories().first().unwrap().manifest().id().as_str().to_string();
    let row = KeptAttachment {
        holder: Holder::session(id.as_str()),
        kind: "pr".into(),
        manifest_id: manifest,
        target: "2343".into(),
        state: AttachmentState::Spent,
        detail: [(String::from("branch"), String::from("bridge/session-id-links"))].into(),
        since: at.clone(),
        changed_at: at,
    };
    rig.fleet.store().lock().await.attach(&row, false).unwrap();

    let record = rig.fleet.all_done(None, ipc::AllDone { session_id: Some(id.clone()), summary: None, sign_off: None }).await.unwrap();

    assert!(record.done_since.is_some(), "done is stamped");
    assert_eq!(rig.fleet.fake_vcs().slot_holders(&rig.root)[1], None, "the slot is given back");
    assert!(rig.fleet.fake_vcs().deleted_branches().contains(&String::from("bridge/session-id-links")));
}

/// A server the session ran from its slot with a plain shell line, not `start_server`, kept its
/// port and its file watcher after `finish_up` gave the slot back, and the slot's next holder
/// inherited it (armada-2340). A process of the session's that listens on no port, as the shell
/// running the call does, is left.
#[tokio::test]
async fn a_server_the_session_ran_in_its_slot_from_a_shell_is_ended_when_the_slot_is_given_back() {
    let peers = fleet_support::peer::Placing::nothing();
    let (rig, id) = fleet_support::session_gate::in_its_slot(&peers).await;
    let slot = adapter_traits::slot_path(&rig.root, 1);
    let mut server = std::process::Command::new("python3")
        .args(["-c", "import socket, time\ns = socket.socket()\ns.bind(('127.0.0.1', 0))\ns.listen()\ntime.sleep(60)"])
        .current_dir(&slot)
        .spawn()
        .expect("python3 runs");
    let mut shell = std::process::Command::new("sleep").arg("60").current_dir(&slot).spawn().expect("a shell");
    // The agent, pid 1001 once the session holds its slot, started both.
    peers.started(1001, server.id());
    peers.started(1001, shell.id());
    let listening = server.id();
    for _ in 0..100 {
        if adapters::leasing::listening_ports().iter().any(|(pid, _)| *pid == listening) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    let done = rig.fleet.finish_up(None, finish(&id)).await.unwrap();
    assert_eq!(done.released, vec![1]);

    let mut ended = None;
    for _ in 0..100 {
        ended = server.try_wait().expect("readable");
        if ended.is_some() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let still = shell.try_wait().expect("readable");
    let _ = (server.kill(), server.wait(), shell.kill(), shell.wait());
    assert!(ended.is_some(), "the server in the given-back slot was ended");
    assert!(still.is_none(), "a process of the session's on no port is left");
}
