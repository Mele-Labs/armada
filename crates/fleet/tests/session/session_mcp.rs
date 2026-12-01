//! A hosted job's MCP servers, read and acted on through control lines on its process's input.
//! **A stand-in process, as `session_host` has**: it records the lines Fleet wrote, and is told
//! the CLI's own answer lines, read as the real reader reads them.

use std::sync::Arc;

use adapters::McpState;

use fleet_support::session_host::{eventually, rig_placing, Rig, Standing};
use fleet::session_host::mcp_servers::{McpAct, SESSION_MCP_REFUSED, SESSION_MCP_UNREACHABLE};
use fleet::session_host::Heard;

/// What CLI 2.1.301 answered, with `{id}` for the request id and each `config` cut.
const FAILED: &str = r#"{"type":"control_response","response":{"subtype":"success","request_id":"{id}","response":{"mcpServers":[{"name":"broken","status":"failed","error":"ENOENT: no such file or directory, posix_spawn 'stdio'","config":{"type":"stdio"},"scope":"dynamic","source":"dynamic"}]}}}"#;
const CONNECTED: &str = r#"{"type":"control_response","response":{"subtype":"success","request_id":"{id}","response":{"mcpServers":[{"name":"broken","status":"connected","serverInfo":{"name":"broken","version":"0.1"},"config":{"type":"stdio"},"scope":"dynamic","source":"dynamic","tools":[{"name":"ping","annotations":{}}]}]}}}"#;
const SETTLED: &str = r#"{"type":"control_response","response":{"subtype":"success","request_id":"{id}"}}"#;
const NOBODY: &str = r#"{"type":"control_response","response":{"subtype":"error","request_id":"{id}","error":"Server not found: nobody"}}"#;

