//! `list_to_review`: everything waiting on the person across a project's Jobs, in one list he answers in place. It
//! replaces Needs you as the place he looks. `crates/ipc/operations/list_to_review.toml` is the contract.
//!
//! **Each item is a row of its Job's Needs you**, read off the same `waiting_for`, so the two never disagree. The list
//! adds what tells one Job's item from another's: the Job, its sub project, its features, and the act that answers it.

use serde::{Deserialize, Serialize};

use crate::artifact_parts::ArtifactPart;
use crate::needs_you::NeedsYouRow;
use crate::sessions::{SessionFeature, SessionId};

/// Every item waiting on him, grouped: each sub project with one, oldest started first, then each feature in its
/// library's order, then the items of Jobs in neither. No group is empty.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToReview {
    /// The project asked, by id. Absent where every project's Jobs are listed, and the Jobs in no project with them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    pub groups: Vec<ToReviewGroup>,
    /// What Fleet asks itself, of a repository and in no Job's list, oldest first. In no group, since no Job holds
    /// it. Since 1 Dec 2026.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fleet: Vec<FleetAsk>,
}

/// One thing Fleet asks him itself, belonging to no Job. Answered with `answer_fleet_ask`, the row's id and a choice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FleetAsk {
    pub kind: FleetAskKind,
    /// Its id, text, since and options, drawn as a Job's question row is. `source` is `fleet_ask`, `act` an `answer`
    /// with the choices and no words, and `dismiss` `none`: a choice puts it away.
    pub row: NeedsYouRow,
    /// What Fleet read, one or two sentences.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
    /// The repository it is about, by Manifest id.
    pub manifest: String,
    /// The project asked, else the first that holds the repository. Absent where none does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
}

/// What Fleet asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FleetAskKind {
    /// Main is red and no Job is on it: `Start a fix`.
    RedMain,
    /// The disk is under the hold, so no new Job starts: `Drop them` where a pass has folders to drop, and `Leave them`.
    ShortDisk,
    /// A pull request new to Fleet, and the review tools its project names: `Run review` and `Not now`.
    NewPullRequest,
    /// A repository Fleet serves that no project of his holds, asked once ever: `Add to <project>` for each of his own,
    /// `New project` and `Keep it alone`. Since 1 Dec 2026.
    RepositoryInNoProject,
}

/// `answer_fleet_ask`: his pick on one of Fleet's asks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerFleetAsk {
    /// The row's id.
    pub id: String,
    /// An index into the row's options.
    pub choice: u32,
}

/// What a pick did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FleetAskAnswered {
    /// The Job a pick started: `Start a fix`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started: Option<SessionId>,
}

/// One heading and its items, each in the order its Job set with `order_waiting`, then oldest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToReviewGroup {
    pub head: ToReviewHead,
    pub items: Vec<ToReviewItem>,
}

/// What a group stands for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ToReviewHead {
    /// The Jobs of one sub project: the ones he picked, and the live ones that write to one of its features.
    SubProject(ToReviewSubProject),
    /// The Jobs in no sub project whose first feature, in the library's order, is this one.
    Feature(SessionFeature),
    /// The Jobs in no sub project that write to no feature. Last.
    Neither,
}

/// A sub project as an item names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToReviewSubProject {
    /// The sub project's id, as `list_sub_projects` answers it.
    pub id: String,
    /// What he named it.
    pub name: String,
    /// His words for what it is for, which head its group. A sub project kept before goals has its name.
    pub goal: String,
}

/// One thing waiting on him.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToReviewItem {
    pub kind: ToReviewKind,
    /// The item as the Job's Needs you draws it: its id, text, since, glyph, what pressing it does and how it is put
    /// away. `get_needs_you` for the Job answers the same row.
    pub row: NeedsYouRow,
    /// Its place among its Job's open asks, 1 first, as `waiting_for` carries it.
    pub order: u32,
    /// Why it stands there, one sentence: the Job's own, else Fleet's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
    pub job: ToReviewJob,
    /// The project the Job is filed in, by id. Absent for a Job in none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// The sub project the Job is one of. Absent for a Job in none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_project: Option<ToReviewSubProject>,
    /// The features the Job writes to now, as `SessionRecord.features` names them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<SessionFeature>,
    /// The operation that answers it here, with no Job to open.
    pub answer: ToReviewAnswer,
    /// The one part of an artifact drawn as the item's body: a drawing, takes, a table, a page or buttons. Absent
    /// where the item names no artifact, or its artifact holds only words or a prototype. Since 28 Nov 2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<ItemForm>,
}

/// An item's body: one part of one of the Job's artifacts, as `get_job_artifacts` reads it. **The Job's own artifact
/// and part types**, so a client draws and answers it as it does on the Job. Since 28 Nov 2026.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemForm {
    /// The artifact's id, as `JobArtifact::id`, which `answer_part` names.
    pub artifact: String,
    pub part: ArtifactPart,
}

/// The Job an item comes from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToReviewJob {
    pub id: SessionId,
    /// Its title, else its id.
    pub title: String,
}

/// What an item is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToReviewKind {
    /// A plan awaiting his approval.
    Plan,
    /// A sketch that asks.
    Sketch,
    /// A page under `.armada/documents/` that asks.
    Document,
    /// A draft the Job proposed.
    Draft,
    /// Branches offered to try: the Job's open Ready to try cards.
    ReadyToTry,
    /// Two Jobs write the same files and have not agreed which lands first.
    Clash,
    /// A sub project's orchestrator says its goal is met, and asks him to agree.
    GoalMet,
    /// Anything else with choices or an answer, the Job's own or Fleet's.
    Question,
    /// Something the Job asked him to do, then mark done.
    ToDo,
    /// A page to walk.
    Walk,
    /// A command to run, or steps to follow.
    Command,
    /// A pull request to open.
    PullRequest,
    /// A restart the Job asked for.
    Restart,
    /// The Job said it is done.
    Done,
}

/// The operation that answers an item, tagged by `op`. Each is an existing one; the list adds none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ToReviewAnswer {
    /// Approve, or send back with notes: `answer_items` with the Job's id and the row's id. A plan, a sketch, a page, a
    /// draft, a walk, or an item of the Job's that asks for his approval.
    AnswerItems,
    /// A choice, his words, or both: `answer_waiting` with the row's id. The row's act carries the choices.
    AnswerWaiting,
    /// Each open card, answered with `answer_ready_to_try` by its branch and tip.
    AnswerReadyToTry { cards: Vec<ToReviewCard> },
    /// He did it: `done_waiting` with the row's id.
    DoneWaiting,
    /// Press Start: `begin_session` on this Job, which may be the item's own or one it started.
    BeginSession { session_id: SessionId },
    /// Put away: `dismiss_waiting` with the row's id.
    DismissWaiting,
    /// No operation answers it: the row's act is the press, such as a command to copy, a restart or a pull request to
    /// open.
    Press,
}

/// A Ready to try card, as `answer_ready_to_try` takes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToReviewCard {
    pub branch: String,
    /// In full.
    pub tip: String,
    /// What the Job said the branch holds.
    pub about: String,
}
