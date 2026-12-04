//! A repository's open issues, as Fleet read them from its tracker. #91,
//! `docs/concepts/tracker.md`.

use serde::{Deserialize, Serialize};

use crate::{Instant, ManifestId};

/// One open issue. Every string is the tracker's own, unedited.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackedIssue {
    /// The tracker's own name for it, as a person writes it: `#123` on the forge, `ABC-123` on
    /// Jira. Bridge draws it as it is.
    pub reference: String,
    pub title: String,
    /// The tracker's address for it: what a dispatch from it sends as the request.
    pub url: String,
    pub labels: Vec<String>,
    pub assignees: Vec<String>,
    pub updated_at: Instant,
    /// The start of its body, whitespace folded.
    pub excerpt: String,
    /// The tracker says a pull request already closes it.
    pub linked_pull_request: bool,
    /// Who opened it, by login. Absent where the tracker did not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// Open on a plain list; a search may answer closed ones too.
    pub state: IssueState,
    /// Everything else the tracker said of it, under its own names. A field with no values is left out.
    pub fields: Vec<IssueField>,
    /// The Jobs holding this issue on the ledger, by id, whichever tracker it is on. Bridge joins them
    /// with the Jobs it already has.
    pub holders: Vec<String>,
}

/// One of an issue's fields that Armada has no slot for, under the tracker's own name for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueField {
    pub name: String,
    /// Each a display string.
    pub values: Vec<String>,
}

/// `list_issues`' answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueList {
    pub manifest_id: ManifestId,
    /// When the tracker was read for this list.
    pub fetched_at: Instant,
    pub issues: Vec<TrackedIssue>,
    /// Why this list is older than asked for: the tracker would not answer the
    /// read just tried, in its own words. Absent on a fresh list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stale: Option<String>,
    /// How many more issues matched past `?limit=`. Absent where none were left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_out: Option<u32>,
}

/// `list_project_issues`' answer: the open issues of the tracker a project names, as `IssueList` carries a repository's.
/// `holders` are the Jobs holding each issue in any repository the project holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectIssueList {
    /// The project's id.
    pub project: String,
    /// When the tracker was read for this list.
    pub fetched_at: Instant,
    pub issues: Vec<TrackedIssue>,
    /// Why this list is older than asked for, in the tracker's own words. Absent on a fresh list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stale: Option<String>,
}

/// Whether the tracker holds an issue open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueState {
    Open,
    Closed,
}

/// `get_issue`' answer: one issue by reference, open or closed. Every string is the tracker's own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueRead {
    /// As [`TrackedIssue::reference`].
    pub reference: String,
    pub title: String,
    pub url: String,
    pub state: IssueState,
    /// The whole body, markdown as written. [`TrackedIssue::excerpt`] is its start.
    pub body: String,
    /// Who opened it, by login. Empty where the account is gone.
    pub author: String,
    pub opened_at: Instant,
    pub labels: Vec<String>,
    pub assignees: Vec<String>,
    /// Oldest first. The tracker's first hundred.
    pub comments: Vec<IssueComment>,
    /// The pull requests that close it or name it, by address, each once.
    pub linked_pull_requests: Vec<LinkedPullRequest>,
    /// As [`TrackedIssue::fields`].
    pub fields: Vec<IssueField>,
    /// As [`TrackedIssue::holders`].
    pub holders: Vec<String>,
}

/// One comment on an issue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueComment {
    /// By login. Empty where the account is gone.
    pub author: String,
    pub at: Instant,
    pub body: String,
}

/// A pull request that closes an issue or names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkedPullRequest {
    pub number: u64,
    pub title: String,
    pub url: String,
    pub state: LinkedPullRequestState,
}

/// Where a linked pull request stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkedPullRequestState {
    Open,
    Merged,
    Closed,
}
