//! `stop_running`: one subagent or background command of a working Job stopped from its row, the
//! turn left running. The command is a real `sh` writing to its task's output file, as the harness
//! starts one; what is faked is who started it, through the `PeerOf` seam the kernel answers.

use std::process::{Child, Command, Stdio};
use std::sync::Arc;

use adapter_traits::{CallDetail, DroneEvent};
use api::{HostedSessions, Refusal, Sessions};
use ipc::{AttachmentReport, RunningKind, RunningStopped, SessionFact, SessionId, SessionReport, SessionTurn, StopRunning};

use fleet_support::peer::Placing;
use fleet_support::session_host::{eventually, rig_placing, Rig};
use fleet::test_support::tmp::TempDir;

/// The stand-in's first process: the Job's agent.
const AGENT: u32 = 1000;

/// A Job whose turn is running.
async fn working(rig: &Rig) -> SessionId {
    let id = rig.start().await;
    rig.send(&id, "go").await;
    rig.stand_in.init(0);
    eventually(|| async { matches!(rig.turn(&id).await, SessionTurn::Working { .. }) }).await;
    id
}

/// A shell writing to `tasks/<task>.output` under `dir`, with the `sleep` it started.
fn a_command(dir: &TempDir, task: &str) -> (Child, u32) {
    let tasks = dir.path().join("tasks");
    std::fs::create_dir_all(&tasks).expect("tasks/");
    let file = std::fs::File::create(tasks.join(format!("{task}.output"))).expect("its output file");
    let shell = Command::new("sh")
        .args(["-c", "sleep 61; true"])
        .stdout(Stdio::from(file))
        .spawn()
        .expect("a shell");
    let mut sleep = None;
    for _ in 0..200 {
        let said = Command::new("pgrep").args(["-P", &shell.id().to_string()]).output().expect("pgrep");
        sleep = String::from_utf8_lossy(&said.stdout).lines().next().and_then(|pid| pid.trim().parse().ok());
        if sleep.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    (shell, sleep.expect("the shell started its sleep"))
}

fn alive(pid: u32) -> bool {
    Command::new("kill").args(["-0", &pid.to_string()]).status().is_ok_and(|status| status.success())
}

fn a_sleep() -> Child {
    Command::new("sleep").arg("61").spawn().expect("a sleep")
}

/// The agent backgrounds `command` as task `task`.
fn backgrounds(rig: &Rig, task: &str, command: &str) {
    rig.stand_in.says(
        0,
        vec![
            DroneEvent::Called { tool: "Bash".into(), call: format!("call-{task}"), detail: CallDetail::of(command) },
            DroneEvent::TaskStarted { task: task.into(), call: format!("call-{task}"), description: command.into(), backgrounded: true },
        ],
    );
}

async fn running(rig: &Rig, id: &SessionId) -> Vec<ipc::RunningWork> {
    Arc::clone(&rig.fleet).get_session(id.clone()).await.expect("read").session.running
}

fn stop(id: &SessionId, task: &str) -> StopRunning {
    StopRunning { session_id: id.clone(), id: task.to_string() }
}

fn told(rig: &Rig) -> String {
    rig.stand_in.process(0).sent.lock().unwrap().join("\n")
}

/// The command's row names its task and the shell writing its output; its stop ends that shell and
/// what it started, and nothing else, and the turn runs on.
#[tokio::test]
async fn a_commands_stop_ends_only_its_process_and_leaves_the_turn_running() {
    let placing = Placing::nothing();
    let rig = rig_placing(Some(Arc::clone(&placing)));
    let id = working(&rig).await;
    let out = TempDir::new();
    let (shell, sleep) = a_command(&out, "t1");
    let mut other = a_sleep();
    placing.started(AGENT, shell.id());
    placing.started(shell.id(), sleep);
    placing.started(AGENT, other.id());

    backgrounds(&rig, "t1", "sleep 61");
    eventually(|| async { running(&rig, &id).await.first().is_some_and(|one| one.pid.is_some()) }).await;
    let row = running(&rig, &id).await.remove(0);
    assert_eq!((row.kind, row.id.as_str(), row.pid), (RunningKind::BackgroundTask, "t1", Some(shell.id())));

    let stopped = Sessions::stop_running(Arc::clone(&rig.fleet), stop(&id, "t1")).await.expect("stopped");
    assert!(matches!(&stopped, RunningStopped::Ended { pid, command } if *pid == shell.id() && command.contains("sleep 61")), "{stopped:?}");

    let mut shell = shell;
    let waited = tokio::task::spawn_blocking(move || shell.wait().expect("reaped")).await.unwrap();
    assert!(!waited.success(), "TERM ended the shell: {waited:?}");
    eventually(|| async { !alive(sleep) }).await;
    assert!(other.try_wait().unwrap().is_none(), "the Job's other process still runs");
    assert!(matches!(rig.turn(&id).await, SessionTurn::Working { .. }), "the turn runs on");
    assert!(!rig.stand_in.process(0).ended.load(std::sync::atomic::Ordering::SeqCst), "the agent runs on");
    assert!(!told(&rig).contains("t1"), "the agent was not asked as well");
    let _ = (other.kill(), other.wait());
}

/// A subagent lives in the agent's process, so its stop is a word to the agent naming it.
#[tokio::test]
async fn a_subagents_stop_asks_the_agent_to_stop_it() {
    let rig = rig_placing(None);
    let id = working(&rig).await;
    let detail = [("type", "explorer"), ("description", "sweep the docs")].into_iter().map(|(key, value)| (key.to_string(), value.to_string())).collect();
    let report = SessionReport {
        harness: adapters::HOSTED_HARNESS.into(),
        session_id: id.clone(),
        fact: SessionFact::Attached { attachment: AttachmentReport { kind: "subagent".into(), target: "a7".into(), detail } },
    };
    rig.fleet.report_session(report).await.expect("kept");
    let row = running(&rig, &id).await.remove(0);
    assert_eq!((row.kind, row.id.as_str(), row.pid), (RunningKind::Subagent, "a7", None));

    let stopped = Sessions::stop_running(Arc::clone(&rig.fleet), stop(&id, "a7")).await.expect("asked");
    assert_eq!(stopped, RunningStopped::Asked {});
    eventually(|| async { told(&rig).contains("(task a7)") }).await;
    let said = told(&rig);
    assert!(said.contains("sweep the docs") && said.contains("TaskStop"), "{said}");
    assert!(matches!(rig.turn(&id).await, SessionTurn::Working { .. }), "the turn runs on");
}

/// An id the record does not hold running is refused, and nobody is told or signalled.
#[tokio::test]
async fn an_id_not_running_is_refused() {
    let rig = rig_placing(None);
    let id = working(&rig).await;
    let refused = Sessions::stop_running(Arc::clone(&rig.fleet), stop(&id, "nothing-here")).await.expect_err("refused");
    let Refusal::Unacceptable(error) = refused else { panic!("not a 422: {refused:?}") };
    assert_eq!(error.code, "fleet.running_unknown");
    assert!(error.message.contains("nothing-here"), "{}", error.message);
    assert!(!told(&rig).contains("nothing-here"));
}
