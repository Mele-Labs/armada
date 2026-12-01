//! The claim: **a repair is an agent hosted beside a broken Job, with no session of its own, that Fleet
//! reads to its end** and stops at twenty minutes. The brief is `fleet::repair::brief`'s tests; the
//! store is `store`'s. Here are the pure rules and the host against a stand-in process.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use adapters::HeadlessAgent;

use fleet::drone::HostPaths;
use fleet::repair::{report_of, verdict_of, Finish, RepairBreak, RepairEnded, RepairHost, Repairs, Report, REPAIR_LIMIT};
use fleet::test_support::tmp::TempDir;

/// The agent CLI as a repair meets it. It logs what it was started with and told, waits while a test
/// holds it (`hold` without `release`) or a brief names `never ends`, and answers with what a test left
/// in `answer`, or that it repaired. The waits end with the Fleet that started it.
pub const STAND_IN: &str = r##"#!/bin/sh
state='@STATE@'
printf '%s\n' "$*" >> "$state/argv.log"
pwd -P >> "$state/cwd.log"
IFS= read -r turn
printf '%s\n' "$turn" >> "$state/turns.log"
said() {
  printf '{"type":"assistant","message":{"content":[{"type":"text","text":"%s"}]}}\n' "$1"
}
printf '{"type":"system","subtype":"init","session_id":"repair-1","model":"stand-in","mcp_servers":[]}\n'
case "$turn" in
  *never\ ends*) sleep 60 ;;
esac
while [ -e "$state/hold" ] && [ ! -e "$state/release" ] && kill -0 $PPID 2>/dev/null; do sleep 0.05; done
if [ -f "$state/answer" ]; then answer=$(cat "$state/answer"); else answer='REPAIRED: it carries on'; fi
said "$answer"
printf '{"type":"result","subtype":"success","is_error":false,"num_turns":1,"total_cost_usd":0.01,"permission_denials":[]}\n'
"##;

/// Where a stand-in repair keeps what a test reads and leaves for it.
pub fn state_in(home: &Path) -> PathBuf {
    home.join("repair-state")
}

/// A host whose agent is the stand-in, for a Fleet or for a host alone.
pub fn stand_in(home: &Path) -> RepairHost {
    let state = state_in(home);
    std::fs::create_dir_all(&state).expect("a state directory");
    let script = home.join("repair-stand-in.sh");
    std::fs::write(&script, STAND_IN.replace("@STATE@", &state.to_string_lossy())).expect("the stand-in is written");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("the stand-in runs");
    let root = home.to_string_lossy().to_string();
    RepairHost::new(
        HeadlessAgent::at(script.to_string_lossy()),
        "stand-in",
        home.join("repair-mcp.json"),
        HostPaths { path: "/usr/bin:/bin", home: &root, user: "someone", width: checks_runner::CheckWidth::of(2) },
    )
}

/// The directory each repair was started in, one per line, as the process itself read it.
pub fn directories(state: &Path) -> Vec<String> {
    std::fs::read_to_string(state.join("cwd.log")).unwrap_or_default().lines().map(str::to_string).collect()
}

/// What every repair was told on its one turn, one per line.
pub fn turns(state: &Path) -> Vec<String> {
    std::fs::read_to_string(state.join("turns.log")).unwrap_or_default().lines().map(str::to_string).collect()
}

pub fn ended(said: Option<&str>, finish: Finish) -> RepairEnded {
    RepairEnded { said: said.map(str::to_string), finish }
}

pub fn directory(home: &TempDir) -> String {
    let checkout = home.path().join("checkout");
    std::fs::create_dir_all(&checkout).expect("a checkout");
    checkout.to_string_lossy().to_string()
}
