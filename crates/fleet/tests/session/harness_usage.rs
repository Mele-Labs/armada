//! What a harness besides the agent CLI has used, in the plan reading: a row only while it is signed
//! in, Codex's windows and a Job's context read when its turn ends, and the proxy's spend asked of
//! it at sign-in. **Stand-in programs, a stand-in rollout reading and a stand-in proxy.**

use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::{Arc, Mutex};

use adapter_traits::{DroneEvent, Secret};
use adapters::{CodexProxy, CodexReading, HostedHarness};
use api::{HostedSessions, Settings};
use ipc::{HarnessMark, HarnessProxy, HarnessSignedIn, PlanSpend, PlanWindow, RingBand, SessionMode, SignInHarness, StartSession};

use fleet::harness_setup::{ProxyKeys, SetupRun};
use fleet::test_support::tmp::TempDir;
use fleet_support::session_host::{eventually, rig, Rig};

const KEY: &str = "sk-proxy-s3cret";

#[derive(Default)]
struct Kept(Mutex<Option<String>>);

impl ProxyKeys for Kept {
    fn keep(&self, _proxy: &CodexProxy, key: Secret<String>) -> Result<(), String> {
        *self.0.lock().unwrap() = Some(key.expose().clone());
        Ok(())
    }
    fn key(&self) -> Result<Option<Secret<String>>, String> {
        Ok(self.0.lock().unwrap().clone().map(Secret::new))
    }
    fn forget(&self) -> Result<(), String> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

/// Codex on a `PATH` of its own in `home`, whose every command exits 0: its account reads as signed in.
fn codex_installed(rig: &Rig, home: &TempDir) {
    let bin = home.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    rig.fleet.harness_setup().plant(SetupRun {
        home: home.path().to_string_lossy().to_string(),
        path: bin.to_string_lossy().to_string(),
        brew_places: Vec::new(),
    });
    let codex = Path::new(&bin).join("codex");
    std::fs::write(&codex, "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(&codex, std::fs::Permissions::from_mode(0o755)).unwrap();
    rig.fleet.hosts().processes().codex_installed_at(codex.to_string_lossy().to_string());
}

fn window(kind: &str, percent_used: u32) -> PlanWindow {
    PlanWindow { kind: kind.into(), percent_used, resets_at: None, band: RingBand::default() }
}

/// A proxy that answers each request in turn with `200 OK` and its body.
fn proxy(bodies: Vec<&'static str>) -> (String, std::thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let served = std::thread::spawn(move || {
        let mut requests = Vec::new();
        for body in bodies {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut chunk = [0u8; 4096];
            while !String::from_utf8_lossy(&request).contains("\r\n\r\n") {
                let n = stream.read(&mut chunk).unwrap();
                if n == 0 {
                    break;
                }
                request.extend_from_slice(&chunk[..n]);
            }
            let answer = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(answer.as_bytes()).unwrap();
            requests.push(String::from_utf8_lossy(&request).to_string());
        }
        requests
    });
    (url, served)
}

