//! The claim, written before the code: **a Job can change its own copy of its workflow, lifecycles and rules,
//! the change reaches that Job at once and no other, the lanes mark it and the timeline says who made it, and
//! keeping it for every Job is a proposal that waits on the owner's Approve.**
//! `docs/practices/protocol.md`, *A Job's own copy*.
//!
//! A rule or a lifecycle a Job changed is kept for every Job one piece at a time, as a file in Kit within the
//! Job's repository, and waits on the owner's Approve on the Job's draft; nothing is written before.
//!
//! The first half is the rail's bookkeeping, pure. The second drives a Fleet with the `rail` workflow planted
//! as a file, so the Job's copy has a text to start from.

use std::sync::Arc;
use std::time::Duration;

use api::{Authoring, HostedSessions, Lifecycles, Next, Refusal};
use ipc::{
    AnswerWaiting, ChangeJobCopy, ChangeOrigin, ChangeSessionSteps, ChangeState, ChangedBy, CopyPieceKind, Event, JobCopy, KeepJobPiece,
    KeepJobWorkflow, PieceScope, ProposeWorkflowChange, SessionId, SetSessionWorkflow, SkipSessionStep, StepChange, WaitingSource,
    WorkflowId,
};
use store::{KeptPiece, PieceKind};
use testkit::FakeJudge;

use crate::session_host::Rig;
use crate::session_rail::{at, delivers, follows, on_the_rail, plan_step, record, ruled_on, told, workflow};
use crate::workflow_page::read;

// ---- Through a Fleet ----

/// The `rail` workflow as the file the repository holds.
pub const RAIL: &str = "version: 1\nworkflow_id: rail\nname: Rail\nsteps:\n  \
    - id: plan\n    label: \"Plan the change\"\n    instructions: \"Record the plan before editing.\"\n    evidence: {submitted: {type: plan}}\n    \
    mechanical_checks:\n      - { type: plan_recorded, min_tasks: 1 }\n    delivers: false\n    advance_gate: auto\n  \
    - id: implement\n    label: \"Implement\"\n    follows_plan: true\n    retry_limit: 2\n    \
    evidence: {submitted: {type: diff}}\n    mechanical_checks:\n      - { type: diff_nonempty }\n    delivers: false\n    \
    advance_gate: auto_if_judge_passes\n    judge_checks:\n      -\n        criteria:\n          \
    - criterion_id: c1\n            question: \"Does the reader stop at the end?\"\n            on_refusal: refuse\n  \
    - id: handoff\n    label: \"Hand off\"\n    delivers: true\n    advance_gate: auto\n";

/// A Fleet whose repository holds `rail` as a file, so a Job can copy it.
pub fn rigged() -> Rig {
    let rig = ruled_on(Arc::new(FakeJudge::with_no_objection()), workflow());
    let served = rig.fleet.repositories().serving(rig.manifest.as_str()).expect("served");
    served.catalogued(read(vec![config::Written::in_repository(crate::workflow_page::at("repo", "rail.json"), RAIL.to_string())]));
    rig
}

pub fn dispatch() -> StepChange {
    StepChange::Add {
        after: Some("plan".into()),
        id: None,
        label: "Dispatch".into(),
        about: Some("Starts a Job for each fix".into()),
        instructions: Some("Start one Job per fix and note its id.".into()),
        ends_on: Vec::new(),
    }
}

pub async fn change(rig: &Rig, id: &SessionId, change: StepChange) -> Result<JobCopy, Refusal> {
    rig.fleet.steps_changed(ChangeSessionSteps { session_id: id.clone(), change }).await
}

pub fn refused_with<T: std::fmt::Debug>(answer: &Result<T, Refusal>, code: &str) -> bool {
    matches!(answer, Err(Refusal::Unacceptable(why)) if why.code == code)
}

pub fn step_ids(copy: &JobCopy) -> Vec<&str> {
    copy.steps.iter().map(|one| one.id.as_str()).collect()
}

/// A second Job on the same workflow.
pub async fn another_on_the_rail(rig: &Rig) -> SessionId {
    let id = rig.start().await;
    Arc::clone(&rig.fleet)
        .set_session_workflow(SetSessionWorkflow { session_id: id.clone(), workflow: Some("rail".into()) })
        .await
        .expect("set");
    id
}

