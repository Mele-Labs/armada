//! The review tools a rule ran on a Job's pull request, as the Job's thread draws them, the Job's
//! `mark_check_finding` and `ready_for_checks`, the owner's acts on a finding and on the cap, and the card of
//! what was left. `docs/practices/protocol/the-checks-a-rule-runs-on-a-pull-request.md`.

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
    /// A run would pass the rule's `cap_cents` for this pull request, and waits for the owner.
    HeldAtCap,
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

/// What the Job, or the owner after it, said of a finding. **`unmarked` is what nobody has said**, and
/// Bridge draws it as for the owner.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FindingMark {
    /// Fixed in this commit, which Fleet read on the pull request's branch.
    Fixed { commit: String },
    /// The Job brought it to the owner instead.
    ForOwner,
    Unmarked,
    /// The Job holds the finding wrong, and its reason is the finding's `why`.
    Disputed,
    /// The owner cleared it. `reason` is his line, or the Job's dispute where he agreed with it.
    Waived { reason: String },
    /// The owner sent it back to the Job for one more round.
    SentBack,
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
    /// Its tool is blocking on the rule, so while it is open it holds the merge.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blocking: bool,
}

/// One tool of a set.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrCheckTool {
    /// The tool's id, as the review tools name it.
    pub id: String,
    pub name: String,
    pub state: PrCheckToolState,
    /// The rule sets it blocking. Absent is advisory.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blocking: bool,
    /// Why a failed tool failed, in Fleet's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed: Option<String>,
    /// In the order the tool gave them. Empty while it runs and where it found nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<PrCheckFinding>,
}

/// `mark_check_finding`'s body. `POST /sessions/check_findings`. **Exactly one of `fixed`, `for_owner` and
/// `disputed`.**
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
    /// The Job holds the finding wrong. `why` is then its reason, and is required.
    #[serde(default)]
    pub disputed: bool,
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

/// `ready_for_checks`'s body: the Job says its pull request is ready, which runs the tools set `on` `ready`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadyForChecks {
    /// Which session. **Read only where the connection places no hosted session**, as `MarkCheckFinding`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// What `ready_for_checks` and `release_check_cap` answer: the tools started on the pull request, at the head they read.
/// Empty where no tool applies, or none was held.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChecksStarted {
    pub number: u64,
    /// The head the tools read. Absent where none started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    /// The ids of the tools started, or answered from a result kept for that head.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<String>,
    /// Each tool that would not start, with Fleet's reason.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refused: Vec<String>,
}

/// `waive_check_finding`'s body: the owner clears one finding, with a line of reason kept with the pull request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaiveCheckFinding {
    /// `owner/name`, as the forge names the repository.
    pub repository: String,
    pub number: u64,
    /// The finding's id, `risks-1`.
    pub finding: String,
    pub reason: String,
}

/// `send_back_check_finding`'s body: the owner sends one finding back to the Job for one more round.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendBackCheckFinding {
    /// `owner/name`, as the forge names the repository.
    pub repository: String,
    pub number: u64,
    /// The finding's id, `risks-1`.
    pub finding: String,
}

/// `dismiss_check_finding`'s body, and its answer: the owner takes one finding off his card. The Job is told
/// nothing, and the merge is held as it was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DismissCheckFinding {
    /// `owner/name`, as the forge names the repository.
    pub repository: String,
    pub number: u64,
    /// The finding's id, `risks-1`, or a tool's id for its failure to run.
    pub finding: String,
}

/// `rule_on_dispute`'s body: the owner rules on the Job's dispute. `agree` waives the finding with the
/// Job's reason, and not agreeing sends it back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleOnDispute {
    /// `owner/name`, as the forge names the repository.
    pub repository: String,
    pub number: u64,
    /// The finding's id, `risks-1`.
    pub finding: String,
    pub agree: bool,
}

