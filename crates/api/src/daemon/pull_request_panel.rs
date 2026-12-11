//! What a pull request's panel reads when it opens, and the one write its
//! comment box makes. Since 23.83.
//!
//! Beside [`PullRequests`](super::PullRequests), which answers the pull
//! request's standing and rides every `session.changed`: a conversation is
//! read when somebody looks, not carried.

use std::future::Future;

use ipc::{
    ForgetReviewSearch, ManifestId, OpenReviewWalk, PullRequestFilePatch, PullRequestFilePatches, PullRequestPage, PullRequestSide, PullReviewLists, RepositoryFile,
    PullThreadResolved, RememberedPlace, RememberedPlaces, ResolvePullThread, ReviewRun, ReviewRuns, ReviewTools,
    ReviewWalk, SaveReviewTool, SaveWalkPlace, StartReviewRun, StartReviewSearch, WalkPlaceFound, WritePullRequest,
    PullRequestNote, PullRequestNotes, SavePullRequestNote, SendPullRequestNotes,
};

use crate::daemon::Refusal;

#[api_twin::twin]
pub trait PullRequestPanel: Send + Sync + 'static {
    /// `get_pull_request_detail` — the conversation, checks, files and commits
    /// as the forge shows them. [`Refusal::Fault`] where it would not answer.
    fn get_pull_request_detail(
        &self,
        manifest_id: ManifestId,
        number: u64,
    ) -> impl Future<Output = Result<PullRequestPage, Refusal>> + Send;

    /// He opened a pull request's page: `get_pull_request_detail` answered to a caller no Job holds,
    /// which is Bridge. A review asked of him on it counts as opened from now.
    fn pull_request_opened(&self, manifest_id: ManifestId, number: u64) -> impl Future<Output = ()> + Send;

    /// `get_pull_request_file` — one file's patch, read when a person opens it.
    /// [`Refusal::Fault`] where the forge would not answer,
    /// [`Refusal::Unacceptable`] for a path the pull request does not list.
    fn get_pull_request_file(
        &self,
        manifest_id: ManifestId,
        number: u64,
        path: String,
    ) -> impl Future<Output = Result<PullRequestFilePatch, Refusal>> + Send;

    /// `get_pull_request_file_content` — one file whole at the pull request's head or its base, as
    /// text or as a picture. [`Refusal::Unacceptable`] for a file not at that side, over 8 MiB, or
    /// neither text nor a picture; [`Refusal::Fault`] where the forge would not answer.
    fn get_pull_request_file_content(
        &self,
        manifest_id: ManifestId,
        number: u64,
        path: String,
        side: PullRequestSide,
    ) -> impl Future<Output = Result<RepositoryFile, Refusal>> + Send;

    /// `get_pull_request_patches` — every file's patch, in the forge's order.
    /// [`Refusal::Fault`] where the forge would not answer.
    fn get_pull_request_patches(
        &self,
        manifest_id: ManifestId,
        number: u64,
    ) -> impl Future<Output = Result<PullRequestFilePatches, Refusal>> + Send;

    /// `get_pull_request_commit_patches` — every file one commit changed, against its first
    /// parent, in the shape [`get_pull_request_patches`](Self::get_pull_request_patches) answers.
    /// [`Refusal::Unacceptable`] for a name that is not a commit; [`Refusal::Fault`] where the
    /// forge would not answer.
    fn get_pull_request_commit_patches(
        &self,
        manifest_id: ManifestId,
        number: u64,
        commit: String,
    ) -> impl Future<Output = Result<PullRequestFilePatches, Refusal>> + Send;

    /// `write_pull_request` — a comment, an approval or a request for changes.
    /// **A write to a shared place, a person's ask.** Answers the page read
    /// again afterwards. [`Refusal::Unacceptable`] for a comment or a request
    /// with no body, and for a Session the ledger does not know.
    fn write_pull_request(
        &self,
        manifest_id: ManifestId,
        write: WritePullRequest,
    ) -> impl Future<Output = Result<PullRequestPage, Refusal>> + Send;

    /// `get_review_lists` — the pull requests waiting on the person, as four lists read from
    /// the forge across every served repository. **Read when somebody looks, never polled.**
    /// With `project`, every list keeps only the rows of that project's member repositories.
    /// [`Refusal::Fault`] where no list could be read, or no login is known; [`Refusal::NotFound`]
    /// for a project he has none of. **Where lists were kept, they answer at once** with `refreshing` set,
    /// and the read of the forge goes on a task of its own, which ends as the event `review_lists.changed`.
    fn get_review_lists(
        self: std::sync::Arc<Self>,
        project: Option<String>,
    ) -> impl Future<Output = Result<PullReviewLists, Refusal>> + Send;

    /// `resolve_review_thread` — resolve a conversation on a pull request's diff, or open it
    /// again. **A write to a shared place, taken at once**, so a person's press.
    /// [`Refusal::IllegalMove`] with the forge's own sentence where it would not take it.
    fn resolve_review_thread(
        &self,
        manifest_id: ManifestId,
        resolve: ResolvePullThread,
    ) -> impl Future<Output = Result<PullThreadResolved, Refusal>> + Send;

    /// `list_review_tools` — the review tools and explanations a repository has, Kit's
    /// over the repository's, which is over Armada's, and the files left out and why. Read from the folders each time.
    fn list_review_tools(
        &self,
        manifest_id: ManifestId,
    ) -> impl Future<Output = Result<ReviewTools, Refusal>> + Send;

    /// `save_review_tool` — write one definition in Kit's folder or the repository's.
    /// [`Refusal::Unacceptable`] for a blank or wordless name, a blank prompt, and an id the
    /// scope already defines unless `overwrite`; [`Refusal::Fault`] where it cannot be written.
    fn save_review_tool(
        &self,
        manifest_id: ManifestId,
        save: SaveReviewTool,
    ) -> impl Future<Output = Result<ReviewTools, Refusal>> + Send;

    /// `start_review_run` — ask an agent, read-only, about a pull request. **Answers at once**:
    /// a kept result, the run already going, or a new one queued whose work goes on a task of
    /// its own. [`Refusal::Unacceptable`] for a name no definition has or a blank question;
    /// [`Refusal::Fault`] where the forge would not give the pull request.
    fn start_review_run(
        self: std::sync::Arc<Self>,
        manifest_id: ManifestId,
        start: StartReviewRun,
    ) -> impl Future<Output = Result<ReviewRun, Refusal>> + Send;

    /// `stop_review_run` — end a queued or running run of a pull request, give its bay back and
    /// keep it stopped. Answers the run as it ended, or as it stands where it had already ended.
    /// [`Refusal::Unacceptable`] where no run of that kind and name was ever kept.
    fn stop_review_run(
        &self,
        manifest_id: ManifestId,
        stop: ipc::StopReviewRun,
    ) -> impl Future<Output = Result<ReviewRun, Refusal>> + Send;

    /// `waive_check_finding` — the owner clears one finding a Job's review tools left, with a line of
    /// reason. [`Refusal::Unacceptable`] for a repository, pull request or finding that is not so, a
    /// tool still going, or a blank or over-long reason.
    fn waive_check_finding(
        &self,
        waive: ipc::WaiveCheckFinding,
    ) -> impl Future<Output = Result<ipc::CheckFindingMarked, Refusal>> + Send;

    /// `send_back_check_finding` — the owner gives the Job one more round for one finding, and the
    /// Job is told. Refused as `waive_check_finding` is.
    fn send_back_check_finding(
        self: std::sync::Arc<Self>,
        back: ipc::SendBackCheckFinding,
    ) -> impl Future<Output = Result<ipc::CheckFindingMarked, Refusal>> + Send;

    /// `dismiss_check_finding` — the owner takes one finding off his card, and the Job is told nothing.
    /// Answers the body it was sent. Refused as `waive_check_finding` is.
    fn dismiss_check_finding(
        &self,
        dismiss: ipc::DismissCheckFinding,
    ) -> impl Future<Output = Result<ipc::DismissCheckFinding, Refusal>> + Send;

    /// `rule_on_dispute` — agreeing waives the finding with the Job's reason, not agreeing sends it
    /// back. Refused as `waive_check_finding` is, and for a finding the Job did not dispute.
    fn rule_on_dispute(
        self: std::sync::Arc<Self>,
        ruling: ipc::RuleOnDispute,
    ) -> impl Future<Output = Result<ipc::CheckFindingMarked, Refusal>> + Send;

    /// `release_check_cap` — the review runs held past a pull request's cap go on, until its next
    /// push. [`Refusal::Unacceptable`] for a repository that is not served or a head the forge will not say.
    fn release_check_cap(
        self: std::sync::Arc<Self>,
        release: ipc::ReleaseCheckCap,
    ) -> impl Future<Output = Result<ipc::ChecksStarted, Refusal>> + Send;

    /// `run_asked_checks` — the ticked Ask me checks of a pull request's ask start now, and every other check of the
    /// ask is skipped. [`Refusal::Unacceptable`] for a repository that is not served or a pull request with no ask open.
    fn run_asked_checks(
        self: std::sync::Arc<Self>,
        run: ipc::RunAskedChecks,
    ) -> impl Future<Output = Result<ipc::CheckAskAnswered, Refusal>> + Send;

    /// `skip_asked_checks` — the Ask me checks named, or every one, are skipped, and the ask shrinks or goes.
    /// [`Refusal::Unacceptable`] for a repository that is not served or a pull request with no ask open.
    fn skip_asked_checks(
        self: std::sync::Arc<Self>,
        skip: ipc::SkipAskedChecks,
    ) -> impl Future<Output = Result<ipc::CheckAskAnswered, Refusal>> + Send;

    /// `get_review_runs` — every run kept or going for a pull request, newest first.
    fn get_review_runs(
        &self,
        manifest_id: ManifestId,
        number: u64,
    ) -> impl Future<Output = Result<ReviewRuns, Refusal>> + Send;

    /// `start_review_search` — Natural Search: the person's words put to every open pull request
    /// of the served repositories. **Answers at once**, as `start_review_run` does.
    /// [`Refusal::Unacceptable`] for blank or over-long words; [`Refusal::Fault`] where the forge
    /// would not list the open pull requests.
    fn start_review_search(
        self: std::sync::Arc<Self>,
        start: StartReviewSearch,
    ) -> impl Future<Output = Result<ReviewRun, Refusal>> + Send;

    /// `get_review_searches` — every search kept or going, newest first.
    fn get_review_searches(&self) -> impl Future<Output = Result<ReviewRuns, Refusal>> + Send;

    /// `forget_review_search` — drop a kept search. Answers the searches kept now.
    fn forget_review_search(
        &self,
        forget: ForgetReviewSearch,
    ) -> impl Future<Output = Result<ReviewRuns, Refusal>> + Send;

    /// `find_walk_place` — where a pull request's change runs, from the pull request and then from
    /// what Fleet remembers. **Reads and spends nothing.**
    fn find_walk_place(
        &self,
        manifest_id: ManifestId,
        number: u64,
    ) -> impl Future<Output = Result<WalkPlaceFound, Refusal>> + Send;

    /// `list_walk_places` — every place Fleet remembers a change runs.
    fn list_walk_places(&self) -> impl Future<Output = Result<RememberedPlaces, Refusal>> + Send;

    /// `save_walk_place` — remember where changes to an area run. [`Refusal::Unacceptable`] for a
    /// place that cannot be walked or an area that is not a directory of the repository.
    fn save_walk_place(
        &self,
        manifest_id: ManifestId,
        save: SaveWalkPlace,
    ) -> impl Future<Output = Result<RememberedPlace, Refusal>> + Send;

    /// `forget_walk_place` — stop remembering a place. Answers what is kept now.
    fn forget_walk_place(
        &self,
        manifest_id: ManifestId,
        id: String,
    ) -> impl Future<Output = Result<RememberedPlaces, Refusal>> + Send;

    /// `list_pull_request_notes` — the owner's notes on one pull request, oldest first.
    fn list_pull_request_notes(
        &self,
        manifest_id: ManifestId,
        number: u32,
    ) -> impl Future<Output = Result<PullRequestNotes, Refusal>> + Send;

    /// `save_pull_request_note` — make a note, or edit the body of one open and unsent.
    /// [`Refusal::Unacceptable`] for a blank body or a note that cannot be edited.
    fn save_pull_request_note(
        &self,
        manifest_id: ManifestId,
        number: u32,
        save: SavePullRequestNote,
    ) -> impl Future<Output = Result<PullRequestNote, Refusal>> + Send;

    /// `remove_pull_request_note` — answers the notes kept on the pull request now.
    fn remove_pull_request_note(
        &self,
        manifest_id: ManifestId,
        number: u32,
        id: String,
    ) -> impl Future<Output = Result<PullRequestNotes, Refusal>> + Send;

    /// `send_pull_request_notes` — record that notes were sent to a Job. **Sends nothing.**
    fn send_pull_request_notes(
        &self,
        manifest_id: ManifestId,
        number: u32,
        send: SendPullRequestNotes,
    ) -> impl Future<Output = Result<PullRequestNotes, Refusal>> + Send;

    /// `open_review_walk` — hold up the place a pull request's change runs. **Answers at once**;
    /// a pulled-down place's progress arrives as `review_walk.changed`.
    fn open_review_walk(
        self: std::sync::Arc<Self>,
        manifest_id: ManifestId,
        open: OpenReviewWalk,
    ) -> impl Future<Output = Result<ReviewWalk, Refusal>> + Send;

    /// `close_review_walk` — stop a held walk's server and give its bay back. Idempotent.
    fn close_review_walk(
        &self,
        manifest_id: ManifestId,
        id: String,
    ) -> impl Future<Output = Result<ReviewWalk, Refusal>> + Send;

    /// `mark_pull_request_seen` — keep the head he left a pull request at.
    /// [`Refusal::Unacceptable`] for a head that is not a commit.
    fn mark_pull_request_seen(
        &self,
        manifest_id: ManifestId,
        mark: ipc::MarkPullSeen,
    ) -> impl Future<Output = Result<ipc::PullSeen, Refusal>> + Send;

    /// `ignore_pull_request` — keep a pull request as ignored, on this Mac only.
    fn ignore_pull_request(
        &self,
        manifest_id: ManifestId,
        ignore: ipc::IgnorePull,
    ) -> impl Future<Output = Result<ipc::PullIgnored, Refusal>> + Send;

    /// `unignore_pull_request` — stop ignoring it. Idempotent.
    fn unignore_pull_request(
        &self,
        manifest_id: ManifestId,
        ignore: ipc::IgnorePull,
    ) -> impl Future<Output = Result<ipc::IgnorePull, Refusal>> + Send;

    /// `mark_file_viewed` — keep a file as viewed at a commit and blob.
    fn mark_file_viewed(
        &self,
        manifest_id: ManifestId,
        mark: ipc::MarkFileViewed,
    ) -> impl Future<Output = Result<ipc::PullViewedFile, Refusal>> + Send;

    /// `unmark_file_viewed` — forget a file's viewed mark. Idempotent.
    fn unmark_file_viewed(
        &self,
        manifest_id: ManifestId,
        unmark: ipc::UnmarkFileViewed,
    ) -> impl Future<Output = Result<ipc::UnmarkFileViewed, Refusal>> + Send;

    /// `get_pull_request_compare` — the files changed between two commits, from their merge base.
    /// A base the forge lost is [`ipc::PullRequestCompare::BaseGone`], not a refusal.
    fn get_pull_request_compare(
        &self,
        manifest_id: ManifestId,
        number: u64,
        of: ipc::PullRequestCompareOf,
    ) -> impl Future<Output = Result<ipc::PullRequestCompare, Refusal>> + Send;

    /// `list_review_layouts` — every named Reviews layout, Fleet's Default first, and the pick.
    fn list_review_layouts(&self) -> impl Future<Output = Result<ipc::ReviewLayouts, Refusal>> + Send;

    /// `save_review_layout` — keep a layout under a name. [`Refusal::Unacceptable`] for Default's.
    fn save_review_layout(
        &self,
        save: ipc::SaveReviewLayout,
    ) -> impl Future<Output = Result<ipc::ReviewLayouts, Refusal>> + Send;

    /// `delete_review_layout` — forget one he saved; a deleted pick falls back to Default.
    fn delete_review_layout(
        &self,
        named: ipc::NamedReviewLayout,
    ) -> impl Future<Output = Result<ipc::ReviewLayouts, Refusal>> + Send;

    /// `pick_review_layout` — the layout every pull request opens on.
    fn pick_review_layout(
        &self,
        named: ipc::NamedReviewLayout,
    ) -> impl Future<Output = Result<ipc::ReviewLayouts, Refusal>> + Send;
}
