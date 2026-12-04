//! What a project lets its Jobs change on its board, written before the code: **each kind is `ask`, `add` or `off`;
//! `ask` holds the change for his Approve, `add` writes it at once and says so, `off` refuses it with the setting named
//! and where he changes it. A project that says nothing asks for every kind but noting a decision, which goes on at
//! once.** A decision settled drops every proposal still held for it, and each Job that held one is told.
//! `docs/practices/protocol/projects.md`, *What a Job proposes*.

use std::sync::Arc;

use api::{ProjectBoards, Projects};
use ipc::{BoardBlock, BoardLayout, JobsMay, JobsMayChangeSet, NoteDecision, ProposeProjectBoard, ReadProjectBoard, ResolvedJobsMayChange, SessionId, SettleDecision};

use fleet_support::agent_starts::{eventually_told, rig, Rig};
use fleet_support::feature_library::an_agent_for;
use fleet_support::projects::code_of;
use fleet_support::projects_kept::file;

use crate::board_proposals::{a_job_in_a_project, command, pin, proposal_items};

/// The project's values as they stand, with `jobs` for what Jobs may change.
async fn letting(rig: &Rig, project: &str, jobs: JobsMayChangeSet) {
    let kept = rig.fleet.list_projects().await.expect("listed").projects.into_iter().find(|one| one.id == project).and_then(|one| one.values);
    let values = ipc::ValuesSet { jobs_may_change: Some(jobs), ..kept.unwrap_or_default() };
    rig.fleet.edit_project(project.to_string(), ipc::EditProject { values: Some(values), ..ipc::EditProject::default() }).await.expect("kept");
}

fn layout(view: &str) -> BoardLayout {
    BoardLayout { blocks: vec![BoardBlock { kind: "needs".to_string(), x: 0, y: 0, w: 3, h: 2, view: view.to_string() }] }
}

fn propose_layout(job: &SessionId, view: &str) -> ProposeProjectBoard {
    ProposeProjectBoard { session_id: Some(job.clone()), layout: layout(view) }
}

#[tokio::test]
async fn a_project_that_says_nothing_asks_for_every_kind_but_noting() {
    let rig = rig(None);
    let (project, _) = a_job_in_a_project(&rig).await;

    let resolved = rig.fleet.get_values(Some(project.clone()), None).await.expect("resolved").jobs_may_change.expect("a project's");
    let shipped = ResolvedJobsMayChange { layout: JobsMay::Ask, metrics: JobsMay::Ask, pinned: JobsMay::Ask, noting: JobsMay::Add, settling: JobsMay::Ask };
    assert_eq!(resolved, shipped);
    let written = std::fs::read_to_string(file(&rig.home, &project)).expect("its file");
    assert!(!written.contains("jobs_may_change"), "nothing is written for it: {written}");

    letting(&rig, &project, JobsMayChangeSet { pinned: Some(JobsMay::Off), ..JobsMayChangeSet::default() }).await;
    let resolved = rig.fleet.get_values(Some(project.clone()), None).await.expect("resolved").jobs_may_change.expect("a project's");
    assert_eq!(resolved, ResolvedJobsMayChange { pinned: JobsMay::Off, ..shipped }, "a kind it names, the rest as shipped");
    let set = rig.fleet.list_projects().await.expect("listed").projects.into_iter().find(|one| one.id == project).and_then(|one| one.values).expect("values");
    assert_eq!(set.jobs_may_change, Some(JobsMayChangeSet { pinned: Some(JobsMay::Off), ..JobsMayChangeSet::default() }), "kept only as named");
    let written = std::fs::read_to_string(file(&rig.home, &project)).expect("its file");
    assert!(written.contains("jobs_may_change") && written.contains("opus"), "kept in its file beside its values: {written}");
}

