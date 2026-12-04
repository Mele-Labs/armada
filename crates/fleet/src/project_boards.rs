//! `api::ProjectBoards`: a Job's reads and proposals for its own project's board, his answers, the pinned commands he
//! runs and the decisions kept for him. `docs/practices/protocol/projects.md`, *What a Job proposes*, *Pinned commands*
//! and *Open decisions*.
//!
//! **A pinned command asks before its first run on this Mac, and again once it changes**: what he confirmed is kept in
//! the store per Mac, and a run of anything else is refused until he confirms. One that asks every run keeps nothing,
//! and its refusal carries the line with his values in and what its dry run printed.

use std::sync::Arc;

use adapters::branch_copies::BranchCopy;
use api::Refusal;
use core_model::{BoardAct, JobsMay};
use ipc::{
    BoardChange, BoardProposal, BoardProposals, CheckoutRunUnderway, Instant, JobProjectBoard, MetricReading, MetricState, NoteDecision,
    PinnedCommandShown, PinnedCommands, ProjectDecision, ProjectDecisions, ProposeMetric, ProposePinnedCommand, ProposeProjectBoard,
    ReadProjectBoard, RunPinnedCommand, SettleDecision,
};

use crate::board_lists::{decision_one, pinned_one};
use crate::pinned_runs::{confirmed_as, every_run, filled, pin_fault, PINNED_INPUT_REFUSED};
use crate::board_proposals::{proposal_of, Placed, PROPOSAL_REFUSED};
use crate::daemon::Fleet;
use crate::project_metrics::{recipe_wire, UNREADABLE};

pub const PINNED_UNCONFIRMED: &str = "fleet.pinned_command_unconfirmed";
pub const NO_SUCH_PINNED: &str = "fleet.no_such_pinned_command";
pub const DECISION_REFUSED: &str = "fleet.decision_refused";
pub const NO_SUCH_DECISION: &str = "fleet.no_such_decision";
pub const DECISION_SETTLED: &str = "fleet.decision_settled";

/// Who settles from Bridge.
const YOU: &str = "you";

impl Fleet {
    fn proposal_refused(&self, said: impl Into<String>) -> Refusal {
        Refusal::Unacceptable(self.board_refusal(PROPOSAL_REFUSED, said))
    }

    /// The project's decisions as its file keeps them.
    async fn decisions_kept(&self, project: &str) -> Result<ProjectDecisions, Refusal> {
        let held = self.project_held(project).await?;
        Ok(ProjectDecisions { project: project.to_string(), decisions: held.values().look.decisions.iter().map(decision_one).collect(), proposal: None })
    }

    /// `decision` and `outcome` trimmed, where the project keeps that decision open and the outcome says something.
    async fn decision_open(&self, project: &str, decision: &str, outcome: &str) -> Result<(String, String), Refusal> {
        let outcome = outcome.trim().to_string();
        if outcome.is_empty() {
            return Err(Refusal::Unacceptable(self.board_refusal(DECISION_REFUSED, "A decision is settled with its outcome in plain words, and this one is blank.")));
        }
        let decision = decision.trim().to_string();
        let held = self.project_held(project).await?;
        let Some(kept) = held.values().look.decisions.iter().find(|one| one.id == decision) else {
            return Err(Refusal::NotFound(self.board_refusal(NO_SUCH_DECISION, format!("Project {project} keeps no decision {decision}."))));
        };
        if kept.outcome.is_some() {
            return Err(Refusal::IllegalMove(self.board_refusal(DECISION_SETTLED, format!("The decision {decision} is settled already."))));
        }
        Ok((decision, outcome))
    }

    /// `decision` settled with `outcome` by `by`. **A settled one is not settled again.**
    pub(crate) async fn decision_settled(&self, project: &str, decision: &str, outcome: &str, by: &str) -> Result<ProjectDecisions, Refusal> {
        let (decision, outcome) = self.decision_open(project, decision, outcome).await?;
        let at = Instant::from(&self.now());
        let by = by.to_string();
        self.look_edited(project, move |look| {
            if let Some(one) = look.decisions.get_or_insert_with(Vec::new).iter_mut().find(|one| one.id == decision) {
                one.outcome = Some(outcome);
                one.settled_by = Some(by);
                one.settled_at = Some(at);
            }
            Ok(())
        })
        .await?;
        self.decisions_kept(project).await
    }

