//! A Job's proposals for its own project's board: a layout, a metric recipe, a pinned command, or an open decision
//! noted or settled, **held in Fleet's store until he approves or dismisses each** where the project asks him first.
//! Where it lets Jobs add the kind straight away, the change is written at once and nothing is held.
//! `docs/practices/protocol/projects.md`, *What a Job proposes*.
//!
//! **The store, not the project's file**, because a proposal is one Job's on this Mac: the file holds only what he
//! approved, so a proposal never reaches his other Macs or the synced file, and it outlives a restart as any row does.
//! Approve writes it into the file as `edit_project` writes values; Dismiss drops it. The Job is told either way.

use std::sync::Arc;

use api::{Projects, Refusal};
use core_model::JobsMay;
use ipc::{BoardChange, BoardProposal, BoardProposals, Instant, ProjectDecision, SessionId, SessionRecord, WaitingAct, WaitingActKind, WaitingItem, WaitingOption, WaitingSource, WireError};
use store::KeptBoardProposal;

use crate::daemon::Fleet;
use crate::session_host::NO_SUCH_SESSION;

/// The id of a proposal's Needs you item: `board_proposal:<proposal id>`.
pub const PROPOSAL_ITEM: &str = "board_proposal:";
/// Choice 0 writes it into the project's file.
pub const APPROVE: u32 = 0;
/// Choice 1 drops it.
pub const DISMISS: u32 = 1;

pub const JOB_IN_NO_PROJECT: &str = "fleet.job_in_no_project";
pub const PROPOSAL_REFUSED: &str = "fleet.board_proposal_refused";
pub const NO_SUCH_PROPOSAL: &str = "fleet.no_such_board_proposal";
const UNNAMED: &str = "fleet.session_waiting_unnamed";

/// A Job placed on its own project.
pub struct Placed {
    pub job: String,
    /// What it is called where he reads it: its title, or its id where it has none.
    pub title: String,
    pub project: String,
}

/// What a later proposal of the same Job replaces this one by.
fn slot_of(change: &BoardChange) -> String {
    match change {
        BoardChange::Layout { .. } => "layout".to_string(),
        BoardChange::Metric { recipe } => format!("metric:{}", recipe.id),
        BoardChange::PinnedCommand { command } => format!("pinned:{}", command.id),
        BoardChange::Note { decision } => format!("note:{}", decision.id),
        BoardChange::Settle { decision, .. } => format!("settle:{decision}"),
    }
}

/// The question of the decision `id`, else the id itself.
fn question_named<'a>(decisions: &'a [ProjectDecision], id: &'a str) -> &'a str {
    decisions.iter().find(|one| one.id == id).map_or(id, |one| one.question.as_str())
}

/// The question Needs you asks of a proposal, in plain words.
fn question_of(change: &BoardChange, project: &str, replaces: bool, decisions: &[ProjectDecision]) -> String {
    match (change, replaces) {
        (BoardChange::Note { decision }, _) => format!("Note the open decision {} on the {project} board?", decision.question),
        (BoardChange::Settle { decision, outcome }, _) => format!("Settle the decision {} as {outcome}?", question_named(decisions, decision)),
        (BoardChange::Layout { .. }, _) => format!("Lay out the {project} board as proposed?"),
        (BoardChange::Metric { recipe }, false) => format!("Add the metric {} to the {project} board?", recipe.title),
        (BoardChange::Metric { recipe }, true) => format!("Change the metric {} on the {project} board?", recipe.title),
        (BoardChange::PinnedCommand { command }, false) => format!("Pin the command {} to the {project} board?", command.title),
        (BoardChange::PinnedCommand { command }, true) => format!("Change the pinned command {} on the {project} board?", command.title),
    }
}

/// What a proposal changes, in the words the Job is told it by.
fn change_what(change: &BoardChange) -> String {
    match change {
        BoardChange::Layout { .. } => "the layout".to_string(),
        BoardChange::Metric { recipe } => format!("the metric {}", recipe.id),
        BoardChange::PinnedCommand { command } => format!("the pinned command {}", command.id),
        BoardChange::Note { decision } => format!("the open decision {}", decision.question),
        BoardChange::Settle { decision, outcome } => format!("settling the decision {decision} as {outcome}"),
    }
}

/// Whether `change` is about the decision `id`.
fn about_decision(change: &BoardChange, id: &str) -> bool {
    match change {
        BoardChange::Note { decision } => decision.id == id,
        BoardChange::Settle { decision, .. } => decision == id,
        _ => false,
    }
}