#[tokio::test]
async fn a_pinned_command_is_held_added_or_refused_as_the_project_says() {
    let rig = rig(None);
    let (project, job) = a_job_in_a_project(&rig).await;

    let held = rig.fleet.propose_pinned_command(None, pin(&job, command(&rig, "seed", "make seed"))).await.expect("held");
    assert!(!held.applied, "ask holds it");
    assert_eq!(rig.fleet.list_board_proposals(project.clone()).await.expect("listed").proposals.len(), 1);
    assert!(rig.fleet.list_pinned_commands(project.clone()).await.expect("listed").commands.is_empty(), "nothing pinned before he approves");
    Arc::clone(&rig.fleet).dismiss_board_proposal(project.clone(), held.id).await.expect("dismissed");

    letting(&rig, &project, JobsMayChangeSet { pinned: Some(JobsMay::Add), ..JobsMayChangeSet::default() }).await;
    let added = rig.fleet.propose_pinned_command(None, pin(&job, command(&rig, "seed", "make seed"))).await.expect("added");
    assert!(added.applied, "the answer says it is in the file");
    let pinned = rig.fleet.list_pinned_commands(project.clone()).await.expect("listed").commands;
    assert_eq!(pinned.iter().map(|one| one.command.clone()).collect::<Vec<_>>(), [command(&rig, "seed", "make seed")]);
    assert!(pinned[0].asks_first, "added straight away, it still asks before its first run");
    assert!(rig.fleet.list_board_proposals(project.clone()).await.expect("listed").proposals.is_empty(), "nothing is held");
    assert!(proposal_items(&rig, &job).await.is_empty(), "nothing waits on him");

    letting(&rig, &project, JobsMayChangeSet { pinned: Some(JobsMay::Off), ..JobsMayChangeSet::default() }).await;
    let refused = rig.fleet.propose_pinned_command(None, pin(&job, command(&rig, "clean", "make clean"))).await.expect_err("not allowed");
    let said = refused.error().message.clone();
    assert_eq!(code_of(refused), (409, "fleet.board_change_off".to_string()));
    assert!(said.contains("Pinned commands is Not allowed") && said.contains("Project tab's Settings"), "names the setting and where: {said}");
    assert_eq!(rig.fleet.list_pinned_commands(project.clone()).await.expect("listed").commands.len(), 1, "nothing more pinned");
    assert!(rig.fleet.list_board_proposals(project).await.expect("listed").proposals.is_empty(), "nothing held");
}

#[tokio::test]
async fn a_layout_is_held_added_or_refused_as_the_project_says() {
    let rig = rig(None);
    let (project, job) = a_job_in_a_project(&rig).await;
    let read = |rig: &Rig, job: &SessionId| {
        let job = job.clone();
        let fleet = Arc::clone(&rig.fleet);
        async move { fleet.read_project_board(None, ReadProjectBoard { session_id: Some(job) }).await.expect("read") }
    };

    let held = rig.fleet.propose_project_board(None, propose_layout(&job, "list")).await.expect("held");
    assert!(!held.applied);
    let board = read(&rig, &job).await;
    assert_eq!((board.layout, board.proposals.len()), (None, 1), "held, the board as it was");
    Arc::clone(&rig.fleet).dismiss_board_proposal(project.clone(), held.id).await.expect("dismissed");

    letting(&rig, &project, JobsMayChangeSet { layout: Some(JobsMay::Add), ..JobsMayChangeSet::default() }).await;
    let added = rig.fleet.propose_project_board(None, propose_layout(&job, "table")).await.expect("added");
    assert!(added.applied);
    let board = read(&rig, &job).await;
    assert_eq!((board.layout, board.proposals.len()), (Some(layout("table")), 0), "written at once, nothing held");

    letting(&rig, &project, JobsMayChangeSet { layout: Some(JobsMay::Off), ..JobsMayChangeSet::default() }).await;
    assert_eq!(read(&rig, &job).await.layout, Some(layout("table")), "the setting changes nothing kept");
    let refused = rig.fleet.propose_project_board(None, propose_layout(&job, "cards")).await.expect_err("not allowed");
    let said = refused.error().message.clone();
    assert_eq!(code_of(refused).1, "fleet.board_change_off");
    assert!(said.contains("Panels and layout is Not allowed"), "{said}");
    assert_eq!(read(&rig, &job).await.layout, Some(layout("table")), "the layout kept stands");
}

