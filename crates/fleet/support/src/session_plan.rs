//! The claim, written before the code: **a Session records a plan, the person approves it or marks
//! changes on it, and Fleet reads how far it got from what it saw, never from what the agent says.**
//! `docs/concepts/session.md`, *The plan* and *Who touched which file*.

use std::sync::Arc;

use adapter_traits::{CallDetail, DroneEvent};
use api::{HostedSessions, Refusal, Sessions};
use ipc::{
    ApprovePlan, DismissWaiting, PlanGroupInput, PlanMark, PlanSketchInput, PlanTaskInput, PlanTaskState, RecordPlan,
    ReportedTask, ReportedTaskStatus, SendPlanChanges, SessionFact, SessionId, SessionRecord, SessionReport,
    SessionRow, TouchAct, WaitingSource,
};

use crate::session_host::{eventually, rig_placing, Rig};
use fleet::session_host::Heard;

pub fn group(id: Option<&str>, title: &str, agent: &str, paths: &[&str], tasks: &[(Option<&str>, &str)]) -> PlanGroupInput {
    PlanGroupInput {
        sketches: Vec::new(),
        id: id.map(String::from),
        title: title.to_string(),
        agent: agent.to_string(),
        paths: paths.iter().map(|one| one.to_string()).collect(),
        issue: None,
        gives: None,
        look: None,
        preview: false,
        lands_in: None,
        own_job: false,
        gate: Default::default(),
        tasks: tasks.iter().map(|(id, title)| PlanTaskInput { id: id.map(String::from), title: title.to_string() }).collect(),
    }
}

pub fn plan(session: &SessionId, groups: Vec<PlanGroupInput>) -> RecordPlan {
    RecordPlan {
        headline: None,
        you_see: None,
        sketches: Vec::new(),
        summary: "You get a plan.".into(),
        groups,
        sketch: None,
        walk: None,
        ask_again: false,
        session_id: Some(session.clone()),
    }
}

/// Two groups: the store's and Fleet's.
pub fn first(session: &SessionId) -> RecordPlan {
    plan(
        session,
        vec![
            group(None, "Store", "rust-engineer", &["crates/store"], &[(None, "Add the tables"), (None, "Add the migration")]),
            group(None, "Fleet", "rust-engineer", &["crates/fleet"], &[(None, "Record it")]),
        ],
    )
}

pub fn scene(second: &str) -> String {
    format!(
        r#"{{"nodes":[{{"id":"a","kind":"box","x":0,"y":0,"title":"Store"}},{{"id":"b","kind":"box","x":300,"y":0,"title":"{second}"}}],"edges":[{{"id":"e1","from":"a","to":"b","label":"rows"}}]}}"#
    )
}

pub fn sketch(title: &str, scene: &str) -> PlanSketchInput {
    ipc::decode("a plan sketch", format!(r#"{{"title":"{title}","scene":{scene}}}"#).as_bytes()).unwrap()
}

pub async fn recorded(rig: &Rig, groups: RecordPlan) -> SessionRecord {
    rig.fleet.record_plan(None, groups, false).await.expect("recorded")
}

/// A hosted Session with a process running, so what Fleet tells it can be read off the process.
pub async fn running(rig: &Rig) -> SessionId {
    let id = rig.start().await;
    rig.send(&id, "plan it").await;
    rig.stand_in.init(0);
    id
}

pub fn told(rig: &Rig, containing: &str) -> usize {
    rig.stand_in.process(0).sent.lock().unwrap().iter().filter(|line| line.contains(containing)).count()
}

pub async fn read(rig: &Rig, id: &SessionId) -> SessionRecord {
    Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session
}

pub fn task(text: &str, status: ReportedTaskStatus) -> ReportedTask {
    ReportedTask { id: text.to_string(), text: text.to_string(), status, by: None }
}

pub async fn tasks(rig: &Rig, id: &SessionId, list: Vec<ReportedTask>) -> SessionRecord {
    let harness = read(rig, id).await.harness;
    rig.fleet
        .report_session(SessionReport { harness, session_id: id.clone(), fact: SessionFact::Tasks { tasks: list } })
        .await
        .expect("a report is kept")
}

pub fn states(record: &SessionRecord) -> Vec<(String, PlanTaskState, bool)> {
    record.plan.iter().flat_map(|p| &p.groups).flat_map(|g| &g.tasks).map(|t| (t.text.clone(), t.state, t.seen)).collect()
}

pub fn edit(path: &str) -> DroneEvent {
    DroneEvent::Called { tool: testkit::EDITS.into(), call: "toolu_1".into(), detail: CallDetail::of(path) }
}

use PlanTaskState::{Done, HandedIn, Open, Working};
use ReportedTaskStatus::{Completed, InProgress, Pending};

/// A hosted stream, as the process says it: the agent's line that starts a subagent, and the
/// subagent's own, which names that call as its parent.
pub const SPAWNING: &str = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"toolu_77","name":"Agent","input":{"subagent_type":"rust-engineer","description":"store"}}]}}"#;
pub const INSIDE: &str = r#"{"type":"assistant","parent_tool_use_id":"toolu_77","message":{"content":[{"type":"tool_use","id":"toolu_78","name":"Write","input":{"file_path":"crates/store/src/plan.rs"}}]}}"#;
