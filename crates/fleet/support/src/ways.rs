//! How the owner works with Jobs reaches a Job by mechanism: the note every Job starts with and every
//! helper is briefed with, the note told to a running Job when he changes it, a question with no options
//! sent back when he answers by buttons, `all_done` held until a picture is shown when he looks, and the
//! block a plan step ends with. Each is Fleet's, so none rests on a Job choosing to read a list.

use std::collections::BTreeMap;
use std::sync::Arc;

use api::{Sessions, Settings};
use config::ResolvedWorkflow;
use core_model::WorkflowId;
use ipc::{
    AllDone, AnswerWith, LookQuestions, LookResults, Preferences, ReadResults, SavePreference, SessionId, SetWaitingFor,
    TakeIn, WaitingAct, WaitingActKind, WaitingInput, WaitingOption,
};
use store::{AttachmentState, Holder, KeptAttachment};

use crate::rule_acting::notices_in;
use crate::session_host::{eventually, rig_placing, Rig};
use fleet::session_host::proposing::workflow_words;
use fleet::ways;

pub fn prefs(take_in: TakeIn, answer_with: AnswerWith) -> Preferences {
    Preferences { take_in, answer_with, ..Preferences::default() }
}

pub async fn save(rig: &Rig, name: &str, word: &str) {
    rig.fleet
        .save_preference_now(SavePreference { name: name.into(), value: false, text: Some(word.into()) })
        .await
        .unwrap_or_else(|why| panic!("{name} {word}: {why:?}"));
}

/// A Job with a process running, as one is once it has been written to.
pub async fn running(rig: &Rig) -> SessionId {
    let id = rig.start().await;
    rig.send(&id, "go").await;
    eventually(|| async { rig.stand_in.process_of(id.as_str()).is_some() }).await;
    id
}

pub fn question(id: &str, options: usize) -> WaitingInput {
    WaitingInput {
        id: id.into(),
        text: "Which way?".into(),
        act: None,
        options: (0..options).map(|n| WaitingOption { label: format!("Way {n}"), description: None, picture: None }).collect(),
        approves: false,
        steps: Vec::new(),
        artifact: None,
    }
}

pub fn listing(id: &SessionId, items: Vec<WaitingInput>) -> SetWaitingFor {
    SetWaitingFor { items, session_id: Some(id.clone()) }
}

pub fn done(id: &SessionId) -> AllDone {
    AllDone { session_id: Some(id.clone()), summary: None }
}

pub async fn shown(rig: &Rig, id: &SessionId, target: &str, detail: &[(&str, &str)]) {
    let now = rig.fleet.now().as_str().to_string();
    let artifact = KeptAttachment {
        holder: Holder::session(id.as_str()),
        kind: "artifact".into(),
        manifest_id: rig.manifest.as_str().to_string(),
        target: target.into(),
        state: AttachmentState::Standing,
        detail: detail.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect::<BTreeMap<_, _>>(),
        since: now.clone(),
        changed_at: now,
    };
    rig.fleet.store().lock().await.attach(&artifact, false).expect("kept");
}

/// Marks the Job a Side Job, as `start_side_job` keeps it.
pub async fn made_side_job(rig: &Rig, id: &SessionId) {
    let mut store = rig.fleet.store().lock().await;
    let mut hosting = store.hosting(id.as_str()).unwrap().expect("hosted");
    hosting.side_job = true;
    store.keep_hosting(&hosting).unwrap();
}

// ------------------------------------------------------------------ 5: plan talks in workflows

pub fn workflow() -> BTreeMap<WorkflowId, ResolvedWorkflow> {
    let def = config::WorkflowDef::parse(
        std::path::Path::new("fixture.yml"),
        "version: 1\nworkflow_id: feature\nname: feature\nsteps:\n  \
         - id: propose\n    label: Propose\n    delivers: false\n    advance_gate: auto\n    gate: plan_approved\n    \
         instructions: |\n      Say what you will build.\n  \
         - id: shape\n    label: Shape\n    delivers: false\n    advance_gate: auto\n    gate: sketch_approved\n  \
         - id: plan\n    label: Plan\n    delivers: false\n    advance_gate: auto\n    evidence: {submitted: {type: plan}}\n    mechanical_checks:\n      - { type: plan_recorded }\n  \
         - id: build\n    label: Build\n    delivers: false\n    advance_gate: auto\n    instructions: Write the code.\n  \
         - id: walk\n    label: Walk\n    delivers: false\n    advance_gate: auto\n    gate: walk_approved\n  \
         - id: land\n    label: Land\n    delivers: true\n    advance_gate: auto\n",
        &config::Roster::offering_nothing(),
    )
    .unwrap_or_else(|refused| panic!("the fixture workflow did not parse: {refused}"));
    let manifest = config::Manifest::parse(std::path::Path::new("fixture-armada.yml"), "version: 1\nid: 01FIXTUREMANIFEST\n")
        .expect("the fixture manifest parses");
    let resolved = ResolvedWorkflow::resolve(&def, &manifest).unwrap_or_else(|refused| panic!("the fixture workflow did not resolve: {refused}"));
    [(resolved.id().clone(), resolved)].into_iter().collect()
}
