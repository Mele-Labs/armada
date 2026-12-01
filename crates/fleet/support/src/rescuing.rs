//! A stranded slot rescued, against a stand-in agent: a person presses Rescue,
//! a Scout reads that slot's checkout, its Finding is kept against the slot,
//! and the person then scraps or stashes it. The pool's git rules are
//! `adapters`' tests; here the pool is the fake and the Scout is a real
//! process through the real renderer and reader.

use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::time::Duration;

use adapter_traits::{slot_path, SlotRescue, StrandedWork};
use adapters::HeadlessAgent;
use api::Refusal;
use ipc::{RescueAct, RescueSlot, SlotFindingState};
use testkit::FakeWorkProduct;

use fleet::daemon::Fleet;
use fleet::drone::HostPaths;
use fleet::leasing::Reading;
use fleet::scout::ScoutHost;
use crate::daemon::fittings;
use fleet::test_support::tmp::TempDir;

pub type Rescued = Fleet;

/// The agent CLI as a scout meets it. A brief naming `slowly` (the branch
/// does) reads one file and waits, bounded, to be interrupted; one naming
/// `prosy` answers in prose; any other reads two files and answers with a
/// verdict. The wait ends with its parent, so a test that dies
/// leaves nothing polling.
pub const STAND_IN: &str = r##"#!/bin/sh
state='@STATE@'
root='@SLOT@'
printf '%s\n' "$*" >> "$state/argv.log"
IFS= read -r turn
printf '%s\n' "$turn" >> "$state/turns.log"
call() {
  printf '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"%s","name":"%s","input":{%s}}]}}\n' "$1" "$2" "$3"
  printf '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"%s","is_error":%s,"content":"%s"}]}}\n' "$1" "$4" "$5"
}
said() {
  printf '{"type":"assistant","message":{"content":[{"type":"text","text":"%s"}]}}\n' "$1"
}
ended() {
  printf '{"type":"result","subtype":"success","is_error":false,"num_turns":%s,"total_cost_usd":%s,"permission_denials":[]}\n' "$1" "$2"
}
printf '{"type":"system","subtype":"init","session_id":"scout-1","model":"stand-in","mcp_servers":[]}\n'
case "$turn" in
  *slowly*)
    call toolu_1 Read "\"file_path\":\"$root/src/parser.rs\"" false
    trap 'kill $! 2>/dev/null; said "[Request interrupted by user]"; ended 1 0.0042; exit 0' INT
    sleep 30 >/dev/null 2>&1 &
    wait
    ;;
  *prosy*)
    call toolu_1 Read "\"file_path\":\"$root/src/parser.rs\"" false
    said "The parser is half written; the lexer is done."
    ended 1 0.0123
    ;;
  *)
    call toolu_1 Read "\"file_path\":\"$root/src/parser.rs\"" false
    call toolu_2 Read "\"file_path\":\"$root/src/lexer.rs\"" false
    said 'Reading done.\n\n```json\n{\"verdict\":\"unfinished\",\"items\":[\"src/parser.rs has no parse_expr\",\"The lexer test is not written\"]}\n```'
    ended 2 0.0123
    ;;
esac
"##;

pub fn root(home: &TempDir) -> String {
    home.path().to_string_lossy().to_string()
}

/// A Fleet whose Scouts are the stand-in, reading slot 2 of the pool.
pub fn rescued(home: &TempDir) -> Arc<Rescued> {
    Arc::new(rescuing_on(
        home,
        fittings(home, FakeWorkProduct::changed(&[])),
    ))
}

/// `rescued`, over fittings a case has set its own way.
pub fn rescuing_on(
    home: &TempDir,
    fittings: fleet::daemon::Fittings,
) -> Rescued {
    let dir = home.path();
    let state = dir.join("stand-in");
    std::fs::create_dir_all(&state).expect("a state directory");
    let slot = slot_path(&root(home), 2);
    let script = dir.join("stand-in.sh");
    std::fs::write(
        &script,
        STAND_IN
            .replace("@STATE@", &state.to_string_lossy())
            .replace("@SLOT@", &slot),
    )
    .expect("the stand-in is written");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
        .expect("the stand-in runs");
    let home_dir = root(home);
    let host = ScoutHost::new(
        HeadlessAgent::at(script.to_string_lossy()),
        "stand-in",
        dir.join("stand-in-mcp.json"),
        HostPaths {
            path: "/usr/bin:/bin",
            home: &home_dir,
            user: "someone",
            width: checks_runner::CheckWidth::of(2),
        },
    );
    Fleet::assembled(fittings).scouting_on(host)
}

pub fn work(branch: Option<&str>) -> StrandedWork {
    StrandedWork {
        branch: branch.map(str::to_string),
        commit: String::from("abc1234def"),
        uncommitted: vec![String::from("src/parser.rs")],
        commits: vec![
            adapter_traits::SlotCommit {
                sha: String::from("0123456789abcdef"),
                subject: String::from("Start the parser"),
                home: adapter_traits::CommitHome::OnlyHere,
            },
            adapter_traits::SlotCommit {
                sha: String::from("fedcba9876543210"),
                subject: String::from("Add the lexer"),
                home: adapter_traits::CommitHome::OnRemote,
            },
        ],
        unpushed: 1,
    }
}

/// Slot 2 stranded on `branch`, with a file to read in it.
pub fn stranded(home: &TempDir, fleet: &Rescued, branch: Option<&str>) {
    fleet
        .fake_vcs()
        .strand_slot(&root(home), 2, work(branch), "+fn parse() {}\n");
    let src = std::path::PathBuf::from(slot_path(&root(home), 2)).join("src");
    std::fs::create_dir_all(&src).expect("a source directory");
    std::fs::write(src.join("parser.rs"), "fn parse() {}\n").expect("written");
    std::fs::write(src.join("lexer.rs"), "fn lex() {}\n").expect("written");
}

pub fn press(act: RescueAct) -> RescueSlot {
    RescueSlot { act, slot: 2 }
}

pub fn code(refusal: &Refusal) -> &str {
    match refusal {
        Refusal::NotFound(e)
        | Refusal::IllegalMove(e)
        | Refusal::Unacceptable(e)
        | Refusal::Fault(e) => &e.code,
    }
}

/// Slot 2 as `GET /worktrees` serves it.
pub async fn on_the_wire(fleet: &Rescued) -> ipc::WorktreeSlot {
    let slots = fleet.pool_slots(Reading::Live).await;
    slots
        .iter()
        .map(fleet::wire::worktree_slot)
        .find(|one| one.slot == 2)
        .expect("slot 2")
}

/// The Finding once its Scout has ended.
pub async fn ended(fleet: &Rescued) -> ipc::SlotFinding {
    for _ in 0..1000 {
        if let Some(finding) = on_the_wire(fleet).await.rescue {
            if finding.state != SlotFindingState::Reading {
                return finding;
            }
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the Finding never ended");
}
