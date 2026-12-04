//! What a Job changes on its project's board, held as a proposal until the person approves or dismisses it, and what
//! the board keeps beside its layout: pinned commands and open decisions. `docs/practices/protocol/projects.md`,
//! *What a Job proposes*.
//!
//! **A Job reaches only the project its session stands in**, so no Job act names a project: Fleet places the Job by its
//! connection, or by `session_id` where the connection places none, and reads the project off it.

use serde::{Deserialize, Serialize};

use crate::{BoardLayout, Instant, MetricRecipe, SessionId};

/// A command pinned to the board's Checks block: one shell line, run in a member repository's main checkout.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinnedCommand {
    /// Unique in the project, lower case with dashes.
    pub id: String,
    pub title: String,
    /// The member repository it runs in, by its Manifest id: one the project holds.
    pub repository: String,
    /// The shell line.
    pub run: String,
}

/// A pinned command as Bridge draws it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinnedCommandShown {
    #[serde(flatten)]
    pub command: PinnedCommand,
    /// **Whether its next run asks him first**: true until he confirms a run of this exact line on this Mac, and again
    /// once the line changes.
    pub asks_first: bool,
}

/// `list_pinned_commands`' answer, in the file's order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinnedCommands {
    pub project: String,
    pub commands: Vec<PinnedCommandShown>,
}

/// `run_pinned_command`. **`confirmed` is his yes to a command that asks first**; one that does not ask runs either way.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunPinnedCommand {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub confirmed: bool,
}

/// A question the project waits on him for. Open until it has an `outcome`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectDecision {
    pub id: String,
    pub question: String,
    /// The Job's title that noted it, or `you`.
    pub noted_by: String,
    pub noted_at: Instant,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settled_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settled_at: Option<Instant>,
}

/// `list_project_decisions`' answer: open and settled, in the order noted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectDecisions {
    pub project: String,
    pub decisions: Vec<ProjectDecision>,
    /// **What a Job's note or settle is held as** where the project asks him first: the file is unchanged until he
    /// approves it. Absent where it was written at once, and from every read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<BoardProposal>,
}

/// What a proposal would change on the project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BoardChange {
    /// The board's layout, whole.
    Layout { layout: BoardLayout },
    /// A metric recipe, added or replacing the one of its id, with its block at the bottom of a saved board.
    Metric { recipe: MetricRecipe },
    /// A pinned command, added or replacing the one of its id.
    PinnedCommand { command: PinnedCommand },
    /// An open decision to note, whole as the file would keep it.
    Note { decision: ProjectDecision },
    /// An open decision, by its id, to settle with `outcome`.
    Settle { decision: String, outcome: String },
}

/// One change a Job proposed, held by Fleet until he approves or dismisses it. **One a Job for the layout, and one a Job
/// for each recipe or command id**: proposing again replaces the held one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardProposal {
    pub id: String,
    pub project: String,
    pub job: SessionId,
    /// The Job's title, which the board draws the dashed proposal with.
    pub job_title: String,
    pub proposed_at: Instant,
    /// What Needs you asks of it, in plain words.
    pub question: String,
    /// **It replaces what the project keeps by its id**, a recipe or a pinned command; a layout always replaces the
    /// one kept. Absent where it adds.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub replaces: bool,
    pub change: BoardChange,
    /// **The project's file holds it already**, since the project lets Jobs make this kind of change straight away:
    /// nothing waits on him, and no other read lists it. Absent where it is held for his answer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub applied: bool,
}

/// `list_board_proposals`' answer, `approve_board_proposal`'s and `dismiss_board_proposal`'s, and
/// `board_proposals.changed`: every proposal held for the project, the oldest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardProposals {
    pub project: String,
    pub proposals: Vec<BoardProposal>,
}

/// `read_project_board`: a Job's read of its own project's board.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadProjectBoard {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// `read_project_board`'s answer: what the project's file keeps for its board, and the Job's own proposals held.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobProjectBoard {
    pub project: String,
    /// The repositories the project holds, by the ids a pinned command's `repository` names.
    #[serde(default)]
    pub repositories: Vec<String>,
    /// Absent where the project saved none, and Bridge draws its preset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<BoardLayout>,
    pub metrics: Vec<MetricRecipe>,
    pub pinned: Vec<PinnedCommand>,
    pub decisions: Vec<ProjectDecision>,
    /// This Job's proposals still waiting on him.
    pub proposals: Vec<BoardProposal>,
}

/// `propose_project_board`: the layout whole.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProposeProjectBoard {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    pub layout: BoardLayout,
}

/// `try_project_metric` and `propose_metric`: a recipe run once and kept nowhere, or run and proposed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProposeMetric {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    pub recipe: MetricRecipe,
}

/// `propose_pinned_command`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProposePinnedCommand {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    pub command: PinnedCommand,
}

/// `note_decision`: a question in plain words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoteDecision {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    pub question: String,
}

/// `settle_decision` from a Job, and `settle_project_decision` from Bridge, which names the decision in its path and
/// sends neither `session_id` nor `decision`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettleDecision {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub decision: String,
    pub outcome: String,
}