/// What the Job is told of his answer.
pub fn answered_words(proposal: &BoardProposal, approved: bool) -> String {
    let what = change_what(&proposal.change);
    match approved {
        true => format!("Fleet: the owner approved your proposal of {what} for project {}. The project's file holds it now.", proposal.project),
        false => format!("Fleet: the owner dismissed your proposal of {what} for project {}. Nothing of it was kept.", proposal.project),
    }
}

pub fn proposal_of(kept: &KeptBoardProposal) -> Option<BoardProposal> {
    ipc::decode("a board proposal", kept.proposal.as_bytes()).ok()
}

/// The Needs you item of each proposal a Job holds, oldest first. **Listed while the Job is live and after it ends**,
/// since a proposal waits on him and not on the Job.
pub fn board_proposal_items(kept: &[KeptBoardProposal]) -> Vec<WaitingItem> {
    kept.iter().filter_map(proposal_of).map(|proposal| proposal_item(&proposal)).collect()
}

fn proposal_item(proposal: &BoardProposal) -> WaitingItem {
    let id = format!("{PROPOSAL_ITEM}{}", proposal.id);
    WaitingItem {
        order: 0,
        why: String::new(),
        approves: false,
        act: Some(WaitingAct { kind: WaitingActKind::Answer, target: id.clone(), on: None }),
        id,
        text: proposal.question.clone(),
        since: proposal.proposed_at.clone(),
        source: WaitingSource::BoardProposal,
        options: vec![
            WaitingOption { label: String::from("Approve"), description: Some(String::from("The project's file keeps it, and the Job is told.")), picture: None },
            WaitingOption { label: String::from("Dismiss"), description: Some(String::from("Nothing changes, and the Job is told.")), picture: None },
        ],
        steps: Vec::new(),
        place: None,
        confirmed: false,
        holders: Vec::new(),
        creating_since: None,
        create_refused: None,
        artifact: None,
        goal_met: None,
        done: None,
        quiz: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
        check_leftovers: None,
        check_ask: None,
        first_mate: None,
    }
}

impl Fleet {
    pub(crate) fn board_refusal(&self, code: &'static str, said: impl Into<String>) -> WireError {
        WireError::raised(code, said, self.run_id())
    }

    /// The Job holding the connection, else the one named, **on the project its session stands in**. A Job in no
    /// project is refused with a sentence saying so.
    pub async fn board_placed(&self, caller: Option<api::Caller>, named: Option<&SessionId>) -> Result<Placed, Refusal> {
        let job = caller
            .and_then(|caller| self.session_holding(&caller))
            .or_else(|| named.map(|named| named.as_str().trim().to_string()))
            .filter(|id| !id.is_empty())
            .ok_or_else(|| Refusal::Unacceptable(self.board_refusal(UNNAMED, "Name a Job: a project's board is reached from a Job, and this call gave no Job id.")))?;
        let (session, project) = {
            let store = self.store().lock().await;
            let session = store.session(&job).map_err(|why| self.ledger_fault(why))?;
            (session, crate::job_tracking::job_project(&store, &job))
        };
        let Some(session) = session else {
            return Err(Refusal::NotFound(self.board_refusal(NO_SUCH_SESSION, format!("No Job has the id {job}."))));
        };
        let Some(project) = project else {
            return Err(Refusal::Unacceptable(self.board_refusal(JOB_IN_NO_PROJECT, "This Job is in no project, so it has no project board to read or change.")));
        };
        let title = session.title.filter(|title| !title.trim().is_empty()).unwrap_or_else(|| job.clone());
        Ok(Placed { job, title, project })
    }

    /// `change` as the project's setting for its kind says: held for his answer under `ask`, written at once under
    /// `add`. `off` was refused before.
    pub(crate) async fn board_change_as(&self, placed: &Placed, may: JobsMay, change: BoardChange, replaces: bool) -> Result<BoardProposal, Refusal> {
        match may {
            JobsMay::Add => {
                self.board_change_written(&placed.project, &change, &placed.title).await?;
                Ok(BoardProposal { applied: true, ..self.board_proposal_of(placed, change, replaces).await? })
            }
            JobsMay::Ask | JobsMay::Off => self.board_change_held(placed, change, replaces).await,
        }
    }

    async fn board_proposal_of(&self, placed: &Placed, change: BoardChange, replaces: bool) -> Result<BoardProposal, Refusal> {
        let held = self.project_held(&placed.project).await?;
        let name = held.name().as_str().to_string();
        let decisions: Vec<ProjectDecision> = held.values().look.decisions.iter().map(crate::board_lists::decision_one).collect();
        Ok(BoardProposal {
            id: self.mint().ulid().as_str().to_lowercase(),
            project: placed.project.clone(),
            job: SessionId::carried(&placed.job),
            job_title: placed.title.clone(),
            proposed_at: Instant::from(&self.now()),
            question: question_of(&change, &name, replaces, &decisions),
            replaces,
            change,
            applied: false,
        })
    }

