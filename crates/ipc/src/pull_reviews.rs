//! The pull requests waiting on a person, as five lists read from the forge, and the acts a
//! review makes on one: a line comment, a reply, a resolve. `docs/concepts/pull-review.md`.
//!
//! **Read when the person opens the Reviews tab or presses Refresh, and never polled.** Armada
//! does not watch other people's pull requests. A pull request is named by its repository and
//! its number, as everywhere in `pull_requests.rs`, and **any open pull request of a repository
//! Fleet serves can be listed and read here**, whoever opened it and whether or not a Session
//! holds it.

use serde::{Deserialize, Serialize};

use crate::ids::{Instant, ManifestId};
use crate::pull_requests::PullRequestReviewState;

/// The four lists the forge answers, and the fifth from Fleet's own runs. A pull request can be on
/// several of the four.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PullReviewList {
    /// Review requested of the person by name.
    Requested,
    /// Review requested of a team the person is on, and not of them by name.
    Team,
    /// Assigned to the person on the forge.
    Assigned,
    /// Opened by the person: the account Armada is signed in as, else the forge command line's.
    Mine,
    /// One the person ran a review tool on in Armada and that is on none of the other four: from
    /// Fleet's own record of review runs, then read from the forge by number.
    Reviewing,
}

/// What a row's forge checks have come to. Not Armada's Checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PullReviewChecks {
    Passed,
    Failed,
    /// Some have not finished and none has failed, or the repository runs none.
    Running,
}

/// One pull request on one list: what a row of the list draws.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullReviewRow {
    pub manifest_id: ManifestId,
    /// `owner/name`, as the forge names the repository.
    pub repository: String,
    pub number: u64,
    pub title: String,
    /// The branch it is opened from.
    pub branch: String,
    /// Where it is on the forge.
    pub address: String,
    pub draft: bool,
    pub checks: PullReviewChecks,
    pub review: PullRequestReviewState,
    /// The commit the branch is at, whole.
    pub head: String,
    pub author: String,
    /// RFC 3339.
    pub updated_at: String,
    /// RFC 3339, when he was last asked to review it: the forge's own time of the request, else when
    /// Fleet first saw him asked by name. Absent off the `requested` and `team` lists, and where
    /// neither knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_at: Option<String>,
    /// The team asked, as the forge names it, on the `team` list only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
    /// The Session of the person's that holds the pull request, from the ledger Fleet already
    /// keeps of who owns one. Absent where none does, and then a note on it stays in Armada.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holder: Option<crate::review_runs::PullReviewHolder>,
    /// The head the person last left it at. Absent where he never has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<crate::pull_review_memory::PullSeen>,
    /// His own latest submitted review of it. Absent where he has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub my_review: Option<crate::pull_review_memory::PullMyReview>,
    /// Where it stands in his inbox, worked out by Fleet from `seen`, `head` and `my_review`.
    #[serde(default)]
    pub inbox: crate::pull_review_memory::PullInbox,
    /// He ran a review tool on it in Armada, at any head: a tool, the change sets or the overview.
    /// On a row of any list. False from a Fleet before it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reviewing: bool,
    /// He ignored it and it has not been asked of him since.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ignored: bool,
}

/// `get_review_lists`: the five lists, one forge call each, at most [`MOST_PER_LIST`] a list
/// and newest-updated first, `reviewing` newest run first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullReviewLists {
    /// Who the person is on the forge: the "mine" login, the account Armada is signed in as for
    /// the repository, else the forge command line's. Their own words on a thread are signed so.
    pub me: String,
    /// RFC 3339, when Fleet read the lists.
    pub fetched_at: String,
    pub requested: Vec<PullReviewRow>,
    pub team: Vec<PullReviewRow>,
    pub assigned: Vec<PullReviewRow>,
    pub mine: Vec<PullReviewRow>,
    /// Open pull requests he ran a review tool on that are on none of the four lists above, newest
    /// run first, at most [`MOST_PER_LIST`]. Every row has `reviewing`. Empty from a Fleet before it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reviewing: Vec<PullReviewRow>,
    /// The lists the forge would not answer. **Their rows above are empty and say nothing**, so
    /// a reader keeps what it last held for them. All four silent is a 500
    /// `fleet.review_lists_unreadable` and no body. **The forge's rate limit with nothing kept to show**
    /// is a 500 `fleet.review_lists_rate_limited` instead, its `fields.until` the time to try again
    /// as RFC 3339, absent where none was named; a no token or an unanswering forge is the
    /// first code with a sentence that says which.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub silent: Vec<PullReviewList>,
    /// Present where **the forge is rate-limiting us and these are the lists Fleet last read**, at
    /// `fetched_at`, not read now. Fleet asks nothing until the hold lifts. Absent for a live read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_limited: Option<PullReviewRateLimited>,
    /// True where **these are the lists Fleet kept, answered at once, and a read of the forge is going**
    /// behind them: the fresh lists follow as `review_lists.changed`. Absent for a read that reached
    /// the forge before answering.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub refreshing: bool,
}

