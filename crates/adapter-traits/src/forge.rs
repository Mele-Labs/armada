//! The forge: where a pull request is opened, read, reviewed and merged, and
//! where CI runs are asked about.
//!
//! # Its own trait, so a forge is one adapter
//!
//! [`Delivery`](crate::Delivery) is git's half of publishing and holds a
//! `Forge` as its supertrait, so a caller holding `V: Delivery` reaches both.
//! Everything here talks to the forge alone and to no repository on disk, which
//! is what lets a second forge adapter replace the first without touching git's.

use alloc::string::String;
use alloc::vec::Vec;

use crate::{
    Base, FiledIssue, Merged, NotDelivered, NotFiled, NotMerged, NotRerun, Opened, Remark, Rerun,
    Review, UnderReview, WhatBecameOfIt, Worktree,
};

const NO_REVIEWERS: &str = "this forge cannot request reviewers";
const NO_LISTING: &str = "this forge cannot list the repositories an account can see";

/// Asking the forge about pull requests and CI, and the few writes a person
/// presses for.
///
/// **Every method is the operator's credentials**, for
/// [`Delivery`](crate::Delivery)'s reason: a Drone holds no type that
/// implements this.
pub trait Forge {
    /// Open a pull request from the branch into the base.
    fn open_for_review(
        &self,
        worktree: &Worktree,
        base: &Base,
        review: &Review,
    ) -> Result<Opened, NotDelivered>;

    /// What the people and the machines on the forge say about a pull request
    /// nobody has merged yet.
    ///
    /// **Asked only where [`landed`](crate::Delivery::landed) answered
    /// [`Landing::Open`].** A merged pull request has left the sweep's rotation
    /// and a closed one is terminal, so neither has an answer here anybody
    /// would act on — the rule [`Rendering`] keeps by riding on that variant.
    ///
    /// **A second call and not four more fields on `landed`**, which is the
    /// reverse of `#427`'s argument for folding [`Rendering`] in, because the
    /// shape is the reverse: those were four scalars on one line beside the
    /// state, and these are three lists, one carrying whatever anybody typed
    /// into a comment box. The callers differ too — a merge pressed from a
    /// screen reads `landed` and has no use for any of this.
    ///
    /// **No `Result`**, for [`landed`](crate::Delivery::landed)'s reason exactly: no
    /// tool, not signed in and a forge that would not answer are one silence,
    /// [`UnderReview::unreadable`].
    ///
    /// **Nothing here is a verdict and nothing here passes a Check.** See
    /// [`UnderReview`], whose module carries that argument in full.
    ///
    /// `in_repo` is the repository every worktree was cut from, for
    /// [`landed`](crate::Delivery::landed)'s reason.
    fn under_review(&self, in_repo: &str, pull_request: &str, gate: &str) -> UnderReview;

    /// The comments left on individual lines of the diff, which
    /// [`under_review`](Forge::under_review) does not fetch. Asked by a
    /// person opening a Job's comments, by a press taking some up, and by the
    /// sweep's turn on an open pull request, to count them on the card — the
    /// owner's 2 Oct 2026 call. A Job read asks the forge nothing.
    ///
    /// **`None` where the forge did not answer**, one silence for
    /// [`landed`](crate::Delivery::landed)'s reason. Not an empty list, because the
    /// sweep keeps its last count on a silence and would count an empty list
    /// as zero. A person's read takes `None` as nothing more to add.
    ///
    /// `in_repo` is the repository every worktree was cut from, for
    /// [`landed`](crate::Delivery::landed)'s reason.
    fn inline_remarks(&self, in_repo: &str, pull_request: &str) -> Option<Vec<Remark>>;

    /// The commit the base branch stands at on the forge now. **One cheap
    /// ref lookup**, asked to learn whether main moved before anything dearer
    /// is. `None` is the forge's silence, for [`landed`](crate::Delivery::landed)'s
    /// reason.
    fn base_head_on_the_forge(&self, in_repo: &str, base: &str) -> Option<String>;

