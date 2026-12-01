//! A repository's `runs:` started, read, stopped and restarted with no Job — against real
//! processes, for `crate::servers`' reason: whether a port answers and is free again is what
//! a fake cannot stand in for. **Every case stands on the fixture that file builds.**

use std::sync::Arc;
use std::time::Duration;

use api::Refusal;
use ipc::{Event, ServerPhase, ServerState, StartedBy};

use fleet::app_runs::{ProcessState, RunPhase, RunTarget, RunView};
use fleet::checkouts::Checkout;
use fleet::ports::{BindConnectProbe, PortProbe};
use crate::servers::{a_fleet_holding, next_event, Fixture};
use fleet::test_support::tmp::TempDir;

/// `api` and `web` each serve their own folder on their own port, so what a process answers says
/// which folder it started in. `broken` falls over at once. `hasty` is a run that has it in it,
/// and `other` is a server no run lists.
pub const MANIFEST: &str = r#"version: 1
id: 01FIXTUREMANIFEST
ports:
  api: {}
  web: {}
  other: {}
commands:
  api:
    serve: python3 -m http.server ${port.api} --bind 127.0.0.1
    ready: curl -sf http://127.0.0.1:${port.api}/
    dir: backend
  web:
    serve: python3 -m http.server ${port.web} --bind 127.0.0.1
    ready: curl -sf http://127.0.0.1:${port.web}/
    dir: frontend
  other:
    serve: python3 -m http.server ${port.other} --bind 127.0.0.1
  broken:
    serve: "/bin/sh -c 'exit 3'"
  fmt:
    run: /usr/bin/true
runs:
  app:
    label: The app
    commands: [api, web]
  hasty:
    commands: [web, broken]
"#;

pub fn a_fleet_with_folders(home: &TempDir, events: &api::Broadcaster) -> Arc<Fixture> {
    let fleet = a_fleet_holding(home, events, MANIFEST, MANIFEST);
    let root = std::path::PathBuf::from(fleet.first().root());
    for folder in ["backend", "frontend"] {
        std::fs::create_dir_all(root.join(folder)).expect("a folder under the checkout");
    }
    std::fs::write(root.join("backend/marker.txt"), "backend").expect("a marker");
    fleet
}

pub fn code(refusal: Refusal) -> String {
    match refusal {
        Refusal::Unacceptable(why)
        | Refusal::IllegalMove(why)
        | Refusal::NotFound(why)
        | Refusal::Fault(why) => why.code,
    }
}

/// Whether `url` answers 2xx, by `curl` — the same probe the fixture's own `ready` uses.
pub fn answers(url: &str) -> bool {
    std::process::Command::new("curl")
        .args(["-sf", "-o", "/dev/null", url])
        .status()
        .is_ok_and(|status| status.success())
}

/// The run as it stands once `settled` says so, or a panic naming how it stood instead.
pub async fn settled(
    fleet: &Fixture,
    name: &str,
    settled: impl Fn(&RunView) -> bool,
) -> RunView {
    let target = RunTarget::Main(None);
    let waiting = async {
        loop {
            let view = fleet.run_read(&target, name).await.expect("the run reads");
            if settled(&view) {
                return view;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    match tokio::time::timeout(Duration::from_secs(30), waiting).await {
        Ok(view) => view,
        Err(_) => panic!(
            "the run never settled: {:?}",
            fleet.run_read(&target, name).await.map(|view| view.processes)
        ),
    }
}

pub fn states(view: &RunView) -> Vec<ProcessState> {
    view.processes.iter().map(|one| one.state).collect()
}

pub fn held_phase(fleet: &Fixture) -> ServerPhase {
    fleet
        .servers()
        .instance(&fleet::servers::Holder::Checkout(fleet.first().root().to_string()), "other")
        .map(|state| state.phase)
        .expect("held")
}

pub fn git(at: &std::path::Path, args: &[&str]) {
    let ran = std::process::Command::new("git")
        .args(["-c", "user.name=test", "-c", "user.email=test@example.com", "-C"])
        .arg(at)
        .args(args)
        .output()
        .expect("git runs");
    assert!(ran.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ran.stderr));
}