#[tokio::test]
async fn noting_goes_on_at_once_and_a_jobs_settle_waits_for_approve() {
    let rig = rig(None);
    let (project, job) = a_job_in_a_project(&rig).await;

    let noted = rig.fleet.note_decision(None, NoteDecision { session_id: Some(job.clone()), question: "Keep the old page?".to_string() }).await.expect("noted");
    assert!(noted.proposal.is_none(), "written at once");
    let open = noted.decisions.iter().find(|one| one.question == "Keep the old page?").expect("kept").id.clone();
    assert!(proposal_items(&rig, &job).await.is_empty());

    let settle = SettleDecision { session_id: Some(job.clone()), decision: open.clone(), outcome: "No.".to_string() };
    let held = Arc::clone(&rig.fleet).settle_decision(None, settle.clone()).await.expect("held");
    let proposal = held.proposal.expect("held as a proposal");
    assert!(held.decisions.iter().all(|one| one.outcome.is_none()), "open until he approves");
    assert_eq!(proposal.question, "Settle the decision Keep the old page? as No.?");
    Arc::clone(&rig.fleet).approve_board_proposal(project.clone(), proposal.id).await.expect("approved");
    let settled = rig.fleet.list_project_decisions(project.clone()).await.expect("listed").decisions;
    assert_eq!(settled.iter().find(|one| one.id == open).and_then(|one| one.outcome.clone()).as_deref(), Some("No."));

    letting(&rig, &project, JobsMayChangeSet { noting: Some(JobsMay::Ask), settling: Some(JobsMay::Off), ..JobsMayChangeSet::default() }).await;
    let note = rig.fleet.note_decision(None, NoteDecision { session_id: Some(job.clone()), question: "Move the cart?".to_string() }).await.expect("held");
    let proposal = note.proposal.expect("noting asks now");
    assert!(note.decisions.iter().all(|one| one.question != "Move the cart?"), "not in the file before he approves");
    assert_eq!(proposal.question, "Note the open decision Move the cart? on the Shop board?");
    Arc::clone(&rig.fleet).approve_board_proposal(project.clone(), proposal.id).await.expect("approved");
    let kept = rig.fleet.list_project_decisions(project.clone()).await.expect("listed").decisions;
    let noted = kept.iter().find(|one| one.question == "Move the cart?").expect("noted on Approve");
    assert_eq!(noted.noted_by, "Add rank votes");
    let refused = Arc::clone(&rig.fleet).settle_decision(None, SettleDecision { decision: noted.id.clone(), ..settle }).await.expect_err("not allowed");
    assert!(refused.error().message.contains("Settling an open decision is Not allowed"));
}

#[tokio::test]
async fn a_settled_decision_drops_every_settle_still_held_for_it_and_tells_each_job() {
    let rig = rig(None);
    let (project, first) = a_job_in_a_project(&rig).await;
    let second = an_agent_for(&rig, &project).await;
    let open = |question: &str| {
        let fleet = Arc::clone(&rig.fleet);
        let note = NoteDecision { session_id: Some(first.clone()), question: question.to_string() };
        async move { fleet.note_decision(None, note).await.expect("noted").decisions.into_iter().find(|one| one.outcome.is_none()).expect("open").id }
    };
    let propose = |job: &SessionId, decision: &str, outcome: &str| {
        let fleet = Arc::clone(&rig.fleet);
        let settle = SettleDecision { session_id: Some(job.clone()), decision: decision.to_string(), outcome: outcome.to_string() };
        async move { fleet.settle_decision(None, settle).await.expect("held").proposal.expect("a proposal") }
    };

    let carts = open("Keep the old page?").await;
    propose(&first, &carts, "No.").await;
    let approved = propose(&second, &carts, "Yes.").await;
    assert_eq!(rig.fleet.list_board_proposals(project.clone()).await.expect("listed").proposals.len(), 2);
    Arc::clone(&rig.fleet).approve_board_proposal(project.clone(), approved.id).await.expect("approved");
    assert!(rig.fleet.list_board_proposals(project.clone()).await.expect("listed").proposals.is_empty(), "the other settle is dropped");
    assert!(proposal_items(&rig, &first).await.is_empty(), "nothing stale in Needs you");
    let said = format!("the decision Keep the old page? on project {project} was settled as Yes. by Add rank votes before the owner answered your proposal of settling the decision {carts} as No.");
    eventually_told(&rig, &said, 1).await;

    let prices = open("Are prices kept in cents?").await;
    propose(&first, &prices, "Yes.").await;
    propose(&second, &prices, "No.").await;
    let settle = SettleDecision { outcome: "Yes, in cents.".to_string(), ..SettleDecision::default() };
    Arc::clone(&rig.fleet).settle_project_decision(project.clone(), prices, settle).await.expect("settled");
    assert!(rig.fleet.list_board_proposals(project.clone()).await.expect("listed").proposals.is_empty(), "his settle drops both");
    assert!(proposal_items(&rig, &first).await.is_empty() && proposal_items(&rig, &second).await.is_empty());
    eventually_told(&rig, "was settled as Yes, in cents. by you before the owner answered your proposal", 1).await;
}
