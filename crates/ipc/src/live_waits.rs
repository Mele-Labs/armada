//! A live Job that waits on another Job: it pauses when its turn ends and Fleet resumes it when the
//! condition holds. `docs/concepts/session/pausing-a-job.md`, *A wait on another Job*.
//!
//! **The conditions are a start-after wait's** ([`StartCondition`]), read the same way against what
//! Fleet observes of the Job waited on. Only the pause the wait made lifts by itself: a Job the person
//! paused stays paused for his Resume, and his Resume drops the wait.

use serde::{Deserialize, Serialize};

use crate::session_starts::SessionLink;
use crate::session_waits::{StartCondition, WaitBy, WaitPull};
use crate::sessions::SessionId;

/// `wait_on_job`: a live Job waits on another until `condition` holds. Answered with the waiting Job's
/// `SessionRecord`, `live_wait` set.
///
/// **A Job's agent sets a wait on its own Job**, placed by its connection, and `session_id` is not read;
/// Bridge's call names the Job in `session_id`. A wait set again replaces the one there was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaitOnJob {
    /// The Job that waits. Bridge's call only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    /// The Job waited on: its address (`s-` and eight characters) or its id.
    pub on: String,
    #[serde(default)]
    pub condition: StartCondition,
}

/// `clear_wait`: drop a live Job's wait. A Job the wait paused is resumed; one the person paused stays
/// paused. Answered with the Job's `SessionRecord`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClearWait {
    /// The Job that waits. Bridge's call only: a Job's agent clears its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// Where a live wait stands, read off the Job's record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveWaitStanding {
    /// The Job still runs: it pauses when its turn ends.
    #[default]
    Due,
    /// A walk of the Job is open: it pauses at the end of a turn after the walk ends.
    HeldForWalk,
    /// The wait paused it, and Fleet resumes it when the condition holds.
    Paused,
    /// The person paused it, and it stays paused for his Resume whatever the wait does.
    PausedByYou,
}

/// A live Job's wait, on its `SessionRecord` until the condition holds or the wait is dropped.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveWait {
    /// The Job waited on.
    pub on: SessionLink,
    pub condition: StartCondition,
    /// The pull request a `pr_pushed` or `pr_lands` condition is on, once one has been seen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull: Option<WaitPull>,
    /// The title of the plan part a `group_done` or `task_done` names, as the plan has it now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part_title: Option<String>,
    pub by: WaitBy,
    #[serde(default)]
    pub standing: LiveWaitStanding,
    /// Fleet's sentence for it, such as `Paused until Fix login redirect merges`.
    pub said: String,
}