    /// The CI jobs the forge ran on one commit. **`None` is silence; an empty
    /// list is a commit nothing ran on**, which a caller must not read as a
    /// pass. **One job a name, its newest run**: a commit the queue and then the
    /// base branch both ran has each job twice, and a caller comparing the failed
    /// names of two commits would see a job that one run failed and the next passed.
    fn ci_runs_on(&self, in_repo: &str, commit: &str) -> Option<crate::CiRuns>;

    /// The commit the merge queue last tested pull request `number` on, against `base`: its
    /// newest run, for what the queue failed once the entry is gone. `None` where the queue never
    /// ran it, or the forge would not say.
    fn queue_commit_of(&self, in_repo: &str, base: &str, number: u64) -> Option<String>;

    /// The merge queue's runs of `base` the forge has not finished, newest first as the forge lists
    /// them. **One forge call.** `None` is the forge's silence, which a caller must not read as a
    /// queue running nothing.
    fn queue_runs(&self, in_repo: &str, base: &str) -> Option<crate::QueueRuns>;

    /// The jobs of `commit` that failed, each with why where the forge's annotations say: no runner
    /// took it, or it ran out of time. `None` is the forge's silence; an empty list is a commit no
    /// job failed on, which a caller must not read as an infrastructure failure.
    fn infra_failures(&self, in_repo: &str, commit: &str) -> Option<Vec<crate::InfraFailure>>;

    /// The text of one CI job's log, **its tail and bounded**: a failure is
    /// printed last, and a log runs to megabytes. Timestamps the forge puts on
    /// every line are taken off. `None` where it would not give one.
    fn ci_log(&self, in_repo: &str, run: &crate::CiRun) -> Option<crate::FromOutside>;

    /// The pull request that put `commit` on the base, as the forge maps a
    /// commit to its pull request, falling back to what a merge commit's own
    /// message says. `None` where neither names one, as a direct push does not.
    fn merged_by(&self, in_repo: &str, commit: &str) -> Option<crate::MergedPull>;

    /// The repository's open pull requests, each with its `ci`. **One forge
    /// call for all of them**, so the cost does not grow with the number open.
    /// `None` is the forge's silence; an empty list is a repository with none
    /// open.
    fn open_pull_requests(&self, in_repo: &str, gate: &str) -> Option<crate::OpenPulls>;

    /// One pull request of that list, **by its number**, for a pull request someone holds that the
    /// list's cap left out. `None` is the forge's silence, and also a pull request that is no
    /// longer open: either way it is not listed.
    fn open_pull_request(
        &self,
        in_repo: &str,
        gate: &str,
        number: u64,
    ) -> Option<crate::OpenPull>;

    /// That list's rows for **one author's** open pull requests: the person's own, which a busy
    /// repository's newest can leave out entirely. `None` is the forge's silence, and also an
    /// author it would read as something else.
    fn open_pull_requests_by(
        &self,
        in_repo: &str,
        gate: &str,
        author: &str,
    ) -> Option<crate::OpenPulls>;

    /// The merge queue of `base`, one forge call. `None` is the forge's silence.
    fn merge_queue(&self, in_repo: &str, base: &str) -> Option<crate::MergeQueue>;

    /// The same pull requests as a pull reading reads them: every check on the newest commit with its
    /// log address, whether it conflicts with the base, and where the merge queue holds it. **One
    /// forge call for all of them.** `None` is the forge's silence.
    fn pull_reading(&self, in_repo: &str, gate: &str) -> Option<crate::FollowedPulls>;

    /// [`pull_reading`](Forge::pull_reading) **without the checks**, which a forge times out on in a
    /// repository with hundreds open: `checks` is empty, and each one told of is read by number.
    /// `Err(Some(sentence))` is the forge's reason, **so a pass that reads nothing says why**.
    /// A forge with no cheaper list answers the whole reading.
    fn pull_list(&self, in_repo: &str, gate: &str) -> Result<crate::FollowedPulls, Option<String>> {
        self.pull_reading(in_repo, gate).ok_or(None)
    }

