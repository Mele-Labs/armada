//! A Job's proposals for its own project's board, written before the code: **a Job in no project is refused with a
//! sentence saying so; a proposal is held and listed in his Needs you until he approves or dismisses it; Approve writes
//! it into the project's file with every other value kept; Dismiss drops it; the Job is told either way.** A pinned
//! command asks before its first run and again once a Job changes its line, and a decision a Job notes is settled with
//! an outcome: his at once, a Job's held for his Approve. `docs/practices/protocol/projects.md`, *What a Job proposes*.

use std::sync::Arc;

use api::{HostedSessions, ProjectBoards, Projects};
use ipc::{
    AnswerWaiting, BoardChange, DismissWaiting, NoteDecision, PinnedCommand, ProposePinnedCommand, ReadProjectBoard, RunPinnedCommand, SessionId,
    SettleDecision, StartSession, WaitingItem, WaitingSource,
};

use fleet_support::agent_starts::{eventually_told, rig, Rig};
use fleet_support::feature_library::{a_project, an_agent_for};
use fleet_support::projects::code_of;
use fleet_support::projects_kept::file;

pub(crate) fn command(rig: &Rig, id: &str, run: &str) -> PinnedCommand {
    PinnedCommand { id: id.to_string(), title: "Seed the shop".to_string(), repository: rig.manifest.as_str().to_string(), run: run.to_string(), ..PinnedCommand::default() }
}

pub(crate) fn pin(job: &SessionId, command: PinnedCommand) -> ProposePinnedCommand {
    ProposePinnedCommand { session_id: Some(job.clone()), command }
}

pub(crate) async fn proposal_items(rig: &Rig, job: &SessionId) -> Vec<WaitingItem> {
    rig.record(job).await.waiting_for.into_iter().filter(|one| one.source == WaitingSource::BoardProposal).collect()
}

/// A project whose file already keeps another value, and a Job at work in it.
pub(crate) async fn a_job_in_a_project(rig: &Rig) -> (String, SessionId) {
    let project = a_project(rig).await;
    let values = ipc::ValuesSet { review_model: Some("opus".to_string()), ..ipc::ValuesSet::default() };
    rig.fleet.edit_project(project.clone(), ipc::EditProject { values: Some(values), ..ipc::EditProject::default() }).await.expect("a value");
    let job = an_agent_for(rig, &project).await;
    (project, job)
}