pub async fn says_of_copy(rig: &Rig) -> Vec<(String, Option<String>)> {
    rig.fleet.timeline().settled().await;
    rig.fleet
        .fleet_timeline(ipc::TimelineAsk::default())
        .await
        .expect("a timeline")
        .events
        .into_iter()
        .filter(|one| one.kind.as_wire() == "session.copy")
        .map(|one| (one.says, one.detail))
        .collect()
}

/// A step added first, named `id` where one is given, ending on `ends`.
pub fn added(label: &str, id: Option<&str>, ends: &[&str]) -> StepChange {
    StepChange::Add {
        after: None,
        id: id.map(str::to_string),
        label: label.into(),
        about: None,
        instructions: None,
        ends_on: ends.iter().map(|end| end.to_string()).collect(),
    }
}

// ---- Lifecycles and rules ----

pub const RULE: &str = "version: 1
rule_id: deploy_watch
name: Watch the deploy
scope: everywhere
when: { step_starts: plan }
do:
  - tracker_write: { move: in_progress, on: { held: ticket, in: todo } }
autonomy: acts
on_failure: { retries: 3, then: tell_agent }
";

/// The rule put in the copy the Job froze when it started.
pub async fn frozen_with_a_rule(rig: &Rig, id: &SessionId) {
    let piece = KeptPiece { kind: PieceKind::Rule, piece_id: "deploy_watch".into(), path: "/repo/.armada/rules/deploy_watch.yml".into(), text: RULE.into() };
    assert!(rig.fleet.store().lock().await.keep_job_copy_piece(id.as_str(), &piece).expect("kept"), "a Job freezes a copy when it starts");
}

pub fn rule_change(id: &SessionId, text: Option<&str>) -> ChangeJobCopy {
    ChangeJobCopy { session_id: id.clone(), kind: CopyPieceKind::Rule, id: "deploy_watch".into(), text: text.map(str::to_string) }
}

// ---- Keep for every Job, for a rule or a lifecycle ----

pub const TICKET: &str = "version: 1
lifecycle_id: ticket
name: Ticket
scope: everywhere
states:
  - { id: todo, label: To do, read: { tracker: [] } }
  - { id: closed, label: Closed, read: { tracker: [] } }
transitions:
  - { from: todo, to: closed }
ends: [closed]
";

pub fn keep_piece(id: &SessionId, kind: CopyPieceKind, piece: &str) -> KeepJobPiece {
    KeepJobPiece { session_id: id.clone(), kind, id: piece.into() }
}

/// What Kit holds in its folder for one kind of piece.
pub fn in_kit(rig: &Rig, folder: &str) -> Vec<std::path::PathBuf> {
    let mut files: Vec<_> = std::fs::read_dir(rig.fleet.kit_pieces(folder)).map(|found| found.flatten().map(|one| one.path()).collect()).unwrap_or_default();
    files.sort();
    files
}

/// The proposal on the Job's Needs-you list.
pub async fn proposal_waiting(rig: &Rig, id: &SessionId) -> Option<ipc::WaitingItem> {
    Arc::clone(&rig.fleet).get_session(id.clone()).await.expect("read").session.waiting_for.into_iter().find(|one| one.source == WaitingSource::Draft)
}

pub async fn answered(rig: &Rig, id: &SessionId, item: &str, choice: u32) -> Result<ipc::SessionRecord, Refusal> {
    Arc::clone(&rig.fleet)
        .answer_waiting(AnswerWaiting { session_id: id.clone(), item_id: item.to_string(), choice: Some(choice), text: None, mode: None, fixed: None, extras: Default::default() })
        .await
}

/// A Job holding `deploy_watch` that it changed, so there is something of its own to keep.
pub async fn changed_a_rule(rig: &Rig, id: &SessionId) {
    frozen_with_a_rule(rig, id).await;
    rig.fleet.piece_changed(rule_change(id, Some(&RULE.replace("retries: 3", "retries: 1")))).await.expect("changed");
}

/// The repository `keep_drafts.changed` named, once for each time the stream carries it in the next moments.
pub async fn keep_draft_events(watching: &mut api::Subscription) -> Vec<String> {
    let mut found = Vec::new();
    while let Ok(next) = tokio::time::timeout(Duration::from_millis(300), watching.next()).await {
        match next {
            Some(Next::Send(delivered)) => {
                if let Event::KeepDraftsChanged(told) = delivered.event {
                    found.push(told.manifest_id.as_str().to_string());
                }
            }
            other => panic!("the stream ended or dropped: {other:?}"),
        }
    }
    found
}