    /// One pull request as [`pull_reading`](Forge::pull_reading) reads it, **by its number**. `None`
    /// is the forge's silence, and also a pull request that is no longer open.
    fn followed_pull(
        &self,
        in_repo: &str,
        gate: &str,
        number: u64,
    ) -> Option<crate::FollowedPull>;

    /// The login the forge's own command line is signed in as on this machine, the person whose
    /// pull requests are "mine" beside the account Armada is signed in as. `None` is a forge
    /// that would not say, or no login. It does not change under a run, so a caller keeps it.
    fn forge_login(&self, in_repo: &str) -> Option<String>;

    /// The newest `limit` pull requests merged into `base`, newest first, in
    /// one forge call. `None` is the forge's silence.
    fn recently_merged_pull_requests(
        &self,
        in_repo: &str,
        base: &str,
        limit: usize,
    ) -> Option<crate::RecentlyMergedPulls>;

    /// The diff of a pull request somebody else opened, for a Code Review Job whose review is
    /// checked against it. #903. **`None` is the forge's silence**, for
    /// [`landed`](crate::Delivery::landed)'s reason.
    fn pull_request_diff(
        &self,
        in_repo: &str,
        pull_request: &str,
    ) -> Option<crate::PullRequestDiff>;

    /// Start a pull request's failed CI runs again. #905.
    ///
    /// **A write to the forge, taken only from a person's press**, like [`merge`](Forge::merge).
    /// Nothing is posted on the pull request.
    fn rerun_failed(&self, in_repo: &str, pull_request: &str) -> Result<Rerun, NotRerun>;

    /// Stop one workflow run, by the forge's id for it. **A write to the forge that posts nothing**:
    /// Fleet takes it on a merge queue run no queue entry stands behind, which holds a runner for
    /// nothing. A run already over is done. The refusal is the forge's own sentence.
    fn cancel_run(&self, in_repo: &str, run_id: u64) -> Result<(), String>;

    /// The laps the CI run of `commit` on the base recorded for the test map, if it has.
    /// `docs/concepts/test-map.md`, *How it stays current*.
    ///
    /// **A read, and a missing file is an answer rather than a fault**: a run still going is
    /// [`LapsOnForge::NotYet`], one that ended without them is [`LapsOnForge::Never`]. Only a
    /// forge that could not be asked at all is an `Err`.
    fn recorded_laps(&self, in_repo: &str, commit: &str) -> Result<crate::LapsOnForge, crate::NotAsked>;

    /// File an issue on the forge from a review finding. #906.
    ///
    /// **A write to the forge, taken only from a person's confirm** of a draft they could edit,
    /// because the issue is written as them.
    fn file_issue(&self, in_repo: &str, title: &str, body: &str) -> Result<FiledIssue, NotFiled>;

    /// Merge a pull request Armada opened.
    ///
    /// **The one method on this trait that writes into a repository nobody on
    /// this machine holds.** Every other act Fleet takes is confined to a
    /// worktree Fleet made; a push puts a branch somewhere nobody merges from,
    /// and this changes what everybody else builds on. A caller logs it before
    /// it happens.
    ///
    /// **Nothing here decides whether it should be merged.** That is a
    /// person's, at a human gate, and this is the act they pressed for.
    ///
    /// **What it merged into is not returned**, for [`Merged`]'s reason: the
    /// caller reads it with [`landed`](crate::Delivery::landed), which is the same
    /// question a sweep asks about a pull request nobody pressed anything for.
    ///
    /// `in_repo` is the repository every worktree was cut from, for
    /// [`landed`](crate::Delivery::landed)'s reason — a Job's own worktree is
    /// reclaimed long before anybody merges its work.
    fn merge(&self, in_repo: &str, pull_request: &str) -> Result<Merged, NotMerged>;