fn on_codex(rig: &Rig) -> StartSession {
    StartSession {
        harness: Some(HostedHarness::Codex.name().to_string()),
        project: None,
        manifest_id: rig.manifest.clone(),
        title: None,
        model: None,
        effort: None,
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

#[tokio::test]
async fn a_codex_turn_fills_its_row_and_the_jobs_context_and_leaves_the_agent_clis_windows() {
    let rig = rig();
    let home = TempDir::new();
    codex_installed(&rig, &home);
    assert!(rig.fleet.hosts().plan_usage().harnesses.is_empty(), "no row before it is signed in");
    assert!(rig.fleet.hosts().plan_usage().agent.is_empty(), "the agent CLI is named beside a row and not before");

    rig.fleet.harness_sign_in_read().await;
    let named = rig.fleet.hosts().plan_usage();
    assert_eq!((named.agent.as_str(), named.agent_icon.as_str()), (HostedHarness::AgentCli.name(), HostedHarness::AgentCli.icon()));
    let rows = named.harnesses;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].icon, HostedHarness::Codex.icon());
    assert_eq!((rows[0].mark, rows[0].name.as_str(), rows[0].jobs_on.as_str()), (HarnessMark::SecondAgent, adapters::CODEX_HARNESS_NAME, HostedHarness::Codex.name()));
    assert!(rows[0].windows.is_empty() && rows[0].read_at.is_none());

    *rig.stand_in.codex_reading.lock().unwrap() =
        Some(CodexReading { windows: vec![window("five_hour", 42), window("seven_day", 96)], context: Some((60_500, 272_000)) });
    let id = rig.fleet.start_session(on_codex(&rig)).await.expect("started").id;
    rig.send(&id, "hello").await;
    eventually(|| async { rig.stand_in.starts().len() == 1 }).await;
    rig.stand_in.says(0, vec![DroneEvent::Ended { turns: 1, cost_micros: 0, refusals: 0 }]);

    eventually(|| async { rig.fleet.hosts().plan_usage().harnesses[0].read_at.is_some() }).await;
    let usage = rig.fleet.hosts().plan_usage();
    let bands: Vec<(&str, u32, RingBand)> = usage.harnesses[0].windows.iter().map(|one| (one.kind.as_str(), one.percent_used, one.band)).collect();
    assert_eq!(bands, [("five_hour", 42, RingBand::Normal), ("seven_day", 96, RingBand::Danger)], "banded by Fleet");
    assert!(usage.windows.is_empty(), "the agent CLI's windows are its own");

    eventually(|| async {
        let figures = rig.fleet.store().lock().await.session(id.as_str()).unwrap().expect("kept").figures;
        (figures.context_tokens, figures.context_window) == (Some(60_500), Some(272_000))
    })
    .await;

    // The agent CLI's next report keeps the row.
    rig.fleet.hosts().plan_read(vec![window("five_hour", 10)], "2026-12-05T10:00:00Z");
    assert_eq!(rig.fleet.hosts().plan_usage().harnesses[0].windows.len(), 2);
}

#[tokio::test]
async fn a_proxy_sign_in_swaps_codexs_row_for_the_proxys_with_its_spend_and_never_its_key() {
    let rig = rig();
    let home = TempDir::new();
    codex_installed(&rig, &home);
    rig.fleet.keeping_proxy_keys_with(Arc::new(Kept::default()) as Arc<dyn ProxyKeys>);
    rig.fleet.harness_sign_in_read().await;
    assert_eq!(rig.fleet.hosts().plan_usage().harnesses[0].mark, HarnessMark::SecondAgent);

    let info = r#"{"info":{"spend":14.2,"max_budget":50.0,"budget_reset_at":"2026-12-08T00:00:00"}}"#;
    let (url, served) = proxy(vec![r#"{"data":[{"id":"team-model"}]}"#, info]);
    Arc::clone(&rig.fleet)
        .sign_in_harness(SignInHarness { harness: HostedHarness::Codex.name().into(), proxy: Some(HarnessProxy { url, key: KEY.into() }) })
        .await
        .expect("pressed");
    eventually(|| async { rig.fleet.hosts().plan_usage().harnesses.first().is_some_and(|row| row.read_at.is_some()) }).await;

    let requests = served.join().unwrap();
    assert!(requests[1].starts_with("GET /key/info "), "{}", requests[1]);
    let usage = rig.fleet.hosts().plan_usage();
    assert_eq!(usage.harnesses.len(), 1, "an account and a proxy are never both signed in");
    let row = &usage.harnesses[0];
    assert_eq!((row.mark, row.name.as_str(), row.icon.as_str()), (HarnessMark::SpendProxy, adapters::CODEX_PROXY_NAME, adapters::CODEX_PROXY_ICON));
    assert_eq!(row.spend, Some(PlanSpend { spent_cents: 1_420, budget_cents: Some(5_000) }));
    assert_eq!(row.windows.iter().map(|one| (one.kind.as_str(), one.percent_used)).collect::<Vec<_>>(), [("spend_limit", 28)]);
    assert!(!ipc::encode(&usage).unwrap().contains(KEY), "the key was answered");
    assert_eq!(rig.fleet.harness_setups_now().harnesses[0].signed_in, Some(HarnessSignedIn::Proxy));
}
