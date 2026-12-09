//! The harness a hosted Job runs on, picked per Job as its model is: a start naming one runs on
//! it, one this machine has not installed is refused, and a tune to another starts the Job afresh
//! on it with what it had come to. **A stand-in process, as `session_host` has.**

use std::sync::atomic::Ordering;
use std::sync::Arc;

use adapters::HostedHarness;
use api::{HostedSessions, Refusal};
use ipc::{ModelsRead, SessionId, SessionMode, SessionTurn, StartSession, TuneSession};

use fleet_support::session_host::{eventually, rig, Rig};

fn start_on(rig: &Rig, harness: Option<&str>) -> StartSession {
    StartSession {
        harness: harness.map(str::to_string),
        project: None,
        manifest_id: rig.manifest.clone(),
        title: None,
        model: None,
        effort: None,
        // A Job in Plan mode writes nothing, so a harness leased before its start needs no free slot.
        mode: Some(SessionMode::Plan),
        root: None,
        fork: None,
        request: None,
        after: None,
        held: false,
        project_rows: Vec::new(),
        on_your_words: None,
        workflow: None,
    }
}

async fn started_on(rig: &Rig, harness: Option<&str>) -> SessionId {
    rig.fleet.start_session(start_on(rig, harness)).await.expect("started").id
}

fn code_of(refused: Refusal) -> String {
    match refused {
        Refusal::Unacceptable(error) => error.code.to_string(),
        other => panic!("refused as unacceptable, not {other:?}"),
    }
}

#[tokio::test]
async fn a_job_runs_on_the_harness_it_names_and_one_naming_none_on_the_machines_own() {
    let rig = rig();
    rig.stand_in.every_harness.store(true, Ordering::SeqCst);
    let picked = started_on(&rig, Some(HostedHarness::Codex.name())).await;
    let plain = started_on(&rig, None).await;

    rig.send(&picked, "hello").await;
    eventually(|| async { rig.stand_in.starts().len() == 1 }).await;
    rig.send(&plain, "hello").await;
    eventually(|| async { rig.stand_in.starts().len() == 2 }).await;

    let starts = rig.stand_in.starts();
    assert_eq!(starts[0].harness, HostedHarness::Codex);
    assert_eq!(starts[1].harness, HostedHarness::AgentCli);
    let facts = Arc::clone(&rig.fleet).get_session(picked.clone()).await.unwrap().session.hosted.expect("hosted");
    assert_eq!(facts.harness.as_deref(), Some(HostedHarness::Codex.name()), "the row says what was picked");
    let ledger = rig.fleet.store().lock().await.session(picked.as_str()).unwrap().expect("kept").harness;
    assert_eq!(ledger, HostedHarness::Codex.ledger());
}

#[tokio::test]
async fn a_harness_not_installed_or_not_known_is_refused_and_nothing_is_made() {
    let rig = rig();
    let refused = rig.fleet.start_session(start_on(&rig, Some(HostedHarness::Codex.name()))).await.expect_err("refused");
    assert_eq!(code_of(refused), "fleet.session_harness_not_installed");
    let refused = rig.fleet.start_session(start_on(&rig, Some("No such CLI"))).await.expect_err("refused");
    assert_eq!(code_of(refused), "fleet.session_harness_unknown");
    assert!(rig.fleet.store().lock().await.hostings().unwrap().is_empty(), "no Job was made");

    // A tune to one not installed leaves the Job where it was.
    let id = started_on(&rig, None).await;
    let tuned = TuneSession { harness: Some(HostedHarness::Codex.name().into()), session_id: id.clone(), model: None, effort: None, mode: SessionMode::Plan };
    assert_eq!(code_of(rig.fleet.tune_session(tuned).await.expect_err("refused")), "fleet.session_harness_not_installed");
}