    /// Turn on the forge's auto-merge for a pull request Fleet just opened, so
    /// the forge merges it once its required checks pass. 23.24.
    ///
    /// **Merges nothing itself**, so it is not [`merge`](Forge::merge)'s
    /// press. The refusal is the forge's own sentence, because the usual one
    /// is a repository that does not allow auto-merge, and the person has to
    /// read that rather than a code.
    fn enable_auto_merge(&self, in_repo: &str, pull_request: &str) -> Result<(), String>;

    /// Take back the forge's auto-merge on a pull request, so it waits for a person to merge it.
    ///
    /// **Merges nothing**, as [`enable_auto_merge`](Forge::enable_auto_merge) does not. The
    /// refusal is the forge's own sentence, as that one's is.
    fn disable_auto_merge(&self, in_repo: &str, pull_request: &str) -> Result<(), String>;

    /// Take a pull request out of the forge's merge queue, where
    /// [`disable_auto_merge`](Forge::disable_auto_merge) leaves a queued one alone. **A pull
    /// request not in the queue is done**: nothing to take out.
    ///
    /// **Merges nothing**, as [`enable_auto_merge`](Forge::enable_auto_merge) does not. The
    /// refusal is the forge's own sentence, as that one's is.
    fn dequeue(&self, in_repo: &str, pull_request: &str) -> Result<(), String>;

    /// What the forge says about one pull request, whoever opened it: draft or
    /// open or merged or closed, its branch, whether auto-merge is asked for.
    /// **`None` is the forge's silence**, for [`landed`](crate::Delivery::landed)'s
    /// reason. `in_repo` is the repository to run from.
    fn pull_request_facts(
        &self,
        in_repo: &str,
        pull_request: &str,
    ) -> Option<crate::PullRequestFacts>;

    /// A pull request's [facts](Forge::pull_request_facts) and the checks on its last commit,
    /// totalled for `gate` as [`under_review`](Forge::under_review) totals them. **One read where
    /// the forge can**: a reading of every pull request Jobs hold takes this each minute, and has
    /// no use for the comments and reviews `under_review` reads. `None` is either one silent.
    fn pull_request_standing(
        &self,
        in_repo: &str,
        pull_request: &str,
        gate: &str,
    ) -> Option<(crate::PullRequestFacts, crate::WhatTheForgeRan)> {
        let facts = self.pull_request_facts(in_repo, pull_request)?;
        Some((facts, self.under_review(in_repo, pull_request, gate).checks))
    }

    /// Take a draft pull request out of draft.
    ///
    /// **A write to the forge, taken only from a person's ask**, like
    /// [`merge`](Forge::merge): it tells everyone watching the repository
    /// that the work is ready to be read. The refusal is the forge's own
    /// sentence, as [`enable_auto_merge`](Forge::enable_auto_merge)'s is.
    fn mark_ready(&self, in_repo: &str, pull_request: &str) -> Result<(), String>;

    /// Ask `reviewers`, by the forge's own names, to review a pull request.
    ///
    /// **A write to the forge, taken only from a rule the owner saved**: it tells those people.
    /// The refusal is the forge's own sentence, as [`mark_ready`](Forge::mark_ready)'s is. **A
    /// forge with no call for it says so by default**, so it compiles and
    /// [`can_request_reviewers`](Forge::can_request_reviewers) says it first.
    fn request_reviewers(&self, in_repo: &str, pull_request: &str, reviewers: &[&str]) -> Result<(), String> {
        let _ = (in_repo, pull_request, reviewers);
        Err(String::from(NO_REVIEWERS))
    }

    /// Whether [`request_reviewers`](Forge::request_reviewers) does anything here, and in a
    /// sentence why not where it does not. **Pure**: it runs nothing, so planning can ask it, and
    /// the owner is never asked to press a request nothing can make.
    fn can_request_reviewers(&self) -> Result<(), String> {
        Err(String::from(NO_REVIEWERS))
    }

    /// What a person reads on one pull request's page: the conversation, the
    /// forge's checks, the files and commits. **`None` is the forge's
    /// silence**, for [`landed`](crate::Delivery::landed)'s reason. A list the reader
    /// capped says by how much, in the facts.
    fn pull_request_page(
        &self,
        in_repo: &str,
        pull_request: &str,
    ) -> Option<crate::PullRequestPageFacts>;

