//! `get_debug_report` over a Fleet with one hosted Job and one terminal Job live: each has its block,
//! and the hosted Job's tools and skills are the names its opening line gave.

use std::sync::atomic::Ordering;

use adapter_traits::{DroneEvent, HarnessReading};
use adapters::HostedHarness;
use api::{HostedSessions, Sessions};
use ipc::{SessionFact, SessionId, SessionMode, SessionOrigin, SessionReport, StartSession};

use fleet_support::session_host::{eventually, rig_placing};

fn opening_line() -> Vec<DroneEvent> {
    vec![DroneEvent::Started {
        autonomous: None,
        session: String::new(),
        model: String::from("stand-in"),
        mcp_servers: 1,
        harness: HarnessReading {
            name: "The agent CLI".into(),
            update: "agent update".into(),
            version: "2.1.310".into(),
            mod_loaded: true,
            door_connected: true,
            task_tools: true,
            door: "connected".into(),
            tools: vec!["Bash".into(), "Read".into(), "mcp__armada-fleet__waiting_for".into()],
            skills: vec!["armada:reading-a-brief".into()],
            cwd: String::new(),
        },
    }]
}

#[tokio::test]
async fn the_report_has_a_block_for_a_live_hosted_job_and_one_for_a_live_terminal_job() {
    let rig = rig_placing(None);
    let hosted = rig.start().await;
    rig.send(&hosted, "hello").await;
    rig.stand_in.says(0, opening_line());
    eventually(|| async { rig.fleet.store().lock().await.init_of(hosted.as_str()).unwrap().is_some() }).await;

    rig.fleet
        .report_session(SessionReport {
            harness: adapters::HOSTED_HARNESS.into(),
            session_id: SessionId::carried("bbbb2222-0000"),
            fact: SessionFact::Started {
                cwd: rig.root.clone(),
                title: Some("Fix the flaky checkout test".into()),
                origin: SessionOrigin::Terminal,
                mod_version: None,
            },
        })
        .await
        .expect("a terminal job starts");

    let text = rig.fleet.debug_report(Some(rig.root.clone())).await.expect("it answers").text;

    assert!(text.starts_with("Armada debug report\n\nInstall\n"), "{text}");
    let harness = format!("  {:<18}2.1.310\n", adapters::debug_facts::HARNESS);
    assert!(text.contains(&harness), "the version the opening line gave: {text}");
    assert!(text.contains("\n\nThis repository  "), "{text}");
    let hosted_block = format!(
        "  id        {}\n  runs      hosted\n  mod       none\n  door      connected\n  missing   nothing\n  tools     Bash, Read\n            mcp__armada-fleet__waiting_for\n  skills    armada:reading-a-brief",
        &hosted.as_str()[..8]
    );
    assert!(text.contains(&hosted_block), "{text}");
    let terminal_block = "Job  Fix the flaky checkout test\n  id        bbbb2222\n  runs      terminal\n  mod       none\n  door      not read\n  missing   mod\n  tools     not read\n  skills    not read";
    assert!(text.contains(terminal_block), "{text}");
    let last = text.lines().last().expect("a last line");
    assert!(last.starts_with("fleet protocol ") && last.contains("  taken 20"), "{last}");
}

/// What Codex's opening line holds: Fleet's door, and neither the agent CLI's mod, its task tools nor its skills.
fn codex_opening_line(version: &str) -> Vec<DroneEvent> {
    let harness = HarnessReading { name: "stand-in".into(), version: version.into(), door_connected: true, door: "connected".into(), ..Default::default() };
    vec![DroneEvent::Started { autonomous: None, session: String::new(), model: String::from("codex"), mcp_servers: 1, harness }]
}

/// A live Job on Codex that has said its opening line, and the report as it reads.
async fn report_of_a_codex_job(version: &str) -> (String, String) {
    let rig = rig_placing(None);
    rig.stand_in.every_harness.store(true, Ordering::SeqCst);
    let start = StartSession {
        harness: Some(HostedHarness::Codex.name().to_string()),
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
    };
    let id = rig.fleet.start_session(start).await.expect("started").id;
    rig.send(&id, "hello").await;
    eventually(|| async { rig.stand_in.starts().len() == 1 }).await;
    rig.stand_in.says(0, codex_opening_line(version));
    eventually(|| async { rig.fleet.store().lock().await.init_of(id.as_str()).unwrap().is_some() }).await;
    let text = rig.fleet.debug_report(Some(rig.root.clone())).await.expect("it answers").text;
    (id.as_str()[..8].to_string(), text)
}

#[tokio::test]
async fn a_codex_job_is_reported_missing_fleets_door_alone_and_not_the_agent_clis_mod_task_tools_or_skills() {
    let (id, text) = report_of_a_codex_job("0.174.0").await;
    let block = format!("  id        {id}\n  runs      hosted\n  mod       none\n  door      connected\n  missing   nothing\n");
    assert!(text.contains(&block), "{text}");
}

#[tokio::test]
async fn the_version_a_codex_job_gave_is_named_for_codex() {
    let (_, text) = report_of_a_codex_job("0.174.0").await;
    let codex = format!("  {:<18}0.174.0\n", "codex");
    assert!(text.contains(&codex), "{text}");
    assert!(!text.contains(adapters::debug_facts::HARNESS), "the agent CLI is not the one that gave it: {text}");
}
