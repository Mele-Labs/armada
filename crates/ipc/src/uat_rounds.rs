//! A UAT round: one suite run toward a release against an environment, the session Jobs that run it, the evidence each
//! step keeps, and his sign-off. `docs/concepts/uat-rounds.md`.

use serde::{Deserialize, Serialize};

use crate::{ids::Instant, CheckedBy, SessionId};

/// How a case or a step came out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaseResult {
    Passed,
    Failed,
    /// It could not run, for the reason in the note.
    Blocked,
}

/// What a step's check left behind, one kind per way a step is checked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Artefact {
    /// A picture of the screen: the file Fleet keeps with the session.
    Screenshot { path: String },
    /// The matching log lines, where they were read from, and when.
    Log { source: String, lines: Vec<String>, at: String },
    /// The request and its response, secrets already shown as `{{name}}`.
    Request { request: String, response: String },
    /// A command and what it printed.
    Command { command: String, output: String },
}

/// One step's evidence: the step, what was checked, how it came out, and what it left.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepEvidence {
    /// The step's place in the case's pinned version, from 1.
    pub step: u32,
    pub checked_by: CheckedBy,
    /// What was looked at, in plain words.
    pub checked: String,
    pub result: CaseResult,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artefact: Option<Artefact>,
}

/// A case's run in one session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaseRun {
    /// The session that ran it.
    pub session: SessionId,
    pub result: CaseResult,
    /// One line: why it failed or was blocked, or what was seen. May be empty for a pass.
    #[serde(default)]
    pub note: String,
    pub steps: Vec<StepEvidence>,
    pub at: Instant,
}

/// His waiver of a case that did not pass.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiver {
    pub reason: String,
    pub at: Instant,
}

/// A case as a round holds it: pinned at the version he had confirmed when the round started.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundCase {
    /// A `TestCase.id`.
    pub case: String,
    pub number: u32,
    /// The feature's slug. Absent for a sub project's own case.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    pub title: String,
    /// The version the round runs, whatever is written after.
    pub version: u32,
    /// Left out of this round in Pre-flight: never run, and not needed for sign-off.
    #[serde(default)]
    pub trimmed: bool,
    /// The newest run. Absent until one runs it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest: Option<CaseRun>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiver: Option<Waiver>,
}

/// Which cases a session runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionKind {
    /// The round's first: every case not trimmed.
    Full,
    /// After a fix: only the cases still failed or blocked.
    Retest,
}

/// A session of a round: one Job on the `uat` workflow.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundSession {
    pub session: SessionId,
    pub kind: SessionKind,
    /// The cases it runs, by `TestCase.id`.
    pub cases: Vec<String>,
    pub started_at: Instant,
}

/// A change made to the environment during a session, and how it was put back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnvironmentChange {
    pub session: SessionId,
    /// What was changed, in plain words, or the command that ran.
    pub what: String,
    /// The allowed command's name, or the saved request, where Fleet ran it on his allow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ran: Option<String>,
    /// How it was put back. Empty until the session says.
    #[serde(default)]
    pub put_back: String,
    pub at: Instant,
}

/// One round, whole.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UatRound {
    pub id: String,
    pub project: String,
    /// The suite: a feature's slug, or a sub project's id, the other absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_project: Option<String>,
    /// The release it tests toward, such as `0.9`.
    pub release: String,
    /// The version Set up expects each site to run.
    pub expected_version: String,
    /// The repository whose Requests file holds the environment.
    pub repository: String,
    /// The environment, by name. Never one marked production.
    pub environment: String,
    pub started_at: Instant,
    /// The Job that started it on his word. Absent where he started it from Bridge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_by: Option<SessionId>,
    pub cases: Vec<RoundCase>,
    /// Oldest first.
    #[serde(default)]
    pub sessions: Vec<RoundSession>,
    #[serde(default)]
    pub changes: Vec<EnvironmentChange>,
    /// His sign-off. **The round is frozen from then**: no session, result, trim or waiver.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_off_at: Option<Instant>,
}

/// `start_uat_round`: a round of one suite's confirmed cases.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartUatRound {
    /// The feature's slug. One of `feature` and `sub_project` is given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_project: Option<String>,
    /// The project's id. Bridge names it; a Job is placed by its connection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    pub release: String,
    pub expected_version: String,
    /// The repository whose Requests file holds `environment`. A Job's own where absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    pub environment: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// `get_uat_round`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetUatRound {
    pub round: String,
}

/// `list_uat_rounds`: a suite's rounds, or a project's.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListUatRounds {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_project: Option<String>,
}

/// Rounds, newest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UatRounds {
    pub rounds: Vec<UatRound>,
}

/// `trim_round_case`: leave a case out of a round in Pre-flight, or put it back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrimRoundCase {
    pub round: String,
    pub case: String,
    /// False puts it back.
    pub trimmed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// `start_uat_session`: the round's next session, a Job on the `uat` workflow.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartUatSession {
    pub round: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// What `start_uat_session` started.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UatSessionStarted {
    pub round: String,
    pub session: RoundSession,
}

/// `record_case_result`: the session Job's result for one of its cases, with each step's evidence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordCaseResult {
    pub round: String,
    pub case: String,
    pub result: CaseResult,
    #[serde(default)]
    pub note: String,
    pub steps: Vec<StepEvidence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// `waive_round_case`: his waiver of a case that did not pass. His alone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaiveRoundCase {
    pub round: String,
    pub case: String,
    pub reason: String,
}

/// `sign_off_uat_round`: his sign-off, once every case passed or is waived. His alone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignOffUatRound {
    pub round: String,
}
