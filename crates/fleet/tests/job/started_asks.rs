//! **What a Job below asks him joins its starter's queue**, after the starter's own and marked with the Job that asks
//! it, and a Job started `apart` is below nobody, so its asks stay on its own row. The owner, 1 Dec 2026.
//! `docs/concepts/session/a-job-that-started-jobs.md`, *A child's asks in its starter's queue*.

use std::sync::Arc;

use api::{HostedSessions, Sessions};
use ipc::{AnswerWaiting, SetWaitingFor, StartAnotherSession, StartedAct, StartedCommand, WaitingAct, WaitingActKind, WaitingInput, WaitingSource};

use fleet::session_host::needs_first::WHY_STARTED;
use fleet_support::agent_starts::{begins, caller};

use crate::started_jobs::{a_tree, command, placing_rig, RigStartedJobs};

/// An ask he answers at once wherever it is raised: a command only he can run.
fn a_command(id: &str) -> WaitingInput {
    WaitingInput {
        id: id.into(),
        text: format!("Run {id}"),
        act: Some(WaitingAct { kind: WaitingActKind::Run, target: format!("scripts/{id}"), on: None }),
        options: Vec::new(),
        approves: false,
        steps: Vec::new(),
        artifact: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
    }
}

#[tokio::test]
async fn a_childs_ask_stands_in_its_starters_queue_after_the_starters_own_marked_with_the_child() {
    let (rig, top, _children, grandchild, _great) = a_tree().await;
    rig.fleet.waiting_for(None, SetWaitingFor { session_id: Some(top.clone()), items: vec![a_command("mine")] }).await.expect("raised");
    rig.fleet.waiting_for(None, SetWaitingFor { session_id: Some(grandchild.clone()), items: vec![a_command("theirs")] }).await.expect("raised");

    let needs = rig.fleet.needs_you_read(None, Some(top.clone())).await.expect("read");
    let own = rig.record(&top).await.waiting_for;
    let last_own = own.iter().map(|one| one.order).max().expect("the starter's own asks");
    let theirs = needs.started.iter().find(|one| one.item.id == "theirs").expect("the grandchild's ask is in the queue");
    assert_eq!(theirs.from.session_id, grandchild, "marked with the Job that asks it");
    assert_eq!(theirs.from.title, "Grandchild");
    assert!(theirs.item.order > last_own, "after the starter's own: {} after {last_own}", theirs.item.order);
    assert_eq!(theirs.item.why, WHY_STARTED);
    let orders: Vec<u32> = needs.started.iter().map(|one| one.item.order).collect();
    assert!(orders.windows(2).all(|pair| pair[0] < pair[1]), "placed one after another: {orders:?}");
    // A held Job's start card is already the starter's Press Start, or its own starter's, so it is not asked twice.
    assert!(!needs.started.iter().any(|one| one.item.source == WaitingSource::FirstMessage), "{:?}", needs.started);

    let rows: Vec<(String, Option<String>)> = needs
        .sections
        .iter()
        .flat_map(|section| section.rows.iter())
        .map(|row| (row.id.clone(), row.from.as_ref().map(|from| from.session_id.as_str().to_string())))
        .collect();
    let mine = rows.iter().position(|(id, from)| id == "mine" && from.is_none()).unwrap_or_else(|| panic!("his own row: {rows:?}"));
    let child = rows.iter().position(|(id, from)| id == "theirs" && from.as_deref() == Some(grandchild.as_str())).unwrap_or_else(|| panic!("the child's row: {rows:?}"));
    assert!(mine < child, "the starter's own row first: {rows:?}");
}

#[tokio::test]
async fn a_job_started_apart_has_no_starter_and_its_asks_stay_off_the_starters_queue() {
    let rig = placing_rig();
    let top = rig.an_agent().await;
    let start = StartAnotherSession { apart: true, ..begins(&rig, "Unrelated", "Fix the reader.") };
    let apart = Arc::clone(&rig.fleet).start_another_session(caller(), start).await.expect("started").session_id;

    let record = rig.record(&apart).await;
    assert!(!record.attachments.iter().any(|one| one.kind == "started_by"), "no starter: {:?}", record.attachments);
    assert!(!rig.record(&top).await.attachments.iter().any(|one| one.kind == "started_to" && one.target == apart.as_str()));
    assert!(rig.listed_children().await.jobs.is_empty(), "in no tree");

    rig.fleet.waiting_for(None, SetWaitingFor { session_id: Some(apart.clone()), items: vec![a_command("theirs")] }).await.expect("raised");
    assert!(rig.items(&apart).await.contains(&"theirs".to_string()), "on its own row");
    let needs = rig.fleet.needs_you_read(None, Some(top.clone())).await.expect("read");
    assert!(needs.started.is_empty(), "{:?}", needs.started);
    assert!(!needs.sections.iter().flat_map(|section| section.rows.iter()).any(|row| row.from.is_some() || row.id == "theirs"));

    let grouped = StartAnotherSession { apart: true, group: Some("g1".into()), ..begins(&rig, "Grouped", "Go.") };
    let refused = Arc::clone(&rig.fleet).start_another_session(caller(), grouped).await;
    assert!(format!("{:?}", refused.expect_err("refused")).contains("fleet.agent_start_apart_group"));
}

#[tokio::test]
async fn answering_a_childs_ask_from_its_starters_queue_closes_it_on_the_child() {
    let (rig, top, _children, grandchild, _great) = a_tree().await;
    let which = WaitingInput { text: "Which side goes first?".into(), act: None, options: vec![ipc::WaitingOption { label: "Left".into(), description: None, picture: None }], ..a_command("which") };
    rig.fleet.waiting_for(None, SetWaitingFor { session_id: Some(grandchild.clone()), items: vec![which] }).await.expect("raised");
    // A question waits on the Job above first; passed up, it is his.
    let passed = rig.commanded(vec![StartedCommand { item_id: Some("which".into()), ..command(&grandchild, StartedAct::PassUp) }]).await;
    passed[0].as_ref().expect("passed up");

    let needs = rig.fleet.needs_you_read(None, Some(top.clone())).await.expect("read");
    let ask = needs.started.iter().find(|one| one.item.id == "which").expect("in the starter's queue").clone();
    let said = AnswerWaiting { session_id: ask.from.session_id.clone(), item_id: ask.item.id.clone(), choice: Some(0), text: None, mode: None, fixed: None, extras: Default::default() };
    Arc::clone(&rig.fleet).answer_waiting(said).await.expect("answered");

    assert!(!rig.items(&grandchild).await.contains(&"which".to_string()), "closed on the child");
    let record = rig.record(&grandchild).await;
    let kept = record.answers.iter().find(|one| one.item == "which").expect("kept as the child's answer");
    assert_eq!(kept.by_job, None, "his answer, not a Job's");
    let needs = rig.fleet.needs_you_read(None, Some(top)).await.expect("read");
    assert!(!needs.started.iter().any(|one| one.item.id == "which"), "gone from the starter's queue");
}
