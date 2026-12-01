//! The claim, written before the code: **Fleet reads the step a Session is on from what it observed and
//! tells the agent nothing of it. Nothing blocks.**
//! `docs/concepts/session.md`, *The rail*.
//!
//! The first half is the rules, pure. The second drives a Fleet with a workflow and the judge test double.

use std::sync::Arc;

use adapter_traits::{CallDetail, DroneEvent};
use api::{HostedSessions, Refusal, Sessions};
use core_model::{CriterionId, JudgeCriterion, OnRefusal, StepEnd};
use ipc::{
    ApprovePlan, PlanGroupInput, PlanTaskInput, RecordPlan, SessionFact, SessionId, SessionRecord, SessionReport,
    SetSessionWorkflow,
};
use testkit::FakeJudge;

use crate::session_host::{eventually, rig_fitted, Rig};
use fleet::rail::{self, Facts, Fit, RailStep};
use fleet::rail_ends;

// ---- The rules ----

/// What the Judge was asked. The proposer reads a Session's first message through the same client, and is
/// not a Judge's question.
pub fn asked_of(judge: &FakeJudge) -> Vec<String> {
    judge.asked().into_iter().filter(|one| !one.starts_with("You are deciding what kind of work")).collect()
}

pub fn criterion() -> JudgeCriterion {
    JudgeCriterion {
        criterion_id: CriterionId::new("c1"),
        question: "Does the reader stop at the end?".into(),
        on_refusal: OnRefusal::Ask,
    }
}

pub fn step(label: &str) -> RailStep {
    RailStep {
        id: label.to_lowercase().replace(' ', "_"),
        label: label.into(),
        about: None,
        instructions: None,
        records_plan: false,
        plan_unasked: false,
        follows_plan: false,
        delivers: false,
        asks_delivery: false,
        walks: false,
        previews: false,
        ends_on: Vec::new(),
        gate: core_model::StepGate::None,
        criteria: Vec::new(),
        fit: None,
        tabs: Vec::new(),
    }
}

pub fn plan_step() -> RailStep {
    RailStep { records_plan: true, ..step("Plan the change") }
}

pub fn follows(label: &str) -> RailStep {
    RailStep { follows_plan: true, criteria: vec![criterion()], ..step(label) }
}

pub fn delivers(label: &str) -> RailStep {
    RailStep { delivers: true, ..step(label) }
}

pub fn fitted(label: &str, fit: Fit) -> RailStep {
    RailStep { fit: Some(fit), ..step(label) }
}

pub fn approved() -> Facts {
    Facts { plan_approved: true, ..Facts::default() }
}

pub fn at(steps: &[RailStep], facts: Facts) -> Option<usize> {
    rail::current(steps, &facts)
}

/// A workflow this repository ships, as the rail reads it.
pub fn shipped(file: &str, text: &str) -> Vec<RailStep> {
    let def = config::WorkflowDef::parse(std::path::Path::new(file), text, &config::Roster::offering_nothing())
        .unwrap_or_else(|refused| panic!("{file} did not parse: {refused}"));
    let resolved = config::ResolvedWorkflow::resolve(&def, &crate::daemon::manifest())
        .unwrap_or_else(|refused| panic!("{file} did not resolve: {refused}"));
    rail::steps_of(&resolved)
}

// ---- A step that previews ----

/// A previewing step as `steps_of` reads one: gated `you_approved`, so his Approve is what it lists as its end.
pub fn previewing(label: &str) -> RailStep {
    RailStep { previews: true, gate: core_model::StepGate::YouApproved, ends_on: vec![StepEnd::YouApproved], ..step(label) }
}

pub fn looked_good(at: usize) -> fleet::rail_lifecycle::StepBits {
    fleet::rail_lifecycle::StepBits::of([at])
}

// ---- Through a Fleet ----

pub const REQUEST: &str = "the log reader drops the last line of every file";

pub fn workflow() -> config::ResolvedWorkflow {
    let text = "version: 1\nworkflow_id: rail\nname: Rail\nsteps:\n  \
        - id: plan\n    label: \"Plan the change\"\n    instructions: \"Record the plan before editing.\"\n    tabs: [plan, qa, now]\n    evidence: {submitted: {type: plan}}\n    \
        mechanical_checks:\n      - { type: plan_recorded, min_tasks: 1 }\n    delivers: false\n    advance_gate: auto\n  \
        - id: implement\n    label: \"Implement\"\n    follows_plan: true\n    retry_limit: 2\n    \
        evidence: {submitted: {type: diff}}\n    mechanical_checks:\n      - { type: diff_nonempty }\n    delivers: false\n    \
        advance_gate: auto_if_judge_passes\n    judge_checks:\n      -\n        criteria:\n          \
        - criterion_id: c1\n            question: \"Does the reader stop at the end?\"\n            on_refusal: refuse\n  \
        - id: handoff\n    label: \"Hand off\"\n    delivers: true\n    advance_gate: auto\n";
    let def = config::WorkflowDef::parse(std::path::Path::new("rail.yml"), text, &config::Roster::offering_nothing())
        .unwrap_or_else(|refused| panic!("the fixture did not parse: {refused}"));
    config::ResolvedWorkflow::resolve(&def, &crate::daemon::manifest())
        .unwrap_or_else(|refused| panic!("the fixture did not resolve: {refused}"))
}

