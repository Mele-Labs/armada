//! A lead, a sub project's orchestrator, never lands, so it holds no slot: its commands, its own pages and its waking
//! take none, and a write into the code still does. `docs/concepts/feature-catalog.md`, *Leads*.

use ipc::{GateAnswer, SessionId, SessionMode, SessionTurn, TuneSession};

use fleet_support::session_gate::Quoted;
use api::HostedSessions;
use fleet_support::session_host::{denied, eventually, rig_placing, Rig};

async fn run(rig: &Rig, id: &SessionId, command: &str) -> GateAnswer {
    let encoded = ipc::encode(&Quoted { command }).expect("a line");
    rig.gate_in(&rig.root, id, "Bash", &encoded).await
}

async fn write(rig: &Rig, id: &SessionId, path: &str) -> GateAnswer {
    rig.gate_in(&rig.root, id, "Write", &format!(r#"{{"file_path":"{path}"}}"#)).await
}

/// `id` made the orchestrator of an open sub project, as `start_sub_project` keeps one.
async fn leading(rig: &Rig, id: &SessionId) {
    let sub = store::KeptSubProject {
        id: "sub-checkout".to_string(),
        project: "shop".to_string(),
        name: "Checkout".to_string(),
        goal: "A buyer pays in one step".to_string(),
        jobs: Vec::new(),
        features: Vec::new(),
        orchestrator: Some(id.as_str().to_string()),
        started_at: "2026-12-03T10:00:00Z".to_string(),
        not_yet_at: None,
        ended_at: None,
        release: None,
    };
    rig.fleet.store().lock().await.put_sub_project(&sub).expect("kept");
}

async fn slot_of(rig: &Rig, id: &SessionId) -> Option<u32> {
    rig.fleet.store().lock().await.hosting(id.as_str()).unwrap().expect("hosted").lease_slot
}

#[tokio::test]
async fn a_lead_runs_commands_and_writes_its_own_pages_without_a_slot() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.send(&id, "plan the checkout").await;
    rig.stand_in.init(0);
    leading(&rig, &id).await;

    assert!(!denied(&run(&rig, &id, "bd create --title x").await), "bd runs");
    let page = format!("{}/.armada/documents/checkout-plan.html", rig.root);
    assert!(!denied(&write(&rig, &id, &page).await), "its own page is written in place");
    assert_eq!(slot_of(&rig, &id).await, None, "nothing leased");
}

#[tokio::test]
async fn a_lead_still_takes_a_slot_to_write_code_and_a_job_that_leads_nothing_takes_one_for_its_page() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.send(&id, "plan the checkout").await;
    rig.stand_in.init(0);
    leading(&rig, &id).await;
    assert!(denied(&write(&rig, &id, &format!("{}/src/lib.rs", rig.root)).await), "code goes through a slot");

    let plain = rig_placing(None);
    let other = plain.start().await;
    plain.send(&other, "write a page").await;
    plain.stand_in.init(0);
    let page = format!("{}/.armada/documents/notes.html", plain.root);
    assert!(denied(&write(&plain, &other, &page).await), "a Job that carries code leases for its page as before");
}

/// A plain Job resumed with no slot is leased one before its process starts
/// (`session_host::a_session_resumed_with_no_slot_is_leased_one_before_its_process_starts`); a lead is not.
#[tokio::test]
async fn a_lead_that_wakes_is_not_leased_a_slot() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.send(&id, "plan the checkout").await;
    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "ready");
    eventually(|| async { rig.turn(&id).await == SessionTurn::Idle }).await;
    rig.fleet
        .tune_session(TuneSession { harness: None, session_id: id.clone(), model: None, effort: None, mode: SessionMode::Auto })
        .await
        .unwrap();
    leading(&rig, &id).await;

    rig.send(&id, "a Job of yours merged").await;
    eventually(|| async { rig.stand_in.starts().len() == 2 }).await;
    let resumed = &rig.stand_in.starts()[1];
    assert!(resumed.resuming);
    assert_ne!(resumed.directory, adapter_traits::slot_path(&rig.root, 1), "a lead wakes where it stands");
    assert_eq!(slot_of(&rig, &id).await, None, "nothing leased");
}
