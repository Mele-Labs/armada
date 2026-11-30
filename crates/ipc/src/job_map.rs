//! One map of the Jobs a Job started: what runs, what is queued behind what, what is planned and not yet
//! handed to a Job, and what is done. Fleet builds it for a parent and sends `job_map.changed` when
//! anything in it may have moved; Bridge and Pocket draw it as a card pinned over the parent's thread.
//! `docs/concepts/session/a-job-that-started-jobs.md`.
//!
//! **The map is read, never kept.** It is worked out from the records of the tree below the parent on
//! every `get_job_map`, so a client that missed an event reads it again and holds nothing stale.

use serde::{Deserialize, Serialize};

use crate::session_waits::StartCondition;
use crate::sessions::SessionId;
use crate::Instant;

/// The band of the card a Job stands in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobMapBand {
    /// Begun and not ended: running, or needing the person.
    Now,
    /// Started and not begun: held on its start card, or waiting on another Job.
    Next,
    /// A plan group written for a Job of its own and not yet handed to one.
    Later,
    /// Ended, merged or not.
    Done,
}

/// Where a node stands, in the words its glyph reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobMapState {
    Working,
    /// Running with nothing happening for the quiet threshold.
    Stuck,
    /// Begun, and an item waits on the person.
    Asking,
    Paused,
    /// On its start card, waiting for the person to press Start.
    Held,
    /// Waiting on another Job's condition.
    Queued,
    /// A plan group with no Job yet.
    Planned,
    /// Ended with a pull request merged.
    Merged,
    /// Ended without one.
    Ended,
}

/// The steps of a Job's workflow and the one it is on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobMapTrack {
    /// The step labels, in the workflow's order.
    pub steps: Vec<String>,
    /// The index in `steps` of the step it is on. Absent where Fleet has read none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<u32>,
}

/// What a begun Job is doing, as the Job view's Now panel reads it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobMapActivity {
    /// `Writing the round tests`: the account a small model wrote of the turn, else the latest tool call.
    pub text: String,
    /// When the account was written, for `· 4m`. Absent for a tool call, which Fleet keeps no time of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<Instant>,
}

/// An item of the Job's Needs you.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobMapAsk {
    /// The `waiting_for` item's id, which `answer_waiting` takes.
    pub id: String,
    pub text: String,
}

/// Where a pull request of the Job stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobMapPullState {
    /// Open, and the forge's checks have not finished or have not been read.
    Running,
    Passed,
    Failed,
    Merged,
}

/// The pull request the Job is on: its open one, else the newest it merged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobMapPull {
    pub number: u64,
    pub state: JobMapPullState,
}

/// One Job, or one plan group no Job has been handed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobMapNode {
    /// Unique in the map: the Job's id, or `plan:<starter>:<group>` for a group.
    pub id: String,
    /// The Job. Absent for a plan group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    /// The plan group's id in its starter's plan. Absent for a Job.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// The Job that started it, or whose plan holds the group: the map's own Job for a child, a child
    /// for a grandchild. A client nests a node under it.
    pub parent: SessionId,
    pub title: String,
    pub band: JobMapBand,
    pub state: JobMapState,
    /// Where it stands in the queue, from 1, for a node in `next`: the order the Jobs were started in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<u32>,
    /// Absent for a Job on no workflow and for a group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track: Option<JobMapTrack>,
    /// Absent for a Job that is not running and for one Fleet has read nothing of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity: Option<JobMapActivity>,
    /// What it asks the person. A start card is the state `held`, not an ask.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<JobMapAsk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull: Option<JobMapPull>,
}

/// A Job waits on another: drawn from the one waited on to the one that waits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobMapEdge {
    /// The Job waited on. Its id is a node's, or the map's own Job.
    pub from: SessionId,
    /// The id of the node that waits.
    pub to: String,
    pub condition: StartCondition,
    /// The title of the group or task a `group_done` or `task_done` condition names, as its plan has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// The condition holds now.
    pub met: bool,
    /// The Job waited on is itself waiting on the person: it asks, or sits on its start card. A client
    /// draws the edge amber.
    pub held_on_you: bool,
}

/// `get_job_map`: the Jobs below one Job, as one card draws them. Answered with this, and `job_map.changed`
/// says to read it again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobMap {
    /// The Job the map is of.
    pub session_id: SessionId,
    /// How many Jobs run at once under it: the most `now` is meant to hold. **Fleet holds a Job whose waits
    /// all hold as `queued` while this many below the Job run**, so it is the number now in force: the one the
    /// Job set for itself with `change_places`, else the machine's `limits.startedJobsAtOnce`.
    pub places: u8,
    /// Every Job below it and every plan group waiting for a Job, in the order the Jobs were started: a
    /// child, then its own descendants. A client sorts them into `band`s. Empty where it started none.
    pub nodes: Vec<JobMapNode>,
    pub edges: Vec<JobMapEdge>,
}

/// `job_map.changed`: something in the map of this Job may have moved, a Job below it or its own plan. A client
/// that shows the Job's map reads `get_job_map` again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobMapChanged {
    pub session_id: SessionId,
}

/// `change_places`: how many Jobs run at once below a Job, set for that Job alone. Answered with
/// [`PlacesChanged`].
///
/// **From the Job's own agent, placed by its connection, or from the person.** An agent's call names no
/// Job, and `session_id` there must be absent or its own; the person's names the Job.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangePlaces {
    /// The Job whose places change. The person's call names it; an agent's leaves it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    /// How many Jobs below it may run at once, from 1 to 8.
    pub places: u8,
}

/// What `change_places` answers: the Job and the number now in force for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacesChanged {
    pub session_id: SessionId,
    pub places: u8,
}