    /// `change` held for the Job's project, **replacing what the Job holds in the same slot**, and published.
    pub async fn board_change_held(&self, placed: &Placed, change: BoardChange, replaces: bool) -> Result<BoardProposal, Refusal> {
        let proposal = self.board_proposal_of(placed, change, replaces).await?;
        let proposed_at = proposal.proposed_at.clone();
        let body = ipc::encode(&proposal).map_err(|why| Refusal::Unacceptable(self.board_refusal(PROPOSAL_REFUSED, why.to_string())))?;
        let kept = KeptBoardProposal {
            id: proposal.id.clone(),
            project: placed.project.clone(),
            session_id: placed.job.clone(),
            slot: slot_of(&proposal.change),
            proposal: body,
            proposed_at: proposed_at.as_str().to_string(),
        };
        self.store().lock().await.keep_board_proposal(&kept).map_err(|why| self.ledger_fault(why))?;
        self.board_proposals_published(&placed.project).await;
        let _ = self.published_hosted(&placed.job).await;
        Ok(proposal)
    }

    /// Every proposal held for `project`, the oldest first.
    pub async fn board_proposals_held(&self, project: &str) -> Result<BoardProposals, Refusal> {
        let kept = self.store().lock().await.board_proposals_of_project(project).map_err(|why| self.ledger_fault(why))?;
        Ok(BoardProposals { project: project.to_string(), proposals: kept.iter().filter_map(proposal_of).collect() })
    }

    async fn board_proposals_published(&self, project: &str) {
        if let Ok(list) = self.board_proposals_held(project).await {
            self.publish(ipc::Event::BoardProposalsChanged(list));
        }
    }

    /// His Approve or Dismiss of proposal `id` on `project`. **Taken from the store first**, so a second answer finds
    /// nothing; an Approve the file refuses puts it back. The Job is told either way.
    pub async fn board_proposal_answered(self: &Arc<Self>, project: &str, id: &str, approved: bool) -> Result<BoardProposals, Refusal> {
        let gone = || Refusal::NotFound(self.board_refusal(NO_SUCH_PROPOSAL, format!("No proposal {id} waits on project {project}.")));
        let kept = self.store().lock().await.board_proposal(id).map_err(|why| self.ledger_fault(why))?;
        let kept = kept.filter(|one| one.project == project).ok_or_else(gone)?;
        let proposal = proposal_of(&kept).ok_or_else(gone)?;
        let taken = self.store().lock().await.take_board_proposal(id).map_err(|why| self.ledger_fault(why))?;
        if taken.is_none() {
            return Err(gone());
        }
        if approved {
            if let Err(why) = self.board_change_written(project, &proposal.change, &proposal.job_title).await {
                let _ = self.store().lock().await.keep_board_proposal(&kept);
                return Err(why);
            }
        }
        let words = answered_words(&proposal, approved);
        let _ = self.told_by_fleet(&kept.session_id, &words, ipc::Notice::BoardProposal).await;
        if let (true, BoardChange::Settle { decision, .. }) = (approved, &proposal.change) {
            self.decision_proposals_dropped(project, decision).await;
        }
        self.board_proposals_published(project).await;
        let _ = self.published_hosted(&kept.session_id).await;
        self.board_proposals_held(project).await
    }

    /// Once `decision` is settled, **every proposal still held to note or settle it is dropped**, so nothing stale waits
    /// in Needs you, and each Job that held one is told it was settled already.
    pub(crate) async fn decision_proposals_dropped(self: &Arc<Self>, project: &str, decision: &str) {
        let Ok(kept) = self.store().lock().await.board_proposals_of_project(project) else { return };
        let settled = self.project_held(project).await.ok().and_then(|held| held.values().look.decisions.iter().find(|one| one.id == decision).cloned());
        let (question, outcome, by) = match &settled {
            Some(one) => (one.question.clone(), one.outcome.clone().unwrap_or_default(), one.settled_by.clone().unwrap_or_default()),
            None => (decision.to_string(), String::new(), String::new()),
        };
        let mut dropped = false;
        for one in kept {
            let Some(proposal) = proposal_of(&one).filter(|proposal| about_decision(&proposal.change, decision)) else { continue };
            if !matches!(self.store().lock().await.take_board_proposal(&one.id), Ok(Some(_))) {
                continue;
            }
            dropped = true;
            let words = format!(
                "Fleet: the decision {question} on project {project} was settled as {outcome} by {by} before the owner answered your proposal of {}. Your proposal was dropped.",
                change_what(&proposal.change)
            );
            let _ = self.told_by_fleet(&one.session_id, &words, ipc::Notice::BoardProposal).await;
            let _ = self.published_hosted(&one.session_id).await;
        }
        if dropped {
            self.board_proposals_published(project).await;
        }
    }

