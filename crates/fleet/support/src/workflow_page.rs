//! What the Workflows page asks of Fleet beside a definition's text: each step's words and what ends it;
//! and a copy deleted or reset to Armada's. The decision of 27 Oct 2026, "A feature Job walks before it tests".
//!
//! What a delete removes and a reset writes is the composition root's and is tested there against real
//! files (`armada::tests::authoring`). What is Fleet's is which copies it will touch at all, the words of
//! a refusal, and that it reads again before answering.

use std::path::PathBuf;
use std::sync::Arc;

use axum::http::StatusCode;

use fleet::repositories::{Catalogued, SavedWorkflow, WorkflowNotRemoved, WorkflowNotSaved};
use crate::http::call;
use crate::repositories::{a_fleet_reading, code, served, Fixture, Planted};
use fleet::test_support::tmp::TempDir;

/// Propose waits for a reply, Plan records the plan, Walk is walked or passed over, Deliver merges.
pub const STAGED: &str = "version: 1\nworkflow_id: staged\nname: staged\nsteps:
  - id: propose
    label: Propose
    instructions: \"Say what you took the request to mean.\"
    awaits_reply: true
    evidence: {submitted: {type: diff}}
    delivers: false
    advance_gate: auto
  - id: plan
    label: Plan
    records_plan: true
    evidence: {submitted: {type: diff}}
    mechanical_checks:
      - {type: plan_recorded, min_tasks: 1}
    delivers: false
    advance_gate: auto
  - id: walk
    label: Walk
    instructions: \"Show the mock.\"
    walks: true
    evidence: {submitted: {type: diff}}
    delivers: false
    advance_gate: auto
  - id: deliver
    label: Deliver
    evidence: {submitted: {type: diff}}
    delivers: true
    advance_gate: auto
";

pub fn at(place: &str, file: &str) -> PathBuf {
    PathBuf::from(format!("/{place}/workflows/{file}"))
}

/// The three places read: Armada's carried set, then whatever `written` adds.
pub fn read(written: Vec<config::Written>) -> Catalogued {
    let mut all = config::carried();
    all.extend(written);
    let (workflows, left_out, files) = config::Catalogue::of(all, &config::Roster::of(["haiku", "sonnet", "opus"]))
        .resolve(&crate::daemon::manifest())
        .into_parts();
    let said: Vec<String> = left_out.iter().map(ToString::to_string).collect();
    assert!(said.is_empty(), "the fixture's definitions are all held: {said:?}");
    Catalogued { workflows, left_out: left_out.iter().map(fleet::wire::left_out_workflow).collect(), files }
}

/// A Fleet that holds `written` over what Armada carries.
pub async fn holding(written: Vec<config::Written>) -> (TempDir, Arc<Planted>, Arc<Fixture>, axum::Router) {
    let home = TempDir::new();
    let planted = Arc::new(Planted::nothing());
    let fleet = Arc::new(a_fleet_reading(&home, &planted));
    let app = served(&fleet);
    planted.will_read(read(written));
    fleet.workflows_changed(&home.path().to_string_lossy());
    (home, planted, fleet, app)
}

pub fn staged_in_repository() -> Vec<config::Written> {
    vec![config::Written::in_repository(at("repo", "staged.json"), STAGED.to_string())]
}

pub async fn steps(app: &axum::Router, query: &str) -> (StatusCode, Vec<u8>) {
    call(app, "GET", &format!("/workflows/steps?{query}"), "").await
}

pub fn decoded(body: &[u8]) -> ipc::WorkflowSteps {
    ipc::decode("steps", body).expect("a workflow's steps")
}

pub fn carried_id(id: &str) -> core_model::WorkflowId {
    core_model::WorkflowId::carried(core_model::Ulid::carried(id))
}
