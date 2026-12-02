//! The review tools a rule ran on a Job's pull request when it opened, as the Job's thread draws them,
//! and the Job's `mark_check_finding`. `docs/practices/protocol/the-checks-a-rule-runs-on-a-pull-request.md`.

use serde::{Deserialize, Serialize};

use crate::{ReviewPlace, SessionId};

/// Whether every tool of a set has ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrChecksState {
    /// A tool is still queued or reading.
    Running,
    /// Every tool is done or failed, and the Job was told.
    Finished,
}

/// Where one tool of a set stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrCheckToolState {
    /// Queued, or reading the pull request.
    Running,
    Done,
    /// It ended with no answer that held up, and `failed` says why.
    Failed,
}

/// What the Job said of a finding. **`unmarked` is what it has not said**, and Bridge draws it as for the owner.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FindingMark {
    /// Fixed in this commit, which Fleet read on the pull request's branch.
    Fixed { commit: String },
    /// The Job brought it to the owner instead.
    ForOwner,
    Unmarked,
}

/// One thing a tool found, as the Job was told it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrCheckFinding {
    /// The tool's id and the finding's place in its list, `risks-1`. The id `mark_check_finding` takes.
    pub id: String,
    /// The finding's title.
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<ReviewPlace>,
    pub mark: FindingMark,
    /// The sentence the Job gave with its mark. Absent where it gave none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// One tool of a set.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrCheckTool {
    /// The tool's id, as the review tools name it.
    pub id: String,
    pub name: String,
    pub state: PrCheckToolState,
    /// Why a failed tool failed, in Fleet's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed: Option<String>,
    /// In the order the tool gave them. Empty while it runs and where it found nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<PrCheckFinding>,
}

/// `mark_check_finding`'s body. `POST /sessions/check_findings`. **Exactly one of `fixed` and `for_owner`.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkCheckFinding {
    /// Which session. **Read only where the connection places no hosted session**, as `FinishUp`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    /// The pull request the set ran on.
    pub number: u64,
    /// The finding's id, as the Job was told it.
    pub finding: String,
    /// The commit that fixed it, which must be on the pull request's branch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixed: Option<String>,
    /// The Job is not fixing it and brings it to the owner.
    #[serde(default)]
    pub for_owner: bool,
    /// One sentence on why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// What `mark_check_finding` answers: the finding as it now stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckFindingMarked {
    pub number: u64,
    pub finding: String,
    pub mark: FindingMark,
}
