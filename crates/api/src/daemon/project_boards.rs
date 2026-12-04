//! What a Job proposes for its project's board, and what he approves, dismisses, runs and settles there.
//! `docs/practices/protocol/projects.md`, *What a Job proposes*, *Pinned commands* and *Open decisions*.
//!
//! **Its own surface**, for [`Watches`](super::Watches)' reason: whole on its own, and half of it is the agent's. A Job
//! act takes the `caller` that places a hosted Job and reaches only that Job's project; the rest are Bridge's and name
//! the project in their path.

use std::future::Future;
use std::sync::Arc;

use ipc::{
    BoardProposal, BoardProposals, CheckoutRunUnderway, JobProjectBoard, MetricReading, NoteDecision, PinnedCommands, ProjectDecisions,
    ProposeMetric, ProposePinnedCommand, ProposeProjectBoard, ReadProjectBoard, RunPinnedCommand, SettleDecision,
};

use crate::daemon::Refusal;

#[api_twin::twin]
pub trait ProjectBoards: Send + Sync + 'static {
    /// `read_project_board` — what the Job's project keeps for its board, and the Job's proposals still held.
    /// [`Refusal::Unacceptable`] (`fleet.job_in_no_project`) for a Job in no project.
    fn read_project_board(&self, caller: Option<crate::Caller>, read: ReadProjectBoard) -> impl Future<Output = Result<JobProjectBoard, Refusal>> + Send;

    /// `propose_project_board` — a layout, held until he approves or dismisses it.
    fn propose_project_board(&self, caller: Option<crate::Caller>, propose: ProposeProjectBoard) -> impl Future<Output = Result<BoardProposal, Refusal>> + Send;

    /// `try_project_metric` — a recipe run once for the Job's project, nothing kept.
    fn try_project_metric(&self, caller: Option<crate::Caller>, propose: ProposeMetric) -> impl Future<Output = Result<MetricReading, Refusal>> + Send;

    /// `propose_metric` — a recipe tried, and held where it read. [`Refusal::Unacceptable`] (`fleet.metric_unreadable`)
    /// for one that cannot read, and nothing is held.
    fn propose_metric(&self, caller: Option<crate::Caller>, propose: ProposeMetric) -> impl Future<Output = Result<BoardProposal, Refusal>> + Send;

    /// `propose_pinned_command` — a command for the Checks block, held until he approves or dismisses it.
    fn propose_pinned_command(&self, caller: Option<crate::Caller>, propose: ProposePinnedCommand) -> impl Future<Output = Result<BoardProposal, Refusal>> + Send;

    /// `note_decision` — a question the project waits on him for, kept in its file.
    fn note_decision(&self, caller: Option<crate::Caller>, note: NoteDecision) -> impl Future<Output = Result<ProjectDecisions, Refusal>> + Send;

    /// `settle_decision` — the Job's outcome of one of its project's decisions.
    fn settle_decision(self: Arc<Self>, caller: Option<crate::Caller>, settle: SettleDecision) -> impl Future<Output = Result<ProjectDecisions, Refusal>> + Send;

    /// `list_board_proposals` — every proposal held for the project, the oldest first.
    fn list_board_proposals(&self, project: String) -> impl Future<Output = Result<BoardProposals, Refusal>> + Send;

    /// `approve_board_proposal` — the proposal written into the project's file, and the Job told.
    fn approve_board_proposal(self: Arc<Self>, project: String, proposal: String) -> impl Future<Output = Result<BoardProposals, Refusal>> + Send;

    /// `dismiss_board_proposal` — the proposal dropped, and the Job told.
    fn dismiss_board_proposal(self: Arc<Self>, project: String, proposal: String) -> impl Future<Output = Result<BoardProposals, Refusal>> + Send;

    /// `list_pinned_commands` — the project's pinned commands, each saying whether its next run asks him first.
    fn list_pinned_commands(&self, project: String) -> impl Future<Output = Result<PinnedCommands, Refusal>> + Send;

    /// `run_pinned_command` — one run of a pinned command in its repository's main checkout. [`Refusal::IllegalMove`]
    /// (`fleet.pinned_command_unconfirmed`) for one that asks first and was not confirmed.
    fn run_pinned_command(self: Arc<Self>, project: String, command: String, run: RunPinnedCommand) -> impl Future<Output = Result<CheckoutRunUnderway, Refusal>> + Send;

    /// `list_project_decisions` — the project's decisions, open and settled.
    fn list_project_decisions(&self, project: String) -> impl Future<Output = Result<ProjectDecisions, Refusal>> + Send;

    /// `settle_project_decision` — his outcome of one of the project's decisions.
    fn settle_project_decision(self: Arc<Self>, project: String, decision: String, settle: SettleDecision) -> impl Future<Output = Result<ProjectDecisions, Refusal>> + Send;
}