#[tokio::test]
async fn a_job_moved_to_another_harness_starts_afresh_on_it_with_what_it_had_come_to() {
    let rig = rig();
    rig.stand_in.every_harness.store(true, Ordering::SeqCst);
    let id = started_on(&rig, None).await;
    rig.send(&id, "hello").await;
    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "the plan is written");
    eventually(|| async { rig.turn(&id).await == SessionTurn::Idle }).await;

    let tuned = TuneSession { harness: Some(HostedHarness::Codex.name().into()), session_id: id.clone(), model: None, effort: None, mode: SessionMode::Plan };
    rig.fleet.tune_session(tuned).await.expect("tuned");
    assert!(rig.stand_in.process(0).ended.load(Ordering::SeqCst), "the old harness's process is ended");

    rig.send(&id, "again").await;
    eventually(|| async { rig.stand_in.starts().len() == 2 }).await;
    let second = rig.stand_in.starts()[1].clone();
    assert_eq!(second.harness, HostedHarness::Codex);
    assert!(!second.resuming, "neither harness resumes the other's conversation");
    let note = second.note.unwrap_or_default();
    assert!(note.contains(HostedHarness::AgentCli.name()), "the note says where it ran: {note}");
    assert!(note.contains("the plan is written"), "the note hands on what it had come to: {note}");
    let ledger = rig.fleet.store().lock().await.session(id.as_str()).unwrap().expect("kept").harness;
    assert_eq!(ledger, HostedHarness::Codex.ledger(), "the ledger says what it runs on now");
}

#[tokio::test]
async fn each_harness_is_offered_with_its_models_and_whether_it_is_installed() {
    let rig = rig();
    let runs_on = rig.fleet.models_now().runs_on;
    assert_eq!(runs_on.len(), 2);
    let (own, other) = (&runs_on[0], &runs_on[1]);
    assert_eq!(own.name, HostedHarness::AgentCli.name());
    assert!(own.installed && own.default);
    assert!(!own.models.is_empty(), "the agent CLI's models are the Models page's rows");
    assert_eq!(other.name, HostedHarness::Codex.name());
    assert!(!other.installed && !other.default);
    let names: Vec<&str> = other.models.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, adapters::CODEX_MODELS, "the built-in names, where it could not be asked");
    assert!(matches!(&other.read, ModelsRead::NotRead { why } if !why.is_empty()));
}

/// What Codex's opening line holds: Fleet's door, and neither the agent CLI's mod nor its task tools.
fn codex_init(door_connected: bool) -> Vec<adapter_traits::DroneEvent> {
    let reading = adapter_traits::HarnessReading { name: String::from("stand-in"), door_connected, ..Default::default() };
    vec![adapter_traits::DroneEvent::Started { autonomous: None, session: String::new(), model: String::from("codex"), mcp_servers: 1, harness: reading }]
}

#[tokio::test]
async fn a_codex_job_is_checked_for_fleets_door_and_not_the_agent_clis_mod_or_task_tools() {
    let rig = rig();
    rig.stand_in.every_harness.store(true, Ordering::SeqCst);
    let id = started_on(&rig, Some(HostedHarness::Codex.name())).await;
    rig.send(&id, "hello").await;
    eventually(|| async { rig.stand_in.starts().len() == 1 }).await;

    rig.stand_in.says(0, codex_init(true));
    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    let marked = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session.tools_missing;
    assert_eq!(marked, None, "no mod and no task tools is how Codex comes up");
}

#[tokio::test]
async fn a_codex_job_whose_door_did_not_connect_is_marked_for_the_door_alone() {
    let rig = rig();
    rig.stand_in.every_harness.store(true, Ordering::SeqCst);
    let id = started_on(&rig, Some(HostedHarness::Codex.name())).await;
    rig.send(&id, "hello").await;
    eventually(|| async { rig.stand_in.starts().len() == 1 }).await;

    // Mended once, as any Job's door is, and the replacement lacks it too.
    rig.stand_in.says(0, codex_init(false));
    eventually(|| async { rig.stand_in.starts().len() == 2 }).await;
    rig.stand_in.says(1, codex_init(false));

    eventually(|| async { Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session.tools_missing.is_some() }).await;
    let marked = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session.tools_missing.expect("marked");
    assert_eq!(marked.missing, vec![ipc::ToolMissing::Door]);
}

