//! A project's session reaches only its own project. **A call that names another project is held at the door, and a file
//! under another project's repository at the gate**, with nothing done and no card: the refusal is the door's and the
//! gate's, never the prompt's. `docs/practices/rust.md`, *a narrow type where the wrong call is unspeakable*.

use std::sync::Arc;

use api::{Admitting, Caller, HostedSessions, Projects};
use ipc::door::Call;
use ipc::{GateAnswer, ManifestId, NewProject, ProjectMember, SessionGate};

use fleet_support::peer::Placing;
use fleet_support::projects::a_second_repository;
use fleet_support::session_host::{eventually, rig_placing, Rig};
use fleet::test_support::tmp::TempDir;

/// Two projects, each holding one repository and its session running, and a caller placed on each session's process.
struct Two {
    rig: Rig,
    second: ManifestId,
    a: String,
    b: String,
    for_a: String,
    for_b: String,
    caller_a: Caller,
    caller_b: Caller,
    _home: TempDir,
}

/// A rig serving two repositories, the plant a test places a caller with, and the folder the second is kept in.
fn two_repositories() -> (Rig, ManifestId, TempDir, Arc<Placing>) {
    let peers = Placing::nothing();
    let rig = rig_placing(Some(Arc::clone(&peers)));
    let home = TempDir::new();
    let second = a_second_repository(&rig.fleet, &home);
    (rig, second, home, peers)
}

/// A project named `name` holding `members`, by its id.
async fn project_holding(rig: &Rig, name: &str, members: &[&ManifestId]) -> String {
    let members = Some(members.iter().map(|one| ProjectMember { manifest_id: (*one).clone(), folder: None }).collect());
    let added = rig.fleet.add_project(NewProject { name: name.into(), members, place: None, values: None }).await.expect("added");
    added.projects.into_iter().find(|one| one.name == name).expect("the project").id
}

/// `project`'s session, started and its process up.
async fn session_of(rig: &Rig, project: &str) -> String {
    let id = rig.fleet.project_session_started(project).await.expect("started");
    eventually(|| async { rig.stand_in.process_of(&id).is_some() }).await;
    id
}

/// A caller whose connection `session`'s process holds, as the door places one: port `from` on this Fleet's own.
fn caller_on(rig: &Rig, peers: &Placing, session: &str, from: u16) -> Caller {
    let pid = rig.fleet.hosts().of(session).state().process.as_ref().and_then(|process| process.pid()).expect("a running process");
    let relay = 40_000 + u32::from(from);
    peers.holding(relay, from, rig.fleet.host().port);
    peers.started(pid, relay);
    Caller::at(format!("127.0.0.1:{from}").parse().expect("an address"))
}

async fn two() -> Two {
    let (rig, second, home, peers) = two_repositories();
    let (a, b) = (project_holding(&rig, "Alpha", &[&rig.manifest]).await, project_holding(&rig, "Beta", &[&second]).await);
    let (for_a, for_b) = (session_of(&rig, &a).await, session_of(&rig, &b).await);
    let (caller_a, caller_b) = (caller_on(&rig, &peers, &for_a, 52_100), caller_on(&rig, &peers, &for_b, 52_101));
    Two { rig, second, a, b, for_a, for_b, caller_a, caller_b, _home: home }
}