impl PullReviewLists {
    /// Every list's rows, `requested` first. **The one place that says which lists there are**, so what Fleet does to
    /// each list's rows (the local overlays on kept lists) reaches a list added later without being told of it.
    pub fn lists_mut(&mut self) -> Vec<&mut Vec<PullReviewRow>> {
        vec![&mut self.requested, &mut self.team, &mut self.assigned, &mut self.mine, &mut self.reviewing]
    }
}

/// The forge read Fleet started behind kept lists, and what it came to. `docs/practices/protocol.md`.
///
/// **Exactly one of `lists` and `failed`**, which the two constructors keep: a read that reached the
/// forge carries the fresh lists whole, and one that did not carries why. A failure leaves the lists
/// Fleet kept as they were, so a reader keeps what it holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewListsChanged {
    /// The project the read was for. Absent for every project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lists: Option<PullReviewLists>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed: Option<ReviewListsFailed>,
}

impl ReviewListsChanged {
    /// A read that reached the forge, or was held back by its rate limit with lists to show.
    pub fn read(project: Option<String>, lists: PullReviewLists) -> Self {
        Self { project, lists: Some(lists), failed: None }
    }

    pub fn failed(project: Option<String>, failed: ReviewListsFailed) -> Self {
        Self { project, lists: None, failed: Some(failed) }
    }
}

/// Why the read behind kept lists did not give fresh ones, as the answer of `get_review_lists` would have said it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewListsFailed {
    /// `fleet.review_lists_unreadable`, `fleet.review_lists_rate_limited`, or the code of any other refusal.
    pub code: String,
    /// The sentence for a person.
    pub said: String,
    /// Where the forge named a time to try again, RFC 3339.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<Instant>,
}

/// The rate limit that keeps the lists from being read again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullReviewRateLimited {
    /// When Fleet asks again: what the forge said, else Fleet's own wait. Absent where it named no time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<Instant>,
    /// The forge's own sentence for the limit, without a time, for Bridge to say as it is.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub said: String,
}

/// The most rows one list keeps. The forge is asked for exactly this many, so a list at the cap
/// has more behind it.
pub const MOST_PER_LIST: usize = 50;

/// The code of a read that every list was held back from by the forge's rate limit.
pub const REVIEW_LISTS_RATE_LIMITED: &str = "fleet.review_lists_rate_limited";

/// Which side of the diff a line is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffSide {
    /// The base: a line that was removed, or one the change left alone, as the base numbers it.
    Left,
    /// The head: a line that was added, or left alone, as the head numbers it.
    Right,
}

/// One thing said on a review thread.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullReviewThreadComment {
    pub id: String,
    pub author: String,
    /// Whether an app wrote it. Left out for a person.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bot: bool,
    /// RFC 3339.
    pub at: String,
    /// When it was last edited, RFC 3339. Left out when it never was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edited_at: Option<String>,
    /// Markdown.
    pub body: String,
}

/// A conversation on a line of the diff, or on a file, as the forge holds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullReviewThread {
    /// The forge's own id for it, which a reply and a resolve name it by.
    pub id: String,
    pub path: String,
    /// The line in the file on `side`. **Absent where the thread is on the file as a whole, or
    /// where the line has since changed under it** (the forge's outdated threads).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u64>,
    /// The first line of a thread on a range of lines, before `line`. Absent on one line, and
    /// wherever `line` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_line: Option<u64>,
    pub side: DiffSide,
    pub resolved: bool,
    /// The first comment opens it. The forge's cap is 50 comments a thread.
    pub comments: Vec<PullReviewThreadComment>,
}

/// One comment of the review a person submits. **They leave together, with the review.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PullReviewComment {
    /// A new thread on a line of the diff, or on the lines `start_line` to `line` of it.
    Line {
        path: String,
        /// The last line of the range, or the only line.
        line: u64,
        side: DiffSide,
        body: String,
        /// The first line of a range on `side`, before `line`. Absent is one line, and so is a
        /// `start_line` equal to `line`, which Fleet sends as one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start_line: Option<u64>,
    },
    /// A new thread on a file as a whole.
    File { path: String, body: String },
    /// A reply on a thread the forge holds, named by [`PullReviewThread::id`].
    Reply { thread: String, body: String },
}

/// `resolve_review_thread`'s body. `POST /review_threads/:repository`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvePullThread {
    /// [`PullReviewThread::id`].
    pub thread: String,
    /// `false` opens it again.
    pub resolved: bool,
}

/// What `resolve_review_thread` answers: the thread as the forge now holds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullThreadResolved {
    pub thread: String,
    pub resolved: bool,
}