#[tokio::test]
async fn a_codex_jobs_mark_names_codex_and_its_own_update_command_not_the_agent_clis() {
    let rig = rig();
    rig.stand_in.every_harness.store(true, Ordering::SeqCst);
    let id = started_on(&rig, Some(HostedHarness::Codex.name())).await;
    rig.send(&id, "hello").await;
    eventually(|| async { rig.stand_in.starts().len() == 1 }).await;

    // The reading is the agent CLI's shape, as Codex's opening line is rendered into it.
    let said_as_the_agent_cli = |door_connected| {
        let mut said = codex_init(door_connected);
        if let adapter_traits::DroneEvent::Started { harness, .. } = &mut said[0] {
            harness.name = String::from("Claude Code");
            harness.update = String::from("claude update");
        }
        said
    };
    rig.stand_in.says(0, said_as_the_agent_cli(false));
    eventually(|| async { rig.stand_in.starts().len() == 2 }).await;
    rig.stand_in.says(1, said_as_the_agent_cli(false));

    eventually(|| async { Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session.tools_missing.is_some() }).await;
    let marked = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session.tools_missing.expect("marked");
    assert_eq!(marked.harness, "Codex");
    assert_eq!(marked.update, "brew upgrade --cask codex");
}

#[tokio::test]
async fn a_codex_job_naming_no_model_is_not_kept_as_started_on_the_session_model() {
    let rig = rig();
    rig.stand_in.every_harness.store(true, Ordering::SeqCst);
    let codex = started_on(&rig, Some(HostedHarness::Codex.name())).await;
    let agent = started_on(&rig, None).await;
    rig.send(&codex, "hello").await;
    rig.send(&agent, "hello").await;
    eventually(|| async { rig.stand_in.starts().len() == 2 }).await;

    let kept = |id: &SessionId| {
        let id = id.as_str().to_string();
        let fleet = Arc::clone(&rig.fleet);
        async move { fleet.store().lock().await.session_started(&id).unwrap() }
    };
    eventually(|| async { kept(&agent).await.is_some() && kept(&codex).await.is_some() }).await;
    assert_eq!(kept(&codex).await.expect("kept").model, None, "Codex ran on its own default");
    assert_eq!(kept(&agent).await.expect("kept").model, Some(rig.fleet.session_model()), "the agent CLI ran on the Session model");
}

/// 7 Dec 2026 (armada-lvmn): a Codex Job was leased slot-5 before its first start, and its ledger row named no slot
/// after: the mark that it had run was written over the row read before the lease, so the lease was lost from it.
#[tokio::test]
async fn a_codex_job_leased_before_its_first_start_keeps_the_slot_on_its_row() {
    let rig = rig();
    rig.stand_in.every_harness.store(true, Ordering::SeqCst);
    let start = StartSession { mode: Some(SessionMode::Auto), ..start_on(&rig, Some(HostedHarness::Codex.name())) };
    let id = rig.fleet.start_session(start).await.expect("started").id;

    rig.send(&id, "hello").await;
    eventually(|| async { rig.stand_in.starts().len() == 1 }).await;
    assert_eq!(rig.stand_in.starts()[0].directory, adapter_traits::slot_path(&rig.root, 1), "it starts in its slot");
    eventually(|| async { rig.fleet.store().lock().await.hosting(id.as_str()).unwrap().expect("hosted").ran }).await;

    let hosting = rig.fleet.store().lock().await.hosting(id.as_str()).unwrap().expect("hosted");
    assert_eq!(hosting.lease_slot, Some(1), "the slot it was leased stays on its row once it has run");
}
