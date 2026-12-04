//! A project's board as the fake answers it: every Job stands in no project, and every project holds nothing. What
//! is held, approved and run is `fleet`'s.

use std::sync::Arc;

use ipc::{
    BoardProposal, BoardProposals, CheckoutRunUnderway, JobProjectBoard, MetricReading, NoteDecision, PinnedCommands, ProjectDecisions,
    ProposeMetric, ProposePinnedCommand, ProposeProjectBoard, ReadProjectBoard, RunPinnedCommand, SettleDecision, WireError,
};

use super::FakeDaemon;
use crate::tests::shapes::run_id;
use crate::{Caller, ProjectBoards, Refusal};

fn in_no_project() -> Refusal {
    Refusal::Unacceptable(WireError::raised("fleet.job_in_no_project", "This Job is in no project, so it has no project board to read or change.", run_id()))
}

/// Answered with an empty list: a 404 here would read as a route the router lacks.
fn none_held(project: String) -> BoardProposals {
    BoardProposals { project, proposals: Vec::new() }
}

impl ProjectBoards for FakeDaemon {
    async fn read_project_board(&self, _caller: Option<Caller>, _read: ReadProjectBoard) -> Result<JobProjectBoard, Refusal> {
        Err(in_no_project())
    }

    async fn propose_project_board(&self, _caller: Option<Caller>, _propose: ProposeProjectBoard) -> Result<BoardProposal, Refusal> {
        Err(in_no_project())
    }

    async fn try_project_metric(&self, _caller: Option<Caller>, _propose: ProposeMetric) -> Result<MetricReading, Refusal> {
        Err(in_no_project())
    }

    async fn propose_metric(&self, _caller: Option<Caller>, _propose: ProposeMetric) -> Result<BoardProposal, Refusal> {
        Err(in_no_project())
    }

    async fn propose_pinned_command(&self, _caller: Option<Caller>, _propose: ProposePinnedCommand) -> Result<BoardProposal, Refusal> {
        Err(in_no_project())
    }

    async fn note_decision(&self, _caller: Option<Caller>, _note: NoteDecision) -> Result<ProjectDecisions, Refusal> {
        Err(in_no_project())
    }

    async fn settle_decision(self: Arc<Self>, _caller: Option<Caller>, _settle: SettleDecision) -> Result<ProjectDecisions, Refusal> {
        Err(in_no_project())
    }

    async fn list_board_proposals(&self, project: String) -> Result<BoardProposals, Refusal> {
        Ok(BoardProposals { project, proposals: Vec::new() })
    }

    async fn approve_board_proposal(self: Arc<Self>, project: String, _proposal: String) -> Result<BoardProposals, Refusal> {
        Ok(none_held(project))
    }

    async fn dismiss_board_proposal(self: Arc<Self>, project: String, _proposal: String) -> Result<BoardProposals, Refusal> {
        Ok(none_held(project))
    }

    async fn list_pinned_commands(&self, project: String) -> Result<PinnedCommands, Refusal> {
        Ok(PinnedCommands { project, commands: Vec::new() })
    }

    async fn run_pinned_command(self: Arc<Self>, _project: String, command: String, _run: RunPinnedCommand) -> Result<CheckoutRunUnderway, Refusal> {
        Err(Refusal::IllegalMove(WireError::raised("fleet.pinned_command_unconfirmed", format!("The pinned command {command} asks before it runs."), run_id())))
    }

    async fn list_project_decisions(&self, project: String) -> Result<ProjectDecisions, Refusal> {
        Ok(ProjectDecisions { project, decisions: Vec::new(), proposal: None })
    }

    async fn settle_project_decision(self: Arc<Self>, _project: String, decision: String, _settle: SettleDecision) -> Result<ProjectDecisions, Refusal> {
        Err(Refusal::IllegalMove(WireError::raised("fleet.decision_settled", format!("The decision {decision} is settled already."), run_id())))
    }
}