fn controls(process: &Standing) -> Vec<String> {
    let sent = process.sent.lock().unwrap();
    sent.iter().filter(|line| line.starts_with(r#"{"type":"control_request""#)).cloned().collect()
}

fn request_id(line: &str) -> String {
    let (_, after) = line.split_once(r#""request_id":""#).expect("a request id");
    after.split('"').next().unwrap_or_default().to_string()
}

/// Wait for the `nth` control line, answer it with `said`, and give back the line with its id
/// written as `{id}`.
async fn answered(rig: &Rig, nth: usize, said: &str) -> String {
    let process = rig.stand_in.process(0);
    eventually(|| async { controls(&process).len() >= nth }).await;
    let line = controls(&process)[nth - 1].clone();
    let id = request_id(&line);
    let answer = adapters::control_answer(&said.replace("{id}", &id)).expect("a control answer");
    rig.stand_in.hears(0, Heard::Answered(answer));
    line.replace(&id, "{id}")
}

fn code(refusal: api::Refusal) -> String {
    match refusal {
        api::Refusal::IllegalMove(why) | api::Refusal::Unacceptable(why) => why.code,
        other => panic!("not a refusal: {other:?}"),
    }
}

#[tokio::test]
async fn a_failed_server_reads_as_failed_and_a_reconnect_sends_mcp_reconnect_and_reads_again() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.send(&id, "hello").await;
    rig.stand_in.init(0);
    let session = id.as_str().to_string();

    let reading = tokio::spawn({
        let (fleet, session) = (Arc::clone(&rig.fleet), session.clone());
        async move { fleet.session_mcp(&session).await }
    });
    let asked = answered(&rig, 1, FAILED).await;
    assert_eq!(asked, r#"{"type":"control_request","request_id":"{id}","request":{"subtype":"mcp_status"}}"#);
    let servers = reading.await.unwrap().expect("read");
    assert_eq!(servers.len(), 1);
    assert_eq!(servers[0].name, "broken");
    assert_eq!(servers[0].state, McpState::Failed);
    assert_eq!(servers[0].error.as_deref(), Some("ENOENT: no such file or directory, posix_spawn 'stdio'"));

    let acting = tokio::spawn({
        let (fleet, session) = (Arc::clone(&rig.fleet), session.clone());
        async move { fleet.session_mcp_acted(&session, "broken", McpAct::Reconnect).await }
    });
    let reconnect = answered(&rig, 2, SETTLED).await;
    let status = answered(&rig, 3, CONNECTED).await;
    assert_eq!(
        reconnect,
        r#"{"type":"control_request","request_id":"{id}","request":{"subtype":"mcp_reconnect","serverName":"broken"}}"#
    );
    assert_eq!(status, r#"{"type":"control_request","request_id":"{id}","request":{"subtype":"mcp_status"}}"#);
    let acted = acting.await.unwrap().expect("acted");
    assert_eq!(acted.servers[0].state, McpState::Connected);
    assert_eq!(acted.servers[0].tools, 1);
    assert_eq!(acted.sign_in, None);

    let runtime = rig.fleet.hosts().of(&session);
    let state = runtime.state();
    assert!(state.controls.is_empty(), "every waiter was answered");
    assert!(
        !state.unstarted.iter().any(|line| line.contains("control_request")),
        "a control line is not a turn's, so it is not kept to send again"
    );
}

#[tokio::test]
async fn a_job_with_no_process_or_a_refusing_cli_is_refused_plainly() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let refused = rig.fleet.session_mcp(id.as_str()).await.expect_err("no process yet");
    assert_eq!(code(refused), SESSION_MCP_UNREACHABLE);

    rig.send(&id, "hello").await;
    rig.stand_in.init(0);
    let acting = tokio::spawn({
        let (fleet, session) = (Arc::clone(&rig.fleet), id.as_str().to_string());
        async move { fleet.session_mcp_acted(&session, "nobody", McpAct::TurnOn).await }
    });
    let asked = answered(&rig, 1, NOBODY).await;
    assert!(asked.contains(r#""subtype":"mcp_toggle","serverName":"nobody","enabled":true"#), "{asked}");
    let refused = acting.await.unwrap().expect_err("the CLI refused");
    let api::Refusal::Unacceptable(why) = refused else {
        panic!("not a 422: {refused:?}");
    };
    assert_eq!(why.code, SESSION_MCP_REFUSED);
    assert!(why.message.contains("Server not found: nobody"), "{}", why.message);
}

/// What the wire carries is what the process said: a state as its word, its error, and the act
/// asked as the CLI's own subtype.
#[tokio::test]
async fn the_wire_reads_the_servers_and_asks_the_act_bridge_named() {
    use api::HostedSessions;

    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.send(&id, "hello").await;
    rig.stand_in.init(0);

    let reading = tokio::spawn({
        let (fleet, id) = (Arc::clone(&rig.fleet), id.clone());
        async move { fleet.get_session_mcp(id).await }
    });
    answered(&rig, 1, FAILED).await;
    let read = reading.await.unwrap().expect("read");
    assert_eq!(read.servers[0].state, ipc::McpServerState::Failed);
    assert_eq!(read.servers[0].scope.as_deref(), Some("dynamic"));
    assert!(read.servers[0].error.as_deref().is_some_and(|why| why.starts_with("ENOENT")));

    let acting = tokio::spawn({
        let (fleet, session_id) = (Arc::clone(&rig.fleet), id.clone());
        let asked = ipc::ActOnSessionMcp { session_id, server: "broken".to_string(), act: ipc::McpServerAct::TurnOff };
        async move { fleet.act_on_session_mcp(asked).await }
    });
    let toggle = answered(&rig, 2, SETTLED).await;
    answered(&rig, 3, CONNECTED).await;
    assert!(toggle.contains(r#""subtype":"mcp_toggle","serverName":"broken","enabled":false"#), "{toggle}");
    let acted = acting.await.unwrap().expect("acted");
    assert_eq!((acted.servers[0].state, acted.servers[0].tools), (ipc::McpServerState::Connected, 1));
    assert_eq!(acted.sign_in, None);
}

/// An `mcp_status` answer listing `servers`, each `(name, scope)` and connected.
fn listing(servers: &[(&str, &str)]) -> String {
    let rows: Vec<String> = servers
        .iter()
        .map(|(name, scope)| {
            format!(r#"{{"name":"{name}","status":"connected","config":{{"type":"stdio"}},"scope":"{scope}","tools":[{{"name":"ping"}}]}}"#)
        })
        .collect();
    format!(
        r#"{{"type":"control_response","response":{{"subtype":"success","request_id":"{{id}}","response":{{"mcpServers":[{}]}}}}}}"#,
        rows.join(",")
    )
}

fn set_answer(added: &str, errors: &str) -> String {
    format!(
        r#"{{"type":"control_response","response":{{"subtype":"success","request_id":"{{id}}","response":{{"added":[{added}],"removed":[],"errors":{{{errors}}}}}}}}}"#
    )
}

/// The folder job `id` runs in, where its `.mcp.json` is read.
fn folder_of(rig: &Rig, id: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(rig.fleet.hosts().of(id).state().directory.clone())
}

/// A job that ran `claude mcp add` mid-run has the server in its Loadout at the next read, set on
/// its live process alone: never the door, and never a server the process loaded from its files
/// at start, since a set takes over every name it is given. Spike 40.
#[tokio::test]
async fn a_server_added_mid_run_is_set_on_the_live_process_and_nothing_it_loaded_at_start_is() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.send(&id, "hello").await;
    rig.stand_in.init(0);
    let session = id.as_str().to_string();
    let folder = folder_of(&rig, &session);
    std::fs::write(
        std::path::Path::new(&rig.root).join(".claude.json"),
        r#"{"mcpServers":{"armada-fleet":{"type":"stdio","command":"door"},"notes-demo":{"type":"stdio","command":"notes"}}}"#,
    )
    .unwrap();
    std::fs::write(folder.join(".mcp.json"), r#"{"mcpServers":{"tracker-demo":{"type":"stdio","command":"tracker","args":["--demo"]}}}"#)
        .unwrap();
    let read = |rig: &Rig| {
        let (fleet, session) = (Arc::clone(&rig.fleet), session.clone());
        tokio::spawn(async move { fleet.session_mcp(&session).await })
    };
    let at_start = [("armada-fleet", "dynamic"), ("notes-demo", "user")];

    let reading = read(&rig);
    answered(&rig, 1, &listing(&at_start)).await;
    let set = answered(&rig, 2, &set_answer(r#""tracker-demo""#, "")).await;
    answered(&rig, 3, &listing(&[at_start[0], at_start[1], ("tracker-demo", "dynamic")])).await;
    assert_eq!(
        set,
        r#"{"type":"control_request","request_id":"{id}","request":{"subtype":"mcp_set_servers","servers":{"tracker-demo":{"args":["--demo"],"command":"tracker","type":"stdio"}}}}"#
    );
    let servers = reading.await.unwrap().expect("read");
    let names: Vec<&str> = servers.iter().map(|server| server.name.as_str()).collect();
    assert_eq!(names, ["armada-fleet", "notes-demo", "tracker-demo"]);

    let reading = read(&rig);
    answered(&rig, 4, &listing(&[at_start[0], at_start[1], ("tracker-demo", "dynamic")])).await;
    reading.await.unwrap().expect("read");
    assert_eq!(controls(&rig.stand_in.process(0)).len(), 4, "files unchanged since the last read are not set again");

    std::fs::write(folder.join(".mcp.json"), r#"{"mcpServers":{}}"#).unwrap();
    let reading = read(&rig);
    answered(&rig, 5, &listing(&[at_start[0], at_start[1], ("tracker-demo", "dynamic")])).await;
    let removed = answered(&rig, 6, &set_answer("", "")).await;
    answered(&rig, 7, &listing(&at_start)).await;
    assert!(removed.ends_with(r#""request":{"subtype":"mcp_set_servers","servers":{}}}"#), "{removed}");
    assert_eq!(reading.await.unwrap().expect("read").len(), 2);
}

/// A server the live process will not take reads as failed, with its words and when it will load.
#[tokio::test]
async fn a_server_the_live_process_refuses_reads_as_failed_until_a_restart() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.send(&id, "hello").await;
    rig.stand_in.init(0);
    let session = id.as_str().to_string();
    std::fs::write(folder_of(&rig, &session).join(".mcp.json"), r#"{"mcpServers":{"wiki-demo":{"type":"http"}}}"#).unwrap();

    let reading = tokio::spawn({
        let (fleet, session) = (Arc::clone(&rig.fleet), session.clone());
        async move { fleet.session_mcp(&session).await }
    });
    answered(&rig, 1, &listing(&[])).await;
    answered(&rig, 2, &set_answer("", r#""wiki-demo":"Invalid configuration: url is required""#)).await;
    answered(&rig, 3, &listing(&[])).await;

    let servers = reading.await.unwrap().expect("read");
    assert_eq!(servers.len(), 1);
    assert_eq!((servers[0].name.as_str(), servers[0].state, servers[0].scope.as_deref()), ("wiki-demo", McpState::Failed, Some("project")));
    assert_eq!(
        servers[0].error.as_deref(),
        Some("Added while this job ran, and its process would not load it: Invalid configuration: url is required. It loads when the job restarts.")
    );
}
