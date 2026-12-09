use std::os::unix::fs::PermissionsExt;

use adapter_traits::DroneEvent;
use adapters::HostedHarness;
use api::HostedSessions;
use fleet::test_support::tmp::TempDir;
use fleet_support::session_host::whole;
use ipc::{SessionMode, StartSession};

use super::*;

const OBSERVED: &str = "fixture-observed-model";

async fn write_on(rig: &Rig, harness: HostedHarness, selected: Option<&str>) -> String {
    let id = rig.fleet.start_session(StartSession {
        harness: Some(harness.name().into()),
        model: selected.map(str::to_string),
        manifest_id: rig.manifest.clone(),
        mode: Some(SessionMode::Plan),
        title: None,
        project: None,
        effort: None,
        root: None,
        fork: None,
        request: None,
        after: None,
        held: false,
        project_rows: Vec::new(),
        on_your_words: None,
        workflow: None,
    }).await.expect("started").id;
    rig.send(&id, "do the thing").await;
    rig.stand_in.says(0, vec![DroneEvent::Started {
        autonomous: None,
        session: String::new(),
        model: OBSERVED.into(),
        mcp_servers: 1,
        harness: whole(),
    }]);
    rig.stand_in.finishes(0, "done");
    eventually(|| async { rig.turn(&id).await == ipc::SessionTurn::Idle }).await;
    assert_eq!(
        rig.fleet.store().lock().await.effective_session_model(id.as_str(), harness.ledger()).unwrap().as_deref(),
        Some(OBSERVED),
    );
    let writing = {
        let (fleet, id) = (Arc::clone(&rig.fleet), id.as_str().to_string());
        tokio::spawn(async move { fleet.write_session_retro(id).await })
    };
    eventually(|| async { sent(rig, &id, RETRO_ASKED) }).await;
    rig.stand_in.finishes(0, "nothing");
    writing.await.expect("ran").expect("written").model.expect("model recorded")
}

#[tokio::test]
async fn agent_cli_retro_uses_the_model_reported_by_the_job() {
    let (rig, judge) = rig_answering(r#"{"items":[],"worked":[]}"#);
    assert_eq!(write_on(&rig, HostedHarness::AgentCli, None).await, OBSERVED);
    assert_eq!(judge.models().last().map(String::as_str), Some(OBSERVED));
}

#[tokio::test]
async fn codex_retro_uses_the_codex_binary_and_the_reported_model() {
    let (rig, judge) = rig_answering(r#"{"items":[],"worked":[]}"#);
    let bin = TempDir::new();
    let codex = bin.path().join("codex");
    std::fs::write(&codex, r##"#!/bin/sh
[ "$1" = exec ] || exit 2
[ "$2" = --json ] || exit 3
[ "$6" = --model ] && [ "$7" = fixture-observed-model ] || exit 4
/usr/bin/grep 'What it worked with' >/dev/null || exit 5
printf '%s\n' '{"type":"item.completed","item":{"type":"agent_message","text":"{\"items\":[],\"worked\":[]}"}}'
printf '%s\n' '{"type":"turn.completed"}'
"##).expect("write fake Codex");
    std::fs::set_permissions(&codex, std::fs::Permissions::from_mode(0o755)).expect("make fixture executable");
    rig.fleet.hosts().processes().codex_installed_at(codex.display().to_string());

    assert_eq!(write_on(&rig, HostedHarness::Codex, Some("fixture-original-model")).await, OBSERVED);
    assert!(judge.asked().iter().all(|prompt| !prompt.contains("What it worked with")));
}
