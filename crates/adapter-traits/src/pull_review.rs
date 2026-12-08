//! The pull requests waiting on a person, and the review a person leaves on one: the lists the
//! forge answers, a conversation on a diff, and the comments that go out together as one review.
//!
//! **Beside [`PullRequestPageFacts`](crate::PullRequestPageFacts), not in it.** The lists are read
//! when the Reviews tab opens across every served repository; the threads ride the page read.
//! Plain text, for the reason that page gives: nothing here is handed to a Drone.

use alloc::string::String;
use alloc::vec::Vec;

use crate::ReviewStanding;

/// Which of the four lists a read is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewList {
    /// Review asked of the person by name.
    Requested,
    /// Review asked of a team the person is on, and not of them by name.
    Team,
    /// Assigned to the person.
    Assigned,
    /// Opened by the person.
    Mine,
    /// Every open pull request of the repositories, whoever it names. Natural Search's read:
    /// `ReviewListAsk::login` is not used.
    Open,
}

/// One list read: whose, and across which repositories. **One forge call for all of them**, so the
/// cost does not grow with the number served.
#[derive(Clone, Copy, Debug)]
pub struct ReviewListAsk<'a> {
    pub list: ReviewList,
    /// The person's login on the forge, named outright.
    pub login: &'a str,
    /// Each repository as `owner/name`.
    pub repositories: &'a [String],
    /// The most rows to ask for.
    pub most: usize,
}

/// One pull request named outright, for a read by number rather than by a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberedPull {
    /// As `owner/name`.
    pub repository: String,
    pub number: u64,
}

/// Why a review list was not read. Each carries the sentence a person reads, written where the
/// forge is named, so no caller needs the forge's name to say it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ListFailure {
    /// The forge refused for its rate limit. `until` is when to try again, in seconds since the
    /// epoch: its `retry-after`, else the reset of a spent window, else the client's own hold.
    /// **Absent where it named no time.** `said` is the limit without a time.
    RateLimited { until: Option<u64>, said: String },
    /// No token for this machine.
    NoToken(String),
    /// Nothing answered.
    Unreachable(String),
    /// Anything else, in words a person can read.
    Other(String),
}

impl ListFailure {
    /// The sentence, as written where the failure was made.
    pub fn said(&self) -> &str {
        match self {
            Self::RateLimited { said, .. } | Self::NoToken(said) | Self::Unreachable(said) | Self::Other(said) => said,
        }
    }
}

/// What a pull request's forge checks have come to. Not Armada's Checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListedChecks {
    Passed,
    Failed,
    /// Some have not finished and none has failed, or the repository runs none.
    Running,
}

/// One pull request on a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedPull {
    /// `owner/name`, as the forge names the repository.
    pub repository: String,
    pub number: u64,
    pub title: String,
    pub branch: String,
    pub address: String,
    pub draft: bool,
    /// The commit the branch is at, whole.
    pub head: String,
    pub author: String,
    /// As the forge prints it (RFC 3339).
    pub updated_at: String,
    pub checks: ListedChecks,
    pub review: ReviewStanding,
    /// The team the review was asked of, on the team list: the first requested team the person is
    /// on, else the first requested. Absent on the other lists.
    pub team: Option<String>,
    /// The signed-in person's own latest submitted review, where he has one. A pending review and
    /// a dismissed one are not his latest.
    pub my_latest: Option<LatestReview>,
    /// When the forge last asked the person for a review, by name on the requested list and of a
    /// team they are on on the team list (RFC 3339). Absent on the other lists, and where the forge
    /// kept no such request among the latest it was asked for.
    pub asked_at: Option<String>,
}

/// What a person's own latest submitted review said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LatestReviewSaid {
    Approved,
    ChangesRequested,
    Commented,
}

/// A person's own latest submitted review of a pull request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatestReview {
    pub said: LatestReviewSaid,
    /// The commit it was written on, whole. `None` where the forge did not say.
    pub commit: Option<String>,
    /// When it was submitted, as the forge prints it (RFC 3339). `None` where the forge did not say.
    pub submitted_at: Option<String>,
}

/// Which side of a diff a line is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffSide {
    /// The base, as the base numbers its lines.
    Left,
    /// The head, as the head numbers its lines.
    Right,
}

/// One thing said on a thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThreadSaid {
    pub id: String,
    pub author: String,
    /// Whether an app wrote it.
    pub bot: bool,
    /// As the forge prints it (RFC 3339).
    pub at: String,
    /// When it was last edited, as the forge prints it. Absent when it never was.
    pub edited_at: Option<String>,
    pub body: String,
}

/// A conversation on a line of the diff, or on a file, as the forge holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewThreadFacts {
    pub id: String,
    pub path: String,
    /// Absent where the thread is on the file as a whole, or the line has since changed under it.
    pub line: Option<u64>,
    /// The first line of a range, before `line`. Absent on one line, and wherever `line` is.
    pub start_line: Option<u64>,
    pub side: DiffSide,
    pub resolved: bool,
    /// The first opens it. Never empty: a thread with nothing said is not read.
    pub comments: Vec<ThreadSaid>,
}

/// One comment of a review, **posted with the review and not before it**.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReviewComment {
    /// On `line`, or on the lines `start_line` to `line` of `side`.
    Line {
        path: String,
        line: u64,
        side: DiffSide,
        body: String,
        /// The first line of a range, before `line`. Absent, or equal to `line`, is one line.
        start_line: Option<u64>,
    },
    File {
        path: String,
        body: String,
    },
    /// On a thread the forge holds, by [`ReviewThreadFacts::id`].
    Reply {
        thread: String,
        body: String,
    },
}