    /// `decision` settled directly, by him or by a Job its project lets add, and every proposal held for it dropped.
    async fn decision_settled_now(self: &Arc<Self>, project: &str, decision: &str, outcome: &str, by: &str) -> Result<ProjectDecisions, Refusal> {
        self.decision_settled(project, decision, outcome, by).await?;
        self.decision_proposals_dropped(project, decision).await;
        self.decisions_kept(project).await
    }

    /// Where a pinned command runs: Fleet's copy of `branch` where it names one, moved to its tip, else `repository`'s
    /// main checkout.
    async fn pinned_dir(&self, repository: &ipc::ManifestId, branch: Option<&str>) -> Result<BranchCopy, Refusal> {
        let root = std::path::PathBuf::from(self.served_named(Some(repository))?.root());
        match branch {
            Some(branch) => self.branch_copy(&root, branch).await,
            None => Ok(BranchCopy { path: root, commit: String::new() }),
        }
    }

    /// The recipe as Fleet would keep it, or the refusal `save_metric` gives.
    fn recipe_checked(&self, recipe: &ipc::MetricRecipe) -> Result<(), Refusal> {
        self.metrics_read(Some(std::slice::from_ref(recipe))).map(drop)
    }
}

impl api::ProjectBoards for Fleet {
    async fn read_project_board(&self, caller: Option<api::Caller>, read: ReadProjectBoard) -> Result<JobProjectBoard, Refusal> {
        let Placed { job, project, .. } = self.board_placed(caller, read.session_id.as_ref()).await?;
        let held = self.project_held(&project).await?;
        let look = &held.values().look;
        let kept = self.store().lock().await.board_proposals_of_session(&job).map_err(|why| self.ledger_fault(why))?;
        Ok(JobProjectBoard {
            repositories: held.repositories().iter().map(|one| one.as_str().to_string()).collect(),
            layout: look.board.as_ref().map(crate::values::board_wire),
            metrics: look.metrics.iter().map(recipe_wire).collect(),
            pinned: look.pinned.iter().map(pinned_one).collect(),
            decisions: look.decisions.iter().map(decision_one).collect(),
            proposals: kept.iter().filter(|one| one.project == project).filter_map(proposal_of).collect(),
            project,
        })
    }

    async fn propose_project_board(&self, caller: Option<api::Caller>, propose: ProposeProjectBoard) -> Result<BoardProposal, Refusal> {
        let placed = self.board_placed(caller, propose.session_id.as_ref()).await?;
        let may = self.board_act_allowed(&placed.project, BoardAct::Layout).await?;
        self.board_read(Some(&propose.layout))?;
        let replaces = self.project_held(&placed.project).await?.values().look.board.is_some();
        self.board_change_as(&placed, may, BoardChange::Layout { layout: propose.layout }, replaces).await
    }

    async fn try_project_metric(&self, caller: Option<api::Caller>, propose: ProposeMetric) -> Result<MetricReading, Refusal> {
        self.board_placed(caller, propose.session_id.as_ref()).await?;
        self.recipe_checked(&propose.recipe)?;
        Ok(self.metric_tried(&propose.recipe).await.0)
    }

    async fn propose_metric(&self, caller: Option<api::Caller>, propose: ProposeMetric) -> Result<BoardProposal, Refusal> {
        let placed = self.board_placed(caller, propose.session_id.as_ref()).await?;
        let may = self.board_act_allowed(&placed.project, BoardAct::Metrics).await?;
        self.recipe_checked(&propose.recipe)?;
        let (reading, _) = self.metric_tried(&propose.recipe).await;
        if let MetricState::Broken { why } = &reading.state {
            let said = format!("The recipe {} did not read, so nothing is proposed: {why}", propose.recipe.id);
            return Err(Refusal::Unacceptable(self.board_refusal(UNREADABLE, said)));
        }
        let replaces = self.project_held(&placed.project).await?.values().look.metrics.iter().any(|one| one.id == propose.recipe.id);
        self.board_change_as(&placed, may, BoardChange::Metric { recipe: propose.recipe }, replaces).await
    }