    /// The change written into the project's file, everything else it holds kept. `by` is the Job's title, which a
    /// settled decision keeps.
    async fn board_change_written(&self, project: &str, change: &BoardChange, by: &str) -> Result<(), Refusal> {
        match change {
            BoardChange::Layout { layout } => {
                self.board_read(Some(layout))?;
                let layout = layout.clone();
                self.look_edited(project, move |look| {
                    look.board = Some(layout);
                    Ok(())
                })
                .await
            }
            BoardChange::Metric { recipe } => {
                let held = self.project_held(project).await?;
                self.metric_kept(project, &held, recipe).await
            }
            BoardChange::PinnedCommand { command } => {
                let command = command.clone();
                self.look_edited(project, move |look| {
                    let pinned = look.pinned.get_or_insert_with(Vec::new);
                    match pinned.iter_mut().find(|one| one.id == command.id) {
                        Some(same) => *same = command,
                        None => pinned.push(command),
                    }
                    Ok(())
                })
                .await
            }
            BoardChange::Note { decision } => {
                let decision = decision.clone();
                self.look_edited(project, move |look| {
                    let decisions = look.decisions.get_or_insert_with(Vec::new);
                    if !decisions.iter().any(|one| one.id == decision.id) {
                        decisions.push(decision);
                    }
                    Ok(())
                })
                .await
            }
            BoardChange::Settle { decision, outcome } => self.decision_settled(project, decision, outcome, by).await.map(drop),
        }
    }

    /// The project's look as the wire carries it, changed by `edit` and written as `edit_project` writes values, so
    /// the file is checked and `projects.changed` published. **A copy of another Mac's project sends the edit there.**
    pub(crate) async fn look_edited(&self, project: &str, edit: impl FnOnce(&mut ipc::LookSet) -> Result<(), Refusal> + Send) -> Result<(), Refusal> {
        let copy = self.copy_of_project(Some(project)).await?;
        let mut values = match &copy {
            Some(mac) => {
                let shown = self.project_copies().await?.into_iter().find(|one| one.mac.as_deref() == Some(mac.as_str()) && one.id == project);
                shown.and_then(|one| one.values).unwrap_or_default()
            }
            None => {
                {
                    let kept = self.store().lock().await.projects().map_err(|why| self.ledger_fault(why))?;
                    self.project_in(&kept, project)?;
                }
                crate::values::values_set(self.project_read(project)?.values()).unwrap_or_default()
            }
        };
        let mut look = values.look.take().unwrap_or_default();
        edit(&mut look)?;
        values.look = (look != ipc::LookSet::default()).then_some(look);
        let edit = ipc::EditProject { values: Some(values), ..ipc::EditProject::default() };
        match copy {
            Some(mac) => self.act_on_copy(&mac, ipc::ProjectAct::EditProject { project: project.to_string(), edit }).await.map(drop),
            None => self.edit_project(project.to_string(), edit).await.map(drop),
        }
    }

    /// `answer_waiting` on a `board_proposal` item: Approve or Dismiss.
    pub async fn board_proposal_chosen(self: &Arc<Self>, session: &str, item: &str, choice: Option<u32>) -> Result<SessionRecord, Refusal> {
        let approved = match choice {
            Some(APPROVE) => true,
            Some(DISMISS) => false,
            _ => return Err(self.hosted_refusal(crate::session_host::waiting::SESSION_WAITING_EMPTY,"a proposal for a project's board is answered by choosing Approve or Dismiss")),
        };
        let id = item.strip_prefix(PROPOSAL_ITEM).unwrap_or_default();
        let kept = self.store().lock().await.board_proposal(id).map_err(|why| self.ledger_fault(why))?;
        let Some(kept) = kept else { return Err(self.settled_already()) };
        self.board_proposal_answered(&kept.project, id, approved).await?;
        self.published_hosted(session).await
    }

    /// Dismissing the item is Dismiss. **One answered already is not an error.**
    pub async fn board_proposal_skipped(self: &Arc<Self>, item: &str) -> Result<(), Refusal> {
        let id = item.strip_prefix(PROPOSAL_ITEM).unwrap_or_default();
        let kept = self.store().lock().await.board_proposal(id).map_err(|why| self.ledger_fault(why))?;
        match kept {
            Some(kept) => self.board_proposal_answered(&kept.project, id, false).await.map(drop),
            None => Ok(()),
        }
    }
}
