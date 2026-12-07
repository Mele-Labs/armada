//! A project's session reaches only its own project. **A call that names another project is held at the door, and a file
//! under another project's repository at the gate**, with nothing done and no card: the refusal is the door's and the
//! gate's, never the prompt's. `docs/practices/rust.md`, *a narrow type where the wrong call is unspeakable*.

use std::sync::Arc;

use api::{Admitting, Caller, HostedSessions, Projects};
use ipc::door::{Call, Parts};
use ipc::{GateAnswer, ManifestId, NewProject, ProjectMember, SessionGate};

use fleet_support::peer::Placing;
use fleet_support::projects::a_second_repository;
use fleet_support::session_host::{eventually, rig_placing, Rig};
use fleet::test_support::tmp::TempDir;

/// Two projects, each holding one repository and its session running, and a caller placed on each session's process.
pub(crate) struct Two {
    pub(crate) rig: Rig,
    pub(crate) second: ManifestId,
    pub(crate) a: String,
    pub(crate) b: String,
    pub(crate) for_a: String,
    pub(crate) for_b: String,
    pub(crate) caller_a: Caller,
    pub(crate) caller_b: Caller,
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
pub(crate) async fn project_holding(rig: &Rig, name: &str, members: &[&ManifestId]) -> String {
    let members = Some(members.iter().map(|one| ProjectMember { manifest_id: (*one).clone(), folder: None }).collect());
    let added = rig.fleet.add_project(NewProject { name: name.into(), members, place: None, values: None }).await.expect("added");
    added.projects.into_iter().find(|one| one.name == name).expect("the project").id
}

/// `project`'s session, started and its process up.
pub(crate) async fn session_of(rig: &Rig, project: &str) -> String {
    let id = rig.fleet.project_session_started(project).await.expect("started");
    eventually(|| async { rig.stand_in.process_of(&id).is_some() }).await;
    id
}

/// A caller whose connection `session`'s process holds, as the door places one: port `from` on this Fleet's own.
pub(crate) fn caller_on(rig: &Rig, peers: &Placing, session: &str, from: u16) -> Caller {
    let pid = rig.fleet.hosts().of(session).state().process.as_ref().and_then(|process| process.pid()).expect("a running process");
    let relay = 40_000 + u32::from(from);
    peers.holding(relay, from, rig.fleet.host().port);
    peers.started(pid, relay);
    Caller::at(format!("127.0.0.1:{from}").parse().expect("an address"))
}

pub(crate) async fn two() -> Two {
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

pub(crate) fn call(operation: &'static str, method: &'static str, path: String, body: Option<String>) -> Call {
    let parts = if method == "GET" { Parts::Read { tool: operation, from: 0 } } else { Parts::Command };
    Call { operation, method, path, body, manifest_id: None, drone_id: None, parts }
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
        harness: None,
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

/// A Job started in `manifest` for `project`, or for none.
pub(crate) async fn job_in(rig: &Rig, manifest: &ManifestId, project: Option<&str>, title: &str) -> String {
    let start = ipc::StartSession {
        harness: None,
        project: project.map(str::to_string),
        manifest_id: manifest.clone(),
        title: Some(title.into()),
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
    rig.fleet.start_session(start).await.expect("started").id.as_str().to_string()
}

/// **The first mate acts only on its own project's Jobs**: a wait, a priority, a stop or a cleared wait naming a Job of
/// another project, or of none, is held at the door with nothing done.
#[tokio::test]
async fn the_first_mates_verbs_reach_its_own_projects_jobs_and_no_other() {
    let two = two().await;
    let mine = job_in(&two.rig, &two.rig.manifest, Some(&two.a), "Alpha's Job").await;
    let also_mine = job_in(&two.rig, &two.rig.manifest, Some(&two.a), "Alpha's other Job").await;
    let theirs = job_in(&two.rig, &two.second, Some(&two.b), "Beta's Job").await;
    let nobodys = job_in(&two.rig, &two.rig.manifest, None, "A Job in no project").await;
    // Alpha alone holds the repository, so the start filled in Alpha: the row is set back to no project.
    let mut hosting = two.rig.fleet.store().lock().await.hosting(&nobodys).expect("read").expect("hosted");
    hosting.project = None;
    two.rig.fleet.store().lock().await.keep_hosting(&hosting).expect("kept");

    let wait = |job: &str, on: &str| call("wait_on_job", "POST", "/sessions/wait_on".into(), Some(format!(r#"{{"session_id":"{job}","on":"{on}"}}"#)));
    let one = |operation: &'static str, path: &str, job: &str| call(operation, "POST", path.into(), Some(format!(r#"{{"session_id":"{job}"}}"#)));
    let held = |answer: Option<String>| answer.is_some_and(|why| why.starts_with("fleet.operator_other_project"));

    assert_eq!(two.rig.fleet.call_held(two.caller_a, &wait(&mine, &also_mine)).await, None, "both its own");
    assert!(held(two.rig.fleet.call_held(two.caller_a, &wait(&mine, &theirs)).await), "on Beta's Job");
    assert!(held(two.rig.fleet.call_held(two.caller_a, &wait(&theirs, &mine)).await), "Beta's Job waiting");
    for (operation, path) in [("prioritise_session", "/sessions/prioritise"), ("stop_session", "/sessions/stop"), ("clear_wait", "/sessions/clear_wait")] {
        assert_eq!(two.rig.fleet.call_held(two.caller_a, &one(operation, path, &mine)).await, None, "`{operation}` on its own Job");
        assert!(held(two.rig.fleet.call_held(two.caller_a, &one(operation, path, &theirs)).await), "`{operation}` on Beta's Job");
        let none = two.rig.fleet.call_held(two.caller_a, &one(operation, path, &nobodys)).await;
        assert!(none.as_deref().is_some_and(|why| why.contains("names something in no project")), "`{operation}` on a Job in no project: {none:?}");
    }
}

/// **A wait the first mate sets is on the Job it names**, never on itself, and is kept as the first mate's.
#[tokio::test]
async fn a_wait_the_first_mate_sets_lands_on_the_job_it_names() {
    let two = two().await;
    let mine = job_in(&two.rig, &two.rig.manifest, Some(&two.a), "Alpha's Job").await;
    let also_mine = job_in(&two.rig, &two.rig.manifest, Some(&two.a), "Alpha's other Job").await;

    let asked = ipc::WaitOnJob { session_id: Some(ipc::SessionId::carried(&mine)), on: also_mine.clone(), condition: ipc::StartCondition::default() };
    Arc::clone(&two.rig.fleet).wait_on_job(Some(two.caller_a), asked).await.expect("set");

    let kept = two.rig.fleet.store().lock().await.live_wait(&mine).expect("read").expect("a wait on the Job it named");
    assert_eq!((kept.on_session.as_str(), kept.by.as_str()), (also_mine.as_str(), "first_mate"));
    assert!(two.rig.fleet.store().lock().await.live_wait(&two.for_a).expect("read").is_none(), "none on itself");

    let unnamed = ipc::WaitOnJob { session_id: None, on: also_mine, condition: ipc::StartCondition::default() };
    let refused = Arc::clone(&two.rig.fleet).wait_on_job(Some(two.caller_a), unnamed).await.expect_err("it names the Job");
    assert!(format!("{refused:?}").contains("a job to set it for"), "{refused:?}");
}

/// **A first mate is told its project's id, and a call that names its own project by name is answered as its own.** The id is
/// what every `/projects/project/:project/...` path takes, and a name read as another project's was refused as one. Another
/// project's name stays held.
#[tokio::test]
async fn a_first_mate_is_told_its_projects_id_and_its_own_name_in_a_path_is_read_as_that_id() {
    let two = two().await;
    let fleet = two.rig.fleet.as_ref();
    let told = fleet.operator_prompt_of(&two.a).await.extra;
    assert!(told.contains(&format!("Your project is Alpha and its id is {}.", two.a)), "{told}");
    assert!(told.contains("Pass that id as `:project`, never the name"), "{told}");

    let path = |project: &str, tail: &str| format!("/projects/project/{project}/first_mate/{tail}");
    let reminders = |project: &str| call("list_reminders", "GET", path(project, "reminders?all=1"), None);

    let by_name = reminders("Alpha");
    let resolved = fleet.call_resolved(two.caller_a, &by_name).await.expect("its own name is resolved");
    assert_eq!(resolved.path, path(&two.a, "reminders?all=1"), "the name becomes the id, the rest kept");
    assert_eq!(resolved.operation, "list_reminders");
    assert_eq!(fleet.call_held(two.caller_a, &resolved).await, None, "and it is not held");

    assert!(fleet.call_resolved(two.caller_a, &reminders(&two.a)).await.is_none(), "an id is left as it is");
    assert!(fleet.call_resolved(two.caller_a, &reminders("Beta")).await.is_none(), "another project's name is left");
    assert!(fleet.call_held(two.caller_a, &reminders("Beta")).await.is_some(), "and stays held");
    assert!(fleet.call_resolved(two.caller_b, &by_name).await.is_none(), "Alpha's name is another project's to Beta's session");
    assert!(fleet.call_resolved(two.caller_a, &call("list_sessions", "GET", "/sessions".into(), None)).await.is_none(), "a path with no project is left");
}