fn gate(session: &str, tool: &str, input: &str) -> SessionGate {
    ipc::decode("a gate", format!(r#"{{"session_id":"{session}","cwd":"/work","tool_name":"{tool}","tool_input":{input}}}"#).as_bytes()).expect("a gate")
}

/// What a gate answer reads, as text.
fn said(answer: &GateAnswer) -> String {
    format!("{answer:?}")
}

fn call(operation: &'static str, method: &'static str, path: String, body: Option<String>) -> Call {
    Call { operation, method, path, body, manifest_id: None, drone_id: None }
}

fn issues_of(manifest: &ManifestId) -> Call {
    call("list_issues", "GET", format!("/issues/{}", manifest.as_str()), None)
}

#[tokio::test]
async fn a_call_naming_another_project_is_held_with_nothing_done_and_one_inside_its_project_is_not() {
    let two = two().await;
    assert_eq!(two.rig.fleet.call_held(two.caller_a, &issues_of(&two.rig.manifest)).await, None, "its own repository");
    let held = two.rig.fleet.call_held(two.caller_a, &issues_of(&two.second)).await.expect("held");
    let want = format!("fleet.operator_other_project: held: `list_issues` names something in Beta, and this session is Alpha's. Nothing was done: read the issues of {}", two.second.as_str());
    assert_eq!(held, want);
    assert!(two.rig.fleet.call_held(two.caller_a, &issues_of(&two.second)).await.is_some(), "asked again, still held");
    assert_eq!(two.rig.fleet.call_held(two.caller_b, &issues_of(&two.second)).await, None, "Beta's own");
}

#[tokio::test]
async fn a_repository_two_projects_hold_is_inside_both_and_is_not_held() {
    let (rig, second, home, peers) = two_repositories();
    let a = project_holding(&rig, "Alpha", &[&rig.manifest]).await;
    let beta = project_holding(&rig, "Beta", &[&rig.manifest, &second]).await;
    let (for_a, for_b) = (session_of(&rig, &a).await, session_of(&rig, &beta).await);
    let (caller_a, caller_b) = (caller_on(&rig, &peers, &for_a, 52_110), caller_on(&rig, &peers, &for_b, 52_111));

    assert_eq!(rig.fleet.call_held(caller_a, &issues_of(&rig.manifest)).await, None, "Alpha holds the shared one");
    assert_eq!(rig.fleet.call_held(caller_b, &issues_of(&rig.manifest)).await, None, "so does Beta");
    assert_eq!(rig.fleet.call_held(caller_b, &issues_of(&second)).await, None, "and Beta holds its own");
    assert!(rig.fleet.call_held(caller_a, &issues_of(&second)).await.is_some(), "Alpha does not hold the second");
    drop(home);
}

#[tokio::test]
async fn a_job_of_another_project_is_held_and_so_is_a_file_under_its_repository_at_the_gate() {
    let two = two().await;
    let start = ipc::StartSession {
        project: Some(two.b.clone()),
        manifest_id: two.second.clone(),
        title: Some("Beta's Job".into()),
        model: None,
        effort: None,
        mode: None,
        root: None,
        fork: None,
        request: None,
        after: None,
        held: false,
        project_rows: Vec::new(),
        on_your_words: None,
        workflow: None,
    };
    let job = two.rig.fleet.start_session(start).await.expect("started").id;
    let close = call("close_session", "POST", "/sessions/close".into(), Some(format!(r#"{{"session_id":"{}"}}"#, job.as_str())));
    assert!(two.rig.fleet.call_held(two.caller_a, &close).await.is_some(), "A may not end B's Job");
    assert_eq!(two.rig.fleet.call_held(two.caller_b, &close).await, None, "B may end its own");
    let tell = call("tell_session", "POST", "/operator/tell_session".into(), Some(format!(r#"{{"session_id":"{}","text":"stop"}}"#, job.as_str())));
    assert!(two.rig.fleet.call_held(two.caller_a, &tell).await.is_some(), "nor message it");

    let second_root = two.rig.fleet.repositories().served().into_iter().find(|one| one.manifest().id().as_str() == two.second.as_str()).expect("served").root().to_string();
    let fleet = Arc::clone(&two.rig.fleet);
    for tool in ["Read", "Grep", "Glob", "Edit", "Write", "NotebookEdit"] {
        let key = if tool == "NotebookEdit" { "notebook_path" } else if matches!(tool, "Grep" | "Glob") { "path" } else { "file_path" };
        let input = format!(r#"{{"{key}":"{second_root}/src/lib.rs"}}"#);
        let answer = fleet.operator_gated(&gate(&two.for_a, tool, &input), &two.a).unwrap_or_else(|| panic!("`{tool}` under Beta's repository is held"));
        assert!(said(&answer).contains("fleet.operator_other_project"), "{}", said(&answer));
        let own = fleet.operator_gated(&gate(&two.for_b, tool, &input), &two.b);
        assert_eq!(own, None, "`{tool}` under its own repository is not");
    }
    let mine = format!(r#"{{"file_path":"{}/src/lib.rs"}}"#, two.rig.root);
    assert_eq!(fleet.operator_gated(&gate(&two.for_a, "Read", &mine), &two.a), None, "Alpha reads its own");
}