    /// [`pull_request_page`](Forge::pull_request_page), with the forge's reason when it
    /// would not answer. `Err(Some(sentence))` is the refusal as a person can act on it;
    /// `Err(None)` is silence, or no such pull request.
    fn pull_request_page_said(
        &self,
        in_repo: &str,
        pull_request: &str,
    ) -> Result<crate::PullRequestPageFacts, Option<String>> {
        self.pull_request_page(in_repo, pull_request).ok_or(None)
    }

    /// One file's patch on a pull request, read when a person opens the file.
    /// **`None` is the forge's silence**, for [`landed`](crate::Delivery::landed)'s
    /// reason; a file the forge gave no patch for is
    /// [`FilePatch::NoPatch`], which is an answer.
    fn pull_request_file_patch(
        &self,
        in_repo: &str,
        pull_request: &str,
        path: &str,
    ) -> Option<crate::FilePatch>;

    /// Every file's patch on a pull request, in the forge's order, from the
    /// same one read as [`pull_request_file_patch`](Forge::pull_request_file_patch).
    /// **`None` is the forge's silence**, for [`landed`](crate::Delivery::landed)'s reason.
    fn pull_request_patches(
        &self,
        in_repo: &str,
        pull_request: &str,
    ) -> Option<Vec<crate::PatchedFile>>;

    /// The patches of the files that changed from `base` to `head`, two commits of a pull request.
    /// **The forge compares from the merge base of the two**, so where the branch was rebased the
    /// answer can hold changes that came from the target branch and not from the author.
    /// [`ComparedPatches::BaseGone`] where the forge no longer has `base`, as after a force-push.
    /// **`None` is the forge's silence**, for [`landed`](crate::Delivery::landed)'s reason, and a
    /// forge with no call for it is silent by default.
    fn pull_request_compare(
        &self,
        in_repo: &str,
        base: &str,
        head: &str,
    ) -> Option<crate::ComparedPatches> {
        let _ = (in_repo, base, head);
        None
    }

    /// The patches of the files one commit changed, against its first parent, in the forge's order:
    /// one commit of a pull request read on its own. **`None` is the forge's silence**, for
    /// [`landed`](crate::Delivery::landed)'s reason, a commit it does not have included, and a forge
    /// with no call for it is silent by default.
    fn commit_patches(&self, in_repo: &str, commit: &str) -> Option<Vec<crate::PatchedFile>> {
        let _ = (in_repo, commit);
        None
    }

    /// One file of a pull request whole, at its head or at the base its diff is against.
    /// **`None` is the forge's silence**, for [`landed`](crate::Delivery::landed)'s reason, and a
    /// forge with no call for it is silent by default. A file not in that commit is
    /// [`crate::FileAt::NoSuchFile`], which is an answer.
    fn pull_request_file_at(
        &self,
        in_repo: &str,
        pull_request: &str,
        path: &str,
        side: crate::FileSide,
    ) -> Option<crate::FileAt> {
        let _ = (in_repo, pull_request, path, side);
        None
    }

    /// Every comment on a pull request, in no order: the conversation's, each review's body and
    /// every comment on the diff, **one forge call**. `None` is the forge's silence, for
    /// [`landed`](crate::Delivery::landed)'s reason; no comments is `Some(vec![])`.
    fn pull_request_comments(&self, in_repo: &str, number: u64) -> Option<Vec<crate::PullComment>>;

    /// Write on a pull request: a comment, an approval, a request for changes.
    ///
    /// **A write to the forge, taken only from a person's ask**, like
    /// [`mark_ready`](Forge::mark_ready). The body travels on the tool's
    /// standard input and never in its arguments. The refusal is the forge's
    /// own sentence.
    fn write_pull_request(
        &self,
        in_repo: &str,
        pull_request: &str,
        write: &crate::PullRequestWrite,
    ) -> Result<(), String>;