#[tokio::test]
async fn a_job_in_no_project_is_refused_its_board_with_a_sentence_saying_so() {
    let rig = rig(None);
    let start = StartSession {
        project: None,
        manifest_id: rig.manifest.clone(),
        title: Some("Tidy the log".into()),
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
    let job = rig.fleet.start_session(start).await.expect("started").id;

    let refused = rig.fleet.read_project_board(None, ReadProjectBoard { session_id: Some(job.clone()) }).await.expect_err("in no project");
    let said = refused.error().message.clone();
    assert_eq!(code_of(refused), (422, "fleet.job_in_no_project".to_string()));
    assert!(said.contains("in no project"), "the sentence says why: {said}");
    let refused = rig.fleet.propose_pinned_command(None, pin(&job, command(&rig, "seed", "make seed"))).await.expect_err("in no project");
    assert_eq!(code_of(refused).1, "fleet.job_in_no_project");
    assert!(rig.fleet.store().lock().await.board_proposals_of_session(job.as_str()).expect("read").is_empty(), "nothing is held");
}

#[tokio::test]
async fn a_proposal_is_held_in_needs_you_and_approve_writes_it_into_the_file_with_the_other_values_kept() {
    let rig = rig(None);
    let (project, job) = a_job_in_a_project(&rig).await;

    let first = rig.fleet.propose_pinned_command(None, pin(&job, command(&rig, "seed", "make seed"))).await.expect("held");
    let held = rig.fleet.propose_pinned_command(None, pin(&job, command(&rig, "seed", "make seed-all"))).await.expect("held again");
    assert_eq!((held.job_title.as_str(), held.replaces), ("Add rank votes", false));
    let listed = rig.fleet.list_board_proposals(project.clone()).await.expect("listed");
    assert_eq!(listed.proposals.iter().map(|one| one.id.clone()).collect::<Vec<_>>(), [held.id.clone()], "the second replaces the first, {}", first.id);
    let written = std::fs::read_to_string(file(&rig.home, &project)).expect("its file");
    assert!(!written.contains("seed"), "nothing reaches the file before he approves: {written}");

    let items = proposal_items(&rig, &job).await;
    assert_eq!(items.len(), 1, "one item a proposal");
    assert_eq!(items[0].text, "Pin the command Seed the shop to the Shop board?");
    let answer = AnswerWaiting { session_id: job.clone(), item_id: items[0].id.clone(), choice: Some(0), text: None, mode: None, fixed: None, extras: Default::default() };
    Arc::clone(&rig.fleet).answer_waiting(answer).await.expect("approved");

    let board = rig.fleet.read_project_board(None, ReadProjectBoard { session_id: Some(job.clone()) }).await.expect("read");
    assert_eq!(board.pinned, [command(&rig, "seed", "make seed-all")]);
    assert!(board.proposals.is_empty(), "nothing waits once approved");
    let values = rig.fleet.list_projects().await.expect("listed").projects.into_iter().find(|one| one.id == project).and_then(|one| one.values).expect("values");
    assert_eq!(values.review_model.as_deref(), Some("opus"), "the value the file kept before stays");
    let written = std::fs::read_to_string(file(&rig.home, &project)).expect("its file");
    assert!(written.contains("make seed-all") && written.contains("opus"), "the file holds both: {written}");
    eventually_told(&rig, "the owner approved your proposal", 1).await;
    assert!(proposal_items(&rig, &job).await.is_empty());
}

#[tokio::test]
async fn dismiss_drops_the_proposal_and_tells_the_job() {
    let rig = rig(None);
    let (project, job) = a_job_in_a_project(&rig).await;
    rig.fleet.propose_pinned_command(None, pin(&job, command(&rig, "seed", "make seed"))).await.expect("held");

    let item = proposal_items(&rig, &job).await.pop().expect("listed");
    let dismiss = DismissWaiting { session_id: job.clone(), item_id: item.id, reason: None, misread: false };
    Arc::clone(&rig.fleet).dismiss_waiting(dismiss).await.expect("dismissed");

    assert!(rig.fleet.list_board_proposals(project.clone()).await.expect("listed").proposals.is_empty());
    assert!(rig.fleet.list_pinned_commands(project.clone()).await.expect("listed").commands.is_empty(), "nothing was written");
    eventually_told(&rig, "the owner dismissed your proposal", 1).await;
    let refused = Arc::clone(&rig.fleet).approve_board_proposal(project, "nope".to_string()).await.expect_err("none held");
    assert_eq!(code_of(refused), (404, "fleet.no_such_board_proposal".to_string()));
}

#[tokio::test]
async fn a_pinned_command_asks_before_its_first_run_and_again_once_a_job_changes_it() {
    let rig = rig(None);
    let (project, job) = a_job_in_a_project(&rig).await;
    let held = rig.fleet.propose_pinned_command(None, pin(&job, command(&rig, "seed", "true"))).await.expect("held");
    Arc::clone(&rig.fleet).approve_board_proposal(project.clone(), held.id).await.expect("approved");

    let asks = |listed: ipc::PinnedCommands| listed.commands.iter().map(|one| one.asks_first).collect::<Vec<_>>();
    assert_eq!(asks(rig.fleet.list_pinned_commands(project.clone()).await.expect("listed")), [true], "asks before its first run");
    let refused = Arc::clone(&rig.fleet).run_pinned_command(project.clone(), "seed".into(), RunPinnedCommand::default()).await.expect_err("asks");
    assert_eq!(code_of(refused), (409, "fleet.pinned_command_unconfirmed".to_string()));
    Arc::clone(&rig.fleet).run_pinned_command(project.clone(), "seed".into(), RunPinnedCommand { confirmed: true, ..RunPinnedCommand::default() }).await.expect("ran");
    assert_eq!(asks(rig.fleet.list_pinned_commands(project.clone()).await.expect("listed")), [false], "one press after he confirmed");

    let changed = rig.fleet.propose_pinned_command(None, pin(&job, command(&rig, "seed", "true; true"))).await.expect("held");
    assert!(changed.replaces && matches!(changed.change, BoardChange::PinnedCommand { .. }));
    assert_eq!(changed.question, "Change the pinned command Seed the shop on the Shop board?");
    Arc::clone(&rig.fleet).approve_board_proposal(project.clone(), changed.id).await.expect("approved");
    assert_eq!(asks(rig.fleet.list_pinned_commands(project.clone()).await.expect("listed")), [true], "a changed line asks again");
    let refused = Arc::clone(&rig.fleet).run_pinned_command(project, "seed".into(), RunPinnedCommand::default()).await.expect_err("asks again");
    assert_eq!(code_of(refused).1, "fleet.pinned_command_unconfirmed");
}

#[tokio::test]
async fn a_job_notes_a_decision_and_he_settles_it_and_a_jobs_settle_waits_for_his_approve() {
    let rig = rig(None);
    let (project, job) = a_job_in_a_project(&rig).await;
    let note = NoteDecision { session_id: Some(job.clone()), question: "Ship rank votes behind a flag?".to_string() };
    let noted = rig.fleet.note_decision(None, note).await.expect("noted");
    let decision = noted.decisions.first().expect("kept").clone();
    assert_eq!((decision.noted_by.as_str(), decision.outcome.as_deref()), ("Add rank votes", None), "open, by the Job's title");

    let settle = SettleDecision { outcome: "Behind a flag until the UAT round passes.".to_string(), ..SettleDecision::default() };
    let settled = Arc::clone(&rig.fleet).settle_project_decision(project.clone(), decision.id.clone(), settle.clone()).await.expect("settled");
    let one = settled.decisions.first().expect("kept");
    assert_eq!((one.outcome.as_deref(), one.settled_by.as_deref()), (Some("Behind a flag until the UAT round passes."), Some("you")));
    let refused = Arc::clone(&rig.fleet).settle_project_decision(project.clone(), decision.id.clone(), settle).await.expect_err("settled already");
    assert_eq!(code_of(refused), (409, "fleet.decision_settled".to_string()));

    let second = rig.fleet.note_decision(None, NoteDecision { session_id: Some(job.clone()), question: "Keep the old page?".to_string() }).await.expect("noted");
    let open = second.decisions.iter().find(|one| one.outcome.is_none()).expect("open").id.clone();
    let by_job = SettleDecision { session_id: Some(job.clone()), decision: open.clone(), outcome: "No.".to_string() };
    let held = Arc::clone(&rig.fleet).settle_decision(None, by_job).await.expect("held for his Approve");
    assert!(held.decisions.iter().any(|one| one.id == open && one.outcome.is_none()), "open until he approves");
    let proposal = held.proposal.expect("what it is held as");
    assert_eq!(proposal.change, BoardChange::Settle { decision: open.clone(), outcome: "No.".to_string() });
    assert_eq!(proposal_items(&rig, &job).await.iter().map(|one| one.text.as_str()).collect::<Vec<_>>(), ["Settle the decision Keep the old page? as No.?"]);
    Arc::clone(&rig.fleet).approve_board_proposal(project.clone(), proposal.id).await.expect("approved");
    let settled = rig.fleet.list_project_decisions(project.clone()).await.expect("listed");
    assert!(settled.decisions.iter().all(|one| one.outcome.is_some()));
    let one = settled.decisions.iter().find(|one| one.id == open).expect("kept");
    assert_eq!(one.settled_by.as_deref(), Some("Add rank votes"), "settled by the Job that proposed it");
    eventually_told(&rig, "the owner approved your proposal of settling the decision", 1).await;
    let written = std::fs::read_to_string(file(&rig.home, &project)).expect("its file");
    assert!(written.contains("Ship rank votes behind a flag?") && written.contains("opus"), "kept in the file beside its values: {written}");
}

#[tokio::test]
async fn a_repository_the_project_does_not_hold_is_refused_naming_the_project_and_what_it_holds() {
    let rig = rig(None);
    let (project, job) = a_job_in_a_project(&rig).await;
    let name = rig.fleet.list_projects().await.expect("listed").projects.into_iter().find(|one| one.id == project).expect("the project").name;

    let board = rig.fleet.read_project_board(None, ReadProjectBoard { session_id: Some(job.clone()) }).await.expect("read");
    assert_eq!(board.repositories, [rig.manifest.as_str()], "the board lists the repositories a pinned command may name");

    let wrong = PinnedCommand { repository: "not-held".to_string(), ..command(&rig, "seed", "make seed") };
    let refused = rig.fleet.propose_pinned_command(None, pin(&job, wrong)).await.expect_err("not held");
    let said = refused.error().message.clone();
    assert_eq!(code_of(refused), (422, "fleet.board_proposal_refused".to_string()));
    let want = format!("Project {name} holds no repository not-held. It holds {}.", rig.manifest.as_str());
    assert!(said.starts_with(&want), "the sentence names the project and its repositories: {said}");
}