    async fn propose_pinned_command(&self, caller: Option<api::Caller>, propose: ProposePinnedCommand) -> Result<BoardProposal, Refusal> {
        let placed = self.board_placed(caller, propose.session_id.as_ref()).await?;
        let may = self.board_act_allowed(&placed.project, BoardAct::Pinned).await?;
        let read = self.pinned_read(Some(std::slice::from_ref(&propose.command)))?;
        let Some(command) = read.first().map(pinned_one) else { return Err(self.proposal_refused("A pinned command is proposed with its id, title, repository and run.")) };
        let held = self.project_held(&placed.project).await?;
        if !held.repositories().iter().any(|one| one.as_str() == command.repository) {
            let name = held.name().as_str();
            let holds: Vec<&str> = held.repositories().iter().map(|one| one.as_str()).collect();
            let holding = match holds.as_slice() {
                [] => "It holds none.".to_string(),
                [one] => format!("It holds {one}."),
                [rest @ .., last] => format!("It holds {} and {last}.", rest.join(", ")),
            };
            return Err(self.proposal_refused(format!("Project {name} holds no repository {}. {holding}", command.repository)));
        }
        let replaces = held.values().look.pinned.iter().any(|one| one.id == command.id);
        self.board_change_as(&placed, may, BoardChange::PinnedCommand { command }, replaces).await
    }

    async fn note_decision(&self, caller: Option<api::Caller>, note: NoteDecision) -> Result<ProjectDecisions, Refusal> {
        let placed = self.board_placed(caller, note.session_id.as_ref()).await?;
        let may = self.board_act_allowed(&placed.project, BoardAct::Noting).await?;
        let question = note.question.trim().to_string();
        if question.is_empty() {
            return Err(Refusal::Unacceptable(self.board_refusal(DECISION_REFUSED, "A decision is noted with its question in plain words, and this one is blank.")));
        }
        let decision = ProjectDecision {
            id: self.mint().ulid().as_str().to_lowercase(),
            question,
            noted_by: placed.title.clone(),
            noted_at: Instant::from(&self.now()),
            outcome: None,
            settled_by: None,
            settled_at: None,
        };
        let proposal = self.board_change_as(&placed, may, BoardChange::Note { decision }, false).await?;
        Ok(ProjectDecisions { proposal: (!proposal.applied).then_some(proposal), ..self.decisions_kept(&placed.project).await? })
    }

    async fn settle_decision(self: Arc<Self>, caller: Option<api::Caller>, settle: SettleDecision) -> Result<ProjectDecisions, Refusal> {
        let placed = self.board_placed(caller, settle.session_id.as_ref()).await?;
        let may = self.board_act_allowed(&placed.project, BoardAct::Settling).await?;
        if may == JobsMay::Add {
            return self.decision_settled_now(&placed.project, &settle.decision, &settle.outcome, &placed.title).await;
        }
        let (decision, outcome) = self.decision_open(&placed.project, &settle.decision, &settle.outcome).await?;
        let proposal = self.board_change_held(&placed, BoardChange::Settle { decision, outcome }, false).await?;
        Ok(ProjectDecisions { proposal: Some(proposal), ..self.decisions_kept(&placed.project).await? })
    }

    async fn list_board_proposals(&self, project: String) -> Result<BoardProposals, Refusal> {
        self.project_held(&project).await?;
        self.board_proposals_held(&project).await
    }

    async fn approve_board_proposal(self: Arc<Self>, project: String, proposal: String) -> Result<BoardProposals, Refusal> {
        self.board_proposal_answered(&project, &proposal, true).await
    }

    async fn dismiss_board_proposal(self: Arc<Self>, project: String, proposal: String) -> Result<BoardProposals, Refusal> {
        self.board_proposal_answered(&project, &proposal, false).await
    }

    async fn list_pinned_commands(&self, project: String) -> Result<PinnedCommands, Refusal> {
        let held = self.project_held(&project).await?;
        let mut commands = Vec::new();
        for one in &held.values().look.pinned {
            let confirmed = self.store().lock().await.pinned_confirmed(&project, &one.id).map_err(|why| self.ledger_fault(why))?;
            let asks_first = every_run(one) || confirmed.as_deref() != Some(confirmed_as(one).as_str());
            commands.push(PinnedCommandShown { command: pinned_one(one), asks_first });
        }
        Ok(PinnedCommands { project, commands })
    }

