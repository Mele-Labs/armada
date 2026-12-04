//! What a person reads on a pull request's page beyond its standing: who wrote
//! it, what was said, what ran and for how long, which files and commits, and
//! the three things a person can write there.
//!
//! **Beside [`PullRequestFacts`](crate::PullRequestFacts), not in it.** That one
//! is read each interval for every pull request a Session holds; this is read
//! when somebody opens one, and carries a conversation.
//!
//! **Plain text, not [`FromOutside`](crate::FromOutside).** Nothing here is
//! handed to a Drone; it is drawn for the person who asked.

use alloc::string::String;
use alloc::vec::Vec;

use crate::pull_review::{ReviewComment, ReviewThreadFacts};

/// Where the forge says a merge would stand against the base branch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mergeability {
    Mergeable,
    Conflicting,
    /// The forge has not worked it out yet, or would not say.
    Unknown,
}

/// What the reviews have come to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewStanding {
    Approved,
    ChangesRequested,
    /// A review the base branch asks for and none has given.
    Required,
    /// Nobody has been asked, or nobody has looked.
    None,
}

/// What a review said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewSaid {
    Approved,
    ChangesRequested,
    /// A note with no verdict, including a dismissed one.
    Commented,
}

/// Whether a reviewer is somebody or a team the forge asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewerKind {
    Person,
    Team,
}

/// Somebody asked to review, or who reviewed and is no longer asked: the forge
/// drops the request when the review lands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reviewer {
    /// A person's login, or a team's slug.
    pub login: String,
    pub kind: ReviewerKind,
    /// Their latest review's verdict. Absent where they have not reviewed, and always for a team.
    pub verdict: Option<ReviewSaid>,
    /// A person's full name, where their profile has one. Never set for a team.
    pub name: Option<String>,
    /// A person's profile address. Never set for a team.
    pub url: Option<String>,
    /// The slug of the first requested team they belong to. Never set for a team, nor for a person the forge would not place.
    pub team: Option<String>,
}

/// One thing said on the pull request. `id` is the forge's own, so a later read finds the same
/// one; `edited_at` is absent when it was never edited, and always from `gh pr view`, which does
/// not say; `bot` is whether an app wrote it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    Comment {
        id: String,
        author: String,
        bot: bool,
        at: String,
        edited_at: Option<String>,
        body: String,
    },
    Review {
        id: String,
        author: String,
        bot: bool,
        at: String,
        edited_at: Option<String>,
        verdict: ReviewSaid,
        body: String,
    },
}

impl Said {
    /// When it was said, as the forge printed it.
    pub fn at(&self) -> &str {
        match self {
            Said::Comment { at, .. } | Said::Review { at, .. } => at,
        }
    }
}

/// How one of the forge's checks stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckStanding {
    Passed,
    Failed,
    Running,
    Skipped,
}

/// One of the forge's checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckRow {
    pub name: String,
    pub standing: CheckStanding,
    /// Seconds it ran. Absent while it runs and where the forge gave no
    /// start and end.
    pub seconds: Option<u64>,
    /// Where the forge keeps its log.
    pub address: Option<String>,
}

/// How a file changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileChange {
    Added,
    Modified,
    Removed,
    Renamed,
}

/// One file of a pull request. Not [`ChangedFile`](crate::ChangedFile), which
/// is a Job's worktree against its base.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageFile {
    pub path: String,
    pub additions: u64,
    pub deletions: u64,
    pub change: FileChange,
}

/// What the forge holds for one file of a pull request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FilePatch {
    /// The file's hunks as the forge prints them, with no `diff --git` header.
    Patch(String),
    /// The pull request has the file and the forge gave no patch for it: a
    /// binary file, or a change the forge will not show.
    NoPatch,
    /// The forge listed the pull request's files and this was not one.
    NoSuchFile,
}

/// Which commit of a pull request a file is read at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileSide {
    /// The pull request's head.
    Head,
    /// The base its diff is against.
    Base,
}

/// What the forge holds for one file of a pull request at one side, whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileAt {
    /// The file's bytes as committed.
    Bytes(Vec<u8>),
    /// The forge has that commit and the file is not in it: an added file at the base, a removed one at the head.
    NoSuchFile,
}

/// One file of a pull request as the forge lists it, with its patch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatchedFile {
    pub path: String,
    /// `None` where the forge gave no patch, as [`FilePatch::NoPatch`].
    pub patch: Option<String>,
    /// The forge's blob for the file's content at the head it was read at: two reads with the
    /// same blob hold the same content. `None` where the forge gave none.
    pub blob: Option<String>,
}

/// What the forge answers for the files changed between two commits of a pull request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComparedPatches {
    /// Every file changed from the base commit's merge base with the head, in the forge's order.
    Patches(Vec<PatchedFile>),
    /// The forge no longer has the base commit, as after a force-push. An answer, not a failure.
    BaseGone,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitLine {
    /// The first seven characters.
    pub sha: String,
    pub headline: String,
    pub author: Option<String>,
    pub at: Option<String>,
}

/// How many entries a list held beyond what was kept. **A list the reader
/// capped says so**, so a cut is a number somebody can show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Omitted {
    pub conversation: usize,
    pub files: usize,
    pub commits: usize,
    /// Checks past the most one read keeps, from the first.
    pub checks: usize,
}

/// One forge read of a pull request's page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullRequestPageFacts {
    /// The branch it merges into.
    pub base: String,
    pub author: Option<String>,
    /// As the forge prints it (RFC 3339).
    pub created_at: Option<String>,
    pub additions: u64,
    pub deletions: u64,
    pub mergeable: Mergeability,
    pub merge_state: crate::MergeState,
    pub review: ReviewStanding,
    /// Reviewers whose latest review approved.
    pub approvals: u64,
    /// In the order it was said, oldest first.
    pub conversation: Vec<Said>,
    pub checks: Vec<CheckRow>,
    pub files: Vec<PageFile>,
    pub commits: Vec<CommitLine>,
    pub omitted: Omitted,
    /// The commit the branch is at, whole. Absent where the forge did not say.
    pub head: Option<String>,
    /// The description, as the author wrote it. Absent where there is none.
    pub body: Option<String>,
    /// The conversations on the diff, resolved ones too, in the forge's order.
    pub threads: Vec<ReviewThreadFacts>,
    /// Who is asked to review, then who reviewed unasked, each once.
    pub reviewers: Vec<Reviewer>,
    /// Each reviewer's latest submitted review, by login as the forge writes it. A pending review
    /// and a dismissed one are nobody's latest.
    pub latest_reviews: alloc::collections::BTreeMap<String, crate::LatestReview>,
}

/// What a person writes on a pull request.
///
/// **The body of a comment or of a request for changes is not optional**, so a
/// write with nothing to say cannot be built: the caller that has no body has
/// no variant to reach for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PullRequestWrite {
    Comment { body: String },
    Approve { body: Option<String> },
    RequestChanges { body: String },
    /// One review that carries line, file and reply comments, with `verdict` as its verdict.
    /// **Fleet builds it only with comments**, so the body may be empty here. `commit` is the
    /// commit the person read, whole; absent is the branch as it stands.
    Review {
        verdict: ReviewSaid,
        body: Option<String>,
        comments: Vec<ReviewComment>,
        commit: Option<String>,
    },
}
