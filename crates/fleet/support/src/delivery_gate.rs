//! The claim, written before the code: **a bug or feature Job is stopped at its start and asked how
//! the work is delivered, unless its first message already says, and the answer is kept on the Job.**
//! `docs/concepts/session/the-delivery-question.md`.

use std::sync::Arc;

use api::HostedSessions;
use ipc::{AnswerWaiting, DeliveryChoice, DismissWaiting, SessionId, SessionRecord, SetSessionWorkflow, WaitingItem, WaitingSource};
use testkit::FakeJudge;

use crate::session_host::{eventually, rig_fitted, Rig};
use fleet::session_host::delivering::{delivery_of, named_delivery};

pub const WORKFLOW: &str = "version: 1\nworkflow_id: gate\nname: Gate\nsteps:\n  \
    - id: plan\n    label: \"Plan the change\"\n    instructions: \"Record the plan before editing.\"\n    asks_delivery: true\n    \
    evidence: {submitted: {type: plan}}\n    mechanical_checks:\n      - { type: plan_recorded, min_tasks: 1 }\n    delivers: false\n    advance_gate: auto\n  \
    - id: handoff\n    label: \"Hand off\"\n    delivers: true\n    advance_gate: auto\n";

pub fn workflow() -> config::ResolvedWorkflow {
    let def = config::WorkflowDef::parse(std::path::Path::new("gate.yml"), WORKFLOW, &config::Roster::offering_nothing())
        .unwrap_or_else(|refused| panic!("the fixture did not parse: {refused}"));
    config::ResolvedWorkflow::resolve(&def, &crate::daemon::manifest())
        .unwrap_or_else(|refused| panic!("the fixture did not resolve: {refused}"))
}

pub fn rig() -> Rig {
    let workflow = workflow();
    rig_fitted(|fittings| {
        fittings.judge = Arc::new(FakeJudge::with_no_objection());
        fittings.starting().workflows = crate::daemon::one(workflow);
    })
}

pub async fn on_the_rail(rig: &Rig, first: &str) -> SessionId {
    fleet::timeline::keep_timeline(Arc::clone(&rig.fleet));
    fleet::rail_following::keep_the_rail(Arc::clone(&rig.fleet));
    let id = rig.start().await;
    rig.send(&id, first).await;
    rig.stand_in.init(0);
    Arc::clone(&rig.fleet)
        .set_session_workflow(SetSessionWorkflow { session_id: id.clone(), workflow: Some("gate".into()) })
        .await
        .expect("set");
    id
}

pub async fn record(rig: &Rig, id: &SessionId) -> SessionRecord {
    Arc::clone(&rig.fleet).get_session(id.clone()).await.expect("read").session
}

pub async fn question(rig: &Rig, id: &SessionId) -> Option<WaitingItem> {
    record(rig, id).await.waiting_for.into_iter().find(|one| one.source == WaitingSource::Delivery)
}

pub fn told(rig: &Rig, containing: &str) -> usize {
    rig.stand_in.process(0).sent.lock().unwrap().iter().filter(|line| line.contains(containing)).count()
}

pub async fn answered(rig: &Rig, id: &SessionId, choice: u32) {
    eventually(|| async { question(rig, id).await.is_some() }).await;
    Arc::clone(&rig.fleet)
        .answer_waiting(AnswerWaiting { session_id: id.clone(), item_id: "delivery".into(), choice: Some(choice), text: None, mode: None, fixed: None, extras: Default::default() })
        .await
        .expect("answered");
}