pub fn ruled_on(judge: Arc<FakeJudge>, workflow: config::ResolvedWorkflow) -> Rig {
    rig_fitted(|fittings| {
        fittings.judge = judge;
        fittings.starting().workflows = crate::daemon::one(workflow);
    })
}

pub fn ruled(judge: Arc<FakeJudge>) -> Rig {
    rig_fitted(|fittings| {
        fittings.judge = judge;
        fittings.starting().workflows = crate::daemon::one(workflow());
    })
}

pub async fn record(rig: &Rig, id: &SessionId) -> SessionRecord {
    Arc::clone(&rig.fleet).get_session(id.clone()).await.expect("read").session
}

/// A Session on the workflow with its process running, and the rail watching.
pub async fn on_the_rail(rig: &Rig) -> SessionId {
    fleet::timeline::keep_timeline(Arc::clone(&rig.fleet));
    fleet::rail_following::keep_the_rail(Arc::clone(&rig.fleet));
    let id = rig.start().await;
    rig.send(&id, REQUEST).await;
    rig.stand_in.init(0);
    Arc::clone(&rig.fleet)
        .set_session_workflow(SetSessionWorkflow { session_id: id.clone(), workflow: Some("rail".into()) })
        .await
        .expect("set");
    id
}

pub fn plan(id: &SessionId) -> RecordPlan {
    RecordPlan {
        headline: None,
        you_see: None,
        sketches: Vec::new(),
        summary: "You get a plan.".into(),
        groups: vec![PlanGroupInput {
            sketches: Vec::new(),
            id: None,
            title: "Reader".into(),
            agent: "rust-engineer".into(),
            paths: vec!["crates/reader".into()],
            issue: None,
            gives: None,
            look: None,
            preview: false,
            lands_in: None,
            own_job: false,
            gate: Default::default(),
            tasks: vec![PlanTaskInput { id: None, title: "Stop at the end".into() }],
        }],
        sketch: None,
        walk: None,
        ask_again: false,
        session_id: Some(id.clone()),
    }
}

pub async fn approved_plan(rig: &Rig, id: &SessionId) {
    approved_plan_saying(rig, id, false).await;
}

/// As [`approved_plan`], the agent saying `seen`: the person would see the change.
pub async fn approved_plan_saying(rig: &Rig, id: &SessionId, seen: bool) {
    rig.fleet.record_plan(None, plan(id), seen).await.expect("recorded");
    Arc::clone(&rig.fleet).approve_plan(ApprovePlan { session_id: id.clone(), version: 1 }).await.expect("approved");
}

pub fn edit(path: &str) -> DroneEvent {
    DroneEvent::Called { tool: testkit::EDITS.into(), call: "toolu_1".into(), detail: CallDetail::of(path) }
}

pub fn told(rig: &Rig, containing: &str) -> usize {
    rig.stand_in.process(0).sent.lock().unwrap().iter().filter(|line| line.contains(containing)).count()
}

pub async fn says_of_steps(rig: &Rig) -> Vec<String> {
    rig.fleet.timeline().settled().await;
    rig.fleet
        .fleet_timeline(ipc::TimelineAsk::default())
        .await
        .expect("a timeline")
        .events
        .into_iter()
        .filter(|one| one.kind.as_wire() == "session.step")
        .map(|one| one.says)
        .collect()
}

// ---- Switched off ----

pub fn workflows_switched(rig: &Rig, on: bool) -> impl std::future::Future<Output = ()> + '_ {
    let save = ipc::SaveSettings {
        changes: std::collections::BTreeMap::from([("features.workflows".to_string(), Some(ipc::SettingValue::Bool(on)))]),
    };
    async move {
        api::Settings::save_settings(rig.fleet.as_ref(), save).await.expect("saved");
    }
}

// ---- A step held by its gate ----

/// A step with no anchor, gated on `gate`: how `oversee`, `summarise` and `implement` read in the shipped workflows.
pub fn gated(label: &str, gate: core_model::StepGate) -> RailStep {
    RailStep { gate, ..step(label) }
}

/// The first step, as `steps_of` reads a plan step once PR 3955 lands; here it says so itself.
pub fn recording(label: &str) -> RailStep {
    RailStep { records_plan: true, gate: core_model::StepGate::PlanApproved, ..step(label) }
}

// ---- Work ahead of a step ----

/// A step gated `you_approved`, as `steps_of` reads it: his Approve is also what it lists as its end.
pub fn pressed(label: &str) -> RailStep {
    RailStep { gate: core_model::StepGate::YouApproved, ends_on: vec![StepEnd::YouApproved], ..step(label) }
}