    /// One of the four lists of pull requests waiting on a person, across every repository named
    /// in `ask`, newest-updated first and at most `ask.most` rows. **One forge call**, whoever
    /// opened the pull requests and whether or not a Session holds them. `Err` is why the forge
    /// did not answer, the rate limit with its time where it gave one; an empty list is an answer.
    fn pull_review_list(
        &self,
        in_repo: &str,
        ask: &crate::ReviewListAsk<'_>,
    ) -> Result<Vec<crate::ListedPull>, crate::ListFailure>;

    /// The open ones of `pulls`, read by number as rows of a list are, each carrying `login`'s
    /// latest review: pull requests Fleet knows of that no list names. **One forge call** for all of
    /// them. A closed or merged one is left out, in no order. `None` is the forge's silence, for
    /// [`landed`](crate::Delivery::landed)'s reason.
    fn open_pulls_numbered(
        &self,
        in_repo: &str,
        login: &str,
        pulls: &[crate::NumberedPull],
    ) -> Option<Vec<crate::ListedPull>>;

    /// Resolve a conversation on a pull request's diff, or open it again. **A write to the forge,
    /// taken at once and seen by everyone watching**, so only from a person's press. Answers
    /// whether the thread is now resolved, as the forge holds it. `Err` is the forge's own
    /// sentence.
    fn resolve_review_thread(
        &self,
        in_repo: &str,
        thread: &str,
        resolved: bool,
    ) -> Result<bool, String>;

    /// What the forge says became of a pull request, before this machine reads
    /// what an open one is compared against. The forge's half of
    /// [`landed`](crate::Delivery::landed), and silent for its reason.
    fn landing(&self, in_repo: &str, pull_request: &str) -> LandingOnTheForge;

    /// Open a pull request from `branch`, already pushed, into `base`, and
    /// answer its address. **Not [`open_for_review`](Forge::open_for_review)**:
    /// no worktree, no draft, and no look for one already open, because the
    /// caller has just pushed a branch nobody opened anything from.
    fn open_branch_for_review(
        &self,
        in_repo: &str,
        base: &str,
        branch: &str,
        title: &str,
        body: &str,
    ) -> Result<String, NotDelivered>;

    /// The repositories the signed-in account can see, newest pushed first, at most `most` of
    /// them. **Of the account, not of a repository**, so it names none: a person picks one to
    /// clone before anything of it is on this machine. `Err` is the forge's own sentence, as a
    /// person can act on it. **A forge with no call for it says so by default**, as
    /// [`request_reviewers`](Forge::request_reviewers) does.
    fn account_repositories(&self, most: usize) -> Result<AccountRepositories, String> {
        let _ = most;
        Err(String::from(NO_LISTING))
    }
}

/// [`Forge::account_repositories`]' answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccountRepositories {
    pub repositories: Vec<ForgeRepository>,
    /// The forge held more than `most`, and the rest were not read.
    pub cut: bool,
}

/// One repository an account can see on the forge.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ForgeRepository {
    pub owner: String,
    pub name: String,
    /// What `git clone` takes, over HTTPS.
    pub url: String,
    pub private: bool,
    /// When anything was last pushed to it, RFC 3339. `None` for one nothing was ever pushed to.
    pub pushed_at: Option<String>,
}

/// [`Forge::landing`]'s answer: what became of the pull request, and for an
/// open one the two commits git compares to say how it is rendered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LandingOnTheForge {
    /// What became of it. **An open one's rendering is
    /// [`Rendering::Unreadable`](crate::Rendering::Unreadable) until
    /// [`landed`](crate::Delivery::landed) reads it from `compared`.**
    pub became: WhatBecameOfIt,
    /// The commit the forge pinned as the base, and the head's. `None` on
    /// anything but an open pull request.
    pub compared: Option<Compared>,
}

/// The two commits an open pull request is rendered between.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compared {
    /// The base commit the forge is comparing against.
    pub pinned: String,
    /// The head of the branch.
    pub head: String,
}