/// `release_check_cap`'s body: the owner lets the runs held past one pull request's `cap_cents` go on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseCheckCap {
    /// `owner/name`, as the forge names the repository.
    pub repository: String,
    pub number: u64,
}

/// The card in Needs you for one pull request whose fix round left something.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckLeftovers {
    /// `owner/name`, as the forge names the repository, or its manifest id where the forge gave no name. The
    /// owner's acts take either.
    pub repository: String,
    pub number: u64,
    /// The pull request's title.
    pub title: String,
    /// What is left, blocking first. A tool that failed to run is one finding here.
    pub findings: Vec<CheckLeftover>,
    /// How many findings the Job fixed in its round.
    pub fixed: u32,
    /// A blocking finding is still open, so the merge is held.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub merge_held: bool,
    /// Runs a rule would start wait past the pull request's `cap_cents`, until the owner calls `release_check_cap`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub held_at_cap: bool,
    /// The rule's cost cap on the pull request's review runs, in cents. Absent where the rule names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap_cents: Option<u32>,
}

/// One finding left on the card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckLeftover {
    /// The finding's id, `risks-1`.
    pub id: String,
    /// The tool's name.
    pub tool: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blocking: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<ReviewPlace>,
    pub title: String,
    /// A sentence or two on what is wrong. For a tool that failed to run, Fleet's reason.
    pub detail: String,
    pub mark: FindingMark,
    /// The Job's sentence with its mark: for `disputed`, its reason. Absent where it gave none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Up to 12 of the lines `place` names, from its start, as the pull request's head holds them. Absent where the
    /// finding names no place or Fleet could not read them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<String>,
}

/// The ask in Needs you for one pull request whose Ask me checks matched a moment and wait for the owner's OK before
/// any runs. One a pull request: another moment that matches adds its checks to it, each once. Answered with
/// `run_asked_checks` and `skip_asked_checks`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckAsk {
    /// `owner/name`, as the forge names the repository, or its manifest id where the forge gave no name. The
    /// owner's acts take either.
    pub repository: String,
    pub number: u64,
    /// The pull request's title.
    pub title: String,
    /// Each check waiting, in the order it was first asked.
    pub checks: Vec<AskedCheck>,
    /// A blocking check waits, so the merge and the Job's `all_done` are held until it is run or skipped.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub merge_held: bool,
}

/// One Ask me check waiting on a pull request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskedCheck {
    /// The tool's id, `sql-safety`.
    pub id: String,
    /// The tool's name, `SQL safety`.
    pub name: String,
    /// The model it runs on: its file's own, else the project's review model.
    pub model: String,
    /// Where it applies, as the rule narrows it. Absent is everywhere.
    #[serde(default, skip_serializing_if = "crate::RuleNarrowing::is_empty")]
    pub scope: crate::RuleNarrowing,
    /// Once run, an open finding of it holds the merge; while it waits, it holds the merge itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blocking: bool,
}

/// `run_asked_checks`'s body: the owner runs the ticked checks of a pull request's ask now. **Every check of the ask
/// not named is skipped in the same act**, so the ask is gone after it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunAskedChecks {
    /// `owner/name`, as the forge names the repository.
    pub repository: String,
    pub number: u64,
    /// The ids of the checks to run.
    pub tools: Vec<String>,
}

/// `skip_asked_checks`'s body: the owner skips checks of a pull request's ask. The ask shrinks, or goes once none is left.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkipAskedChecks {
    /// `owner/name`, as the forge names the repository.
    pub repository: String,
    pub number: u64,
    /// The ids of the checks to skip. Absent skips every one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<String>>,
}

/// What `run_asked_checks` and `skip_asked_checks` answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckAskAnswered {
    pub number: u64,
    /// The head the started checks read. Absent where none started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    /// The ids of the checks started, or answered from a result kept for that head.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub started: Vec<String>,
    /// The ids of the checks skipped.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<String>,
    /// Each check that would not start, or was not asked, with Fleet's reason.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refused: Vec<String>,
}