    async fn run_pinned_command(self: Arc<Self>, project: String, command: String, run: RunPinnedCommand) -> Result<CheckoutRunUnderway, Refusal> {
        let held = self.project_held(&project).await?;
        let Some(one) = held.values().look.pinned.iter().find(|one| one.id == command).cloned() else {
            return Err(Refusal::NotFound(self.board_refusal(NO_SUCH_PINNED, format!("Project {project} pins no command {command}."))));
        };
        // A file edited by hand is read again here, as a Job's proposal was.
        let input_refused = |said: String| Refusal::Unacceptable(self.board_refusal(PINNED_INPUT_REFUSED, said));
        if let Some(fault) = pin_fault(&one) {
            return Err(input_refused(format!("The pinned command {} does not run: {fault}.", one.title)));
        }
        let filled = filled(&one, &run.inputs).map_err(input_refused)?;
        let every = every_run(&one);
        let kept_as = confirmed_as(&one);
        let confirmed = self.store().lock().await.pinned_confirmed(&project, &one.id).map_err(|why| self.ledger_fault(why))?;
        let asks = every || confirmed.as_deref() != Some(kept_as.as_str());
        let repository = ipc::ManifestId::carried(one.repository.clone());
        // Moved to the branch's tip on every call, so what he is asked about and what runs are the commit named here.
        let copy = match filled.branch.as_deref() {
            Some(branch) => Some(self.pinned_dir(&repository, Some(branch)).await?),
            None => None,
        };
        let commit = copy.as_ref().map(|copy| copy.commit.as_str());
        // Every run's yes is to the line he was shown, so a yes to other values asks again; a yes to another commit
        // than the branch is at now asks again too.
        let said_yes = run.confirmed && (!every || run.line.as_deref() == Some(filled.line.as_str())) && (run.commit.is_none() || run.commit.as_deref() == commit);
        if asks && !said_yes {
            let place = match (&filled.branch, commit) {
                (Some(branch), Some(commit)) => format!(" in the copy of {branch} at {commit}"),
                _ => String::new(),
            };
            let said = if one.is_plain() {
                format!("The pinned command {} runs `{}`, and that line asks before it runs.", one.title, one.run)
            } else if every {
                format!("The pinned command {} runs `{}`{place}, and it asks before every run.", one.title, filled.line)
            } else {
                format!("The pinned command {} runs `{}`{place}, and it asks before its first run.", one.title, filled.line)
            };
            let refusal = self.board_refusal(PINNED_UNCONFIRMED, said).with_field("line", ipc::WireValue::Str(filled.line.clone()));
            let refusal = match commit {
                Some(commit) => refusal.with_field("commit", ipc::WireValue::Str(commit.to_string())),
                None => refusal,
            };
            let Some(dry_run) = &filled.dry_run else { return Err(Refusal::IllegalMove(refusal)) };
            let dir = match &copy {
                Some(copy) => copy.path.clone(),
                None => self.pinned_dir(&repository, None).await?.path,
            };
            return Err(Refusal::IllegalMove(self.with_dry_run(refusal, dry_run, &dir).await));
        }
        let copy = copy.map(|copy| copy.path);
        let underway = Arc::clone(&self).start_pinned_run(&repository, &one.title, &filled.line, copy).await?;
        if asks && !every {
            let at = self.now();
            self.store().lock().await.keep_pinned_confirmed(&project, &one.id, &kept_as, at.as_str()).map_err(|why| self.ledger_fault(why))?;
        }
        Ok(underway)
    }

    async fn list_project_decisions(&self, project: String) -> Result<ProjectDecisions, Refusal> {
        self.decisions_kept(&project).await
    }

    async fn settle_project_decision(self: Arc<Self>, project: String, decision: String, settle: SettleDecision) -> Result<ProjectDecisions, Refusal> {
        self.decision_settled_now(&project, &decision, &settle.outcome, YOU).await
    }
}
