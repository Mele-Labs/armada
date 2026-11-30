//! A feature's test cases, and a sub project goal's: the acts a Job drafts and imports them with, his edit and confirm,
//! and the rows the reads answer. `docs/concepts/feature-catalog.md`, *Test cases*.

use serde::{Deserialize, Serialize};

use crate::{ids::Instant, SessionId};

/// How a step is checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckedBy {
    /// What the screen shows.
    Screen,
    /// A line in the logs.
    Log,
    /// A request and its response.
    Request,
    /// A command's output.
    Command,
}

/// One step of a case.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestStep {
    /// What is done, in plain words.
    pub does: String,
    pub checked_by: CheckedBy,
    /// What the check looks for.
    pub check: String,
}

/// A case's words: what a version holds and what a write gives.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestCaseWords {
    pub title: String,
    /// The account, data and environment the case needs. Empty where it needs none.
    #[serde(default)]
    pub preconditions: String,
    /// At least one.
    pub steps: Vec<TestStep>,
    /// What passing looks like.
    pub expected: String,
}

/// Who wrote a version.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaseSource {
    /// A Job drafted it, or edited it.
    Drafted,
    /// A Job imported it from a sheet or a doc.
    Imported,
    /// He wrote it, from Bridge.
    Written,
}

/// One version of a case's words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestCaseVersion {
    /// From 1.
    pub version: u32,
    pub words: TestCaseWords,
    pub source: CaseSource,
    /// What an import came from. Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The Job that wrote it. Absent for his own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<String>,
    pub written_at: Instant,
    /// His confirm. Absent until he confirms it; his own version is confirmed as he writes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirmed_at: Option<Instant>,
}

/// One case, at its newest version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestCase {
    pub id: String,
    /// Within its feature or its sub project, from 1, never reused.
    pub number: u32,
    /// The feature's slug. Absent for a sub project's case.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    /// The sub project's id. Absent for a feature's case.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_project: Option<String>,
    pub latest: TestCaseVersion,
    /// The version a round runs: the newest he confirmed. Absent while he has confirmed none, so the case does not run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runnable: Option<u32>,
}

/// `draft_test_cases`: this Job drafts cases for one feature, or for one sub project's goal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftTestCases {
    /// The feature's slug. One of `feature` and `sub_project` is given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    /// The sub project's id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_project: Option<String>,
    /// The project's id. **Read only where the Job's repository is in more than one project and the slug is in each.**
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    pub cases: Vec<TestCaseWords>,
    /// Which session. **Read only where the connection places no hosted session**, as `AllDone`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// `import_test_cases`: this Job keeps cases a sheet or a doc already held.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportTestCases {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_project: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// What they came from: the sheet's address, or the doc's name.
    pub from: String,
    pub cases: Vec<TestCaseWords>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// What `draft_test_cases` and `import_test_cases` kept, in the order given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestCasesKept {
    pub cases: Vec<TestCase>,
}

/// `list_test_cases`: one suite's cases.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListTestCases {
    /// The project's id. Bridge names it; a Job is placed by its connection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// One of `feature` and `sub_project` is given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_project: Option<String>,
    /// Only the cases with a version he confirmed.
    #[serde(default)]
    pub runnable: bool,
}

/// One suite's cases, by number.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestCases {
    pub cases: Vec<TestCase>,
}

/// `get_test_case`: one case with every version of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestCaseHistory {
    pub case: TestCase,
    /// Oldest first.
    pub versions: Vec<TestCaseVersion>,
}

/// `write_test_case`: a new case, or a new version of one. His is confirmed as he writes it; a Job's waits for his confirm.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WriteTestCase {
    /// The case a new version is of. Absent for a new case, which names `feature` or `sub_project`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub case: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_project: Option<String>,
    /// The project's id. Bridge names it for a new case.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    pub words: TestCaseWords,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// `confirm_test_case`: his confirm of the version he read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfirmTestCase {
    pub case: String,
    pub version: u32,
}
