//! What a pull request's panel reads when it opens, and the write its comment
//! box makes. Since 23.83. Beside `crate::pull_requesting`, whose read and
//! ledger follow this reuses: the standing rides every `session.changed`, and
//! the conversation is read here, when somebody looks.
//!
//! **A write is checked before the forge is reached**: a comment or a request
//! for changes with no body, and a Session the ledger has never heard of, are
//! refused with nothing written. After the write the forge is read again and
//! every Session's `pr` row follows it.

use adapter_traits::{
    CheckStanding, DiffSide as FactSide, FileAt, FileChange, FilePatch, FileSide, Mergeability, PatchedFile,
    PullRequestPageFacts, PullRequestWrite, ReviewComment as FactComment, ReviewSaid, ReviewStanding,
    ReviewerKind, Said,
};
use api::{PullRequestPanel, Refusal};
use ipc::{
    DiffSide, ManifestId, PullRequestCheckRow, PullRequestCheckState, PullRequestCommit, PullRequestEntry,
    PullRequestFile, PullRequestFilePatch, PullRequestFilePatches, PullRequestFileStatus, PullRequestMergeable, PullRequestPage, PullRequestSide, RepositoryFile,
    PullRequestReviewState, PullRequestReviewer, PullRequestReviewerKind, PullRequestVerdict, PullRequestWriteKind, PullReviewComment, PullReviewThread,
    PullReviewThreadComment, PullReviewLists, PullThreadResolved, ResolvePullThread, WritePullRequest,
};

use store::{AttachmentState, HolderKind, KeptAttachment};

use crate::daemon::Fleet;
use crate::pull_requesting::{SESSION_UNKNOWN, UNREADABLE};
use crate::session_host::repository_file::{file_of_bytes, MOST_BYTES};
use crate::session_host::drafting::{pull_request_draft, PR_DRAFT, PR_DRAFT_NUMBER};
use crate::your_review::{written_said, ReviewedOn};

/// A comment, a request for changes, or a line, file or reply comment with nothing in it. A 422.
const WRITE_BLANK: &str = "fleet.pull_request_write_blank";
/// The forge would not take the write, in its own sentence. A 409.
const WRITE_REFUSED: &str = "fleet.pull_request_write_refused";
/// A line comment whose range starts after the line it ends on. A 422.
const RANGE_BACKWARDS: &str = "fleet.pull_request_range_backwards";
/// A file the pull request does not list. A 422.
const FILE_UNKNOWN: &str = "fleet.pull_request_file_unknown";
/// A file over 8 MiB, read whole. A 422.
const FILE_TOO_BIG: &str = "fleet.pull_request_file_too_big";
/// A file that is not a picture, and has a NUL in its first 4096 bytes or is not UTF-8. A 422.
const FILE_BINARY: &str = "fleet.pull_request_file_binary";
/// A commit asked for by a name that is not one. A 422.
const COMMIT_INVALID: &str = "fleet.pull_request_commit_invalid";
/// The side as a sentence says it.
fn side_word(side: PullRequestSide) -> &'static str {
    match side {
        PullRequestSide::Head => "head",
        PullRequestSide::Base => "base",
    }
}

/// What a file says where the forge sent no patch for it.
const NO_PATCH: &str = "The forge sent no patch for this file. It is binary, or the change is too large for the forge to show.";

/// A file's `patch` and `said`: one of them, the sentence where the forge sent no patch.
fn patch_or_said(patch: Option<String>) -> (Option<String>, Option<String>) {
    match patch {
        Some(patch) => (Some(patch), None),
        None => (None, Some(NO_PATCH.to_string())),
    }
}

/// The write a request makes, or why it cannot be made and the code that says so. **With comments
/// it is one review and a body may be empty for all three kinds**: the comments are what it says.
fn write_of(write: &WritePullRequest) -> Result<PullRequestWrite, (&'static str, String)> {
    let blank = |said: &str| (WRITE_BLANK, said.to_string());
    let body = write.body.clone().filter(|body| !body.trim().is_empty());
    if write.comments.iter().any(|comment| comment_body(comment).trim().is_empty()) {
        return Err(blank("a comment on a line, a file or a thread needs something to say"));
    }
    if let Some((path, start, line)) = write.comments.iter().find_map(|comment| match comment {
        PullReviewComment::Line { path, line, start_line: Some(start), .. } if start > line => Some((path, start, line)),
        _ => None,
    }) {
        return Err((
            RANGE_BACKWARDS,
            format!("a comment on `{path}` starts on line {start}, after the line {line} it ends on"),
        ));
    }
    if !write.comments.is_empty() {
        return Ok(PullRequestWrite::Review {
            verdict: match write.kind {
                PullRequestWriteKind::Comment => ReviewSaid::Commented,
                PullRequestWriteKind::Approve => ReviewSaid::Approved,
                PullRequestWriteKind::RequestChanges => ReviewSaid::ChangesRequested,
            },
            body,
            comments: write.comments.iter().map(comment_of).collect(),
            commit: write.commit.clone().filter(|commit| !commit.trim().is_empty()),
        });
    }
    match write.kind {
        PullRequestWriteKind::Comment => body
            .map(|body| PullRequestWrite::Comment { body })
            .ok_or_else(|| blank("a comment needs something to say")),
        PullRequestWriteKind::Approve => Ok(PullRequestWrite::Approve { body }),
        PullRequestWriteKind::RequestChanges => body
            .map(|body| PullRequestWrite::RequestChanges { body })
            .ok_or_else(|| blank("a request for changes needs a reason")),
    }
}

fn comment_body(comment: &PullReviewComment) -> &str {
    match comment {
        PullReviewComment::Line { body, .. } | PullReviewComment::File { body, .. } | PullReviewComment::Reply { body, .. } => body,
    }
}

fn side_of(side: DiffSide) -> FactSide {
    match side {
        DiffSide::Left => FactSide::Left,
        DiffSide::Right => FactSide::Right,
    }
}

fn comment_of(comment: &PullReviewComment) -> FactComment {
    match comment.clone() {
        PullReviewComment::Line { path, line, side, body, start_line } => FactComment::Line {
            path,
            line,
            side: side_of(side),
            body,
            start_line,
        },
        PullReviewComment::File { path, body } => FactComment::File { path, body },
        PullReviewComment::Reply { thread, body } => FactComment::Reply { thread, body },
    }
}

/// What the reviews have come to, in the wire's words.
pub fn review_state(review: ReviewStanding) -> PullRequestReviewState {
    match review {
        ReviewStanding::Approved => PullRequestReviewState::Approved,
        ReviewStanding::ChangesRequested => PullRequestReviewState::ChangesRequested,
        ReviewStanding::Required => PullRequestReviewState::Required,
        ReviewStanding::None => PullRequestReviewState::None,
    }
}

fn verdict_of(said: ReviewSaid) -> PullRequestVerdict {
    match said {
        ReviewSaid::Approved => PullRequestVerdict::Approved,
        ReviewSaid::ChangesRequested => PullRequestVerdict::ChangesRequested,
        ReviewSaid::Commented => PullRequestVerdict::Commented,
    }
}

/// One file the forge listed, as the wire carries it.
pub fn file_patch_of(manifest_id: &ManifestId, number: u64, file: PatchedFile) -> PullRequestFilePatch {
    let (patch, said) = patch_or_said(file.patch);
    PullRequestFilePatch { manifest_id: manifest_id.clone(), number, path: file.path, patch, said, blob: file.blob }
}

/// The forge's page as the wire carries it.
fn page_of(manifest_id: ManifestId, number: u64, facts: PullRequestPageFacts) -> PullRequestPage {
    PullRequestPage {
        manifest_id,
        number,
        base: facts.base,
        author: facts.author,
        created_at: facts.created_at,
        additions: facts.additions,
        deletions: facts.deletions,
        mergeable: match facts.mergeable {
            Mergeability::Mergeable => PullRequestMergeable::Mergeable,
            Mergeability::Conflicting => PullRequestMergeable::Conflicting,
            Mergeability::Unknown => PullRequestMergeable::Unknown,
        },
        merge_state: crate::pull_requesting::merge_state_of(facts.merge_state),
        review: review_state(facts.review),
        approvals: facts.approvals,
        conversation: facts
            .conversation
            .into_iter()
            .map(|said| match said {
                Said::Comment {
                    id,
                    author,
                    bot,
                    at,
                    edited_at,
                    body,
                } => PullRequestEntry::Comment {
                    id,
                    author,
                    bot,
                    at,
                    edited_at,
                    body,
                },
                Said::Review {
                    id,
                    author,
                    bot,
                    at,
                    edited_at,
                    verdict,
                    body,
                } => PullRequestEntry::Review {
                    id,
                    author,
                    bot,
                    at,
                    edited_at,
                    verdict: verdict_of(verdict),
                    body,
                },
            })
            .collect(),
        checks: facts
            .checks
            .into_iter()
            .map(|row| PullRequestCheckRow {
                name: row.name,
                state: match row.standing {
                    CheckStanding::Passed => PullRequestCheckState::Passed,
                    CheckStanding::Failed => PullRequestCheckState::Failed,
                    CheckStanding::Running => PullRequestCheckState::Running,
                    CheckStanding::Skipped => PullRequestCheckState::Skipped,
                },
                seconds: row.seconds,
                address: row.address,
            })
            .collect(),
        files: facts
            .files
            .into_iter()
            .map(|file| PullRequestFile {
                path: file.path,
                additions: file.additions,
                deletions: file.deletions,
                status: match file.change {
                    FileChange::Added => PullRequestFileStatus::Added,
                    FileChange::Modified => PullRequestFileStatus::Modified,
                    FileChange::Removed => PullRequestFileStatus::Removed,
                    FileChange::Renamed => PullRequestFileStatus::Renamed,
                },
            })
            .collect(),
        commits: facts
            .commits
            .into_iter()
            .map(|commit| PullRequestCommit {
                sha: commit.sha,
                headline: commit.headline,
                author: commit.author,
                at: commit.at,
            })
            .collect(),
        head: facts.head,
        body: facts.body,
        threads: facts
            .threads
            .into_iter()
            .map(|thread| PullReviewThread {
                id: thread.id,
                path: thread.path,
                line: thread.line,
                start_line: thread.start_line,
                side: match thread.side {
                    FactSide::Left => DiffSide::Left,
                    FactSide::Right => DiffSide::Right,
                },
                resolved: thread.resolved,
                comments: thread
                    .comments
                    .into_iter()
                    .map(|said| PullReviewThreadComment {
                        id: said.id,
                        author: said.author,
                        bot: said.bot,
                        at: said.at,
                        edited_at: said.edited_at,
                        body: said.body,
                    })
                    .collect(),
            })
            .collect(),
        reviewers: facts
            .reviewers
            .into_iter()
            .map(|who| PullRequestReviewer {
                login: who.login,
                kind: match who.kind {
                    ReviewerKind::Person => PullRequestReviewerKind::Person,
                    ReviewerKind::Team => PullRequestReviewerKind::Team,
                },
                verdict: who.verdict.map(verdict_of),
                name: who.name,
                url: who.url,
                team: who.team,
            })
            .collect(),
        owner: None,
        draft: None,
        seen: None,
        viewed: Vec::new(),
        my_review: None,
        since_my_review: None,
    }
}

impl Fleet {
    /// The page as the forge shows it. What the reader capped is counted in
    /// the facts' `omitted`; Fleet has no log outside a Job to say it in.
    fn page_read(
        &self,
        manifest_id: &ManifestId,
        root: &str,
        number: u64,
    ) -> Result<(PullRequestPage, ReviewedOn), Refusal> {
        let facts = self
            .vcs()
            .pull_request_page_said(root, &number.to_string())
            .map_err(|said| {
                let said = said.unwrap_or_else(|| format!("the forge would not say what is on pull request {number}"));
                Refusal::Fault(self.pr_refusal(UNREADABLE, said))
            })?;
        let on = ReviewedOn::of(&facts);
        Ok((page_of(manifest_id.clone(), number, facts), on))
    }
}

impl Fleet {
    /// The page, with the owner the last reading of the open pull requests found. **No call to
    /// the store**: opening the panel waits on the forge already, and not on a second service.
    async fn page_with_owner(
        &self,
        manifest_id: &ManifestId,
        root: &str,
        number: u64,
    ) -> Result<PullRequestPage, Refusal> {
        let (mut page, on) = self.page_read(manifest_id, root, number)?;
        page.owner = self.owner_known(root, number).await;
        self.your_review_onto(&mut page, &on, root).await;
        Ok(page)
    }

    /// The page as the panel draws it: the forge's, with a description a Job proposed for it and
    /// the person has not settled. The newest, where Jobs holding it proposed several.
    async fn page_served(&self, manifest_id: &ManifestId, root: &str, number: u64) -> Result<PullRequestPage, Refusal> {
        let mut page = self.page_with_owner(manifest_id, root, number).await?;
        page.draft = self.draft_waiting_on(manifest_id, number).await;
        self.remembered_onto(&mut page, root).await;
        Ok(page)
    }

    async fn draft_waiting_on(&self, manifest_id: &ManifestId, number: u64) -> Option<ipc::PullRequestDraft> {
        let store = self.store().lock().await;
        let holders = store.attachments_at(crate::pull_requesting::PR, &number.to_string(), Some(manifest_id.as_str())).ok()?;
        let mut waiting: Vec<KeptAttachment> = holders
            .iter()
            .filter(|one| one.holder.kind == HolderKind::Session && one.state != AttachmentState::GivenBack)
            .flat_map(|one| store.attachments_of(&one.holder).unwrap_or_default())
            .filter(|one| one.kind == PR_DRAFT && one.state == AttachmentState::Standing && one.manifest_id == manifest_id.as_str())
            .filter(|one| one.detail.get(PR_DRAFT_NUMBER).is_some_and(|said| *said == number.to_string()))
            .collect();
        waiting.sort_by(|a, b| b.changed_at.cmp(&a.changed_at));
        waiting.first().and_then(pull_request_draft)
    }
}

impl PullRequestPanel for Fleet {
    async fn get_pull_request_detail(
        &self,
        manifest_id: ManifestId,
        number: u64,
    ) -> Result<PullRequestPage, Refusal> {
        let served = self.served_named(Some(&manifest_id))?;
        self.page_served(&manifest_id, served.root(), number).await
    }

    async fn pull_request_opened(&self, manifest_id: ManifestId, number: u64) {
        self.review_pull_opened(&manifest_id, number).await;
    }

    async fn get_pull_request_file(
        &self,
        manifest_id: ManifestId,
        number: u64,
        path: String,
    ) -> Result<PullRequestFilePatch, Refusal> {
        let served = self.served_named(Some(&manifest_id))?;
        let found = self
            .vcs()
            .pull_request_file_patch(served.root(), &number.to_string(), &path)
            .ok_or_else(|| {
                Refusal::Fault(self.pr_refusal(
                    UNREADABLE,
                    format!("the forge would not say what changed in {path} on pull request {number}"),
                ))
            })?;
        let (patch, said) = match found {
            FilePatch::Patch(patch) => patch_or_said(Some(patch)),
            FilePatch::NoPatch => patch_or_said(None),
            FilePatch::NoSuchFile => {
                return Err(Refusal::Unacceptable(self.pr_refusal(
                    FILE_UNKNOWN,
                    format!("pull request {number} has no file {path}"),
                )))
            }
        };
        Ok(PullRequestFilePatch {
            manifest_id,
            number,
            path,
            patch,
            said,
            blob: None,
        })
    }

    async fn get_pull_request_file_content(
        &self,
        manifest_id: ManifestId,
        number: u64,
        path: String,
        side: PullRequestSide,
    ) -> Result<RepositoryFile, Refusal> {
        let served = self.served_named(Some(&manifest_id))?;
        let (asked, at) = (path.clone(), match side {
            PullRequestSide::Head => FileSide::Head,
            PullRequestSide::Base => FileSide::Base,
        });
        let found = self
            .forge_asked(served.root(), move |vcs: &dyn crate::VersionControl, root| {
                vcs.pull_request_file_at(root, &number.to_string(), &asked, at)
            })
            .await
            .ok_or_else(|| {
                Refusal::Fault(self.pr_refusal(
                    UNREADABLE,
                    format!("the forge would not give {path} on pull request {number}"),
                ))
            })?;
        let bytes = match found {
            FileAt::Bytes(bytes) => bytes,
            FileAt::NoSuchFile => {
                return Err(Refusal::Unacceptable(self.pr_refusal(
                    FILE_UNKNOWN,
                    format!("{path} is not in pull request {number} at its {}", side_word(side)),
                )))
            }
        };
        if bytes.len() as u64 > MOST_BYTES {
            return Err(Refusal::Unacceptable(self.pr_refusal(FILE_TOO_BIG, format!("{path} is over 8 MiB"))));
        }
        file_of_bytes(std::path::Path::new(&path), bytes).map_err(|_| {
            Refusal::Unacceptable(self.pr_refusal(FILE_BINARY, format!("{path} is not text and not a picture")))
        })
    }

    async fn get_pull_request_patches(
        &self,
        manifest_id: ManifestId,
        number: u64,
    ) -> Result<PullRequestFilePatches, Refusal> {
        let served = self.served_named(Some(&manifest_id))?;
        let found = self
            .vcs()
            .pull_request_patches(served.root(), &number.to_string())
            .ok_or_else(|| {
                Refusal::Fault(self.pr_refusal(
                    UNREADABLE,
                    format!("the forge would not say what changed on pull request {number}"),
                ))
            })?;
        let files = found.into_iter().map(|file| file_patch_of(&manifest_id, number, file)).collect();
        Ok(PullRequestFilePatches { files })
    }

    async fn get_pull_request_commit_patches(
        &self,
        manifest_id: ManifestId,
        number: u64,
        commit: String,
    ) -> Result<PullRequestFilePatches, Refusal> {
        // The name goes into the forge's path, so it is a commit's or it is refused here.
        if !((7..=64).contains(&commit.len()) && commit.bytes().all(|byte| byte.is_ascii_hexdigit())) {
            return Err(Refusal::Unacceptable(
                self.pr_refusal(COMMIT_INVALID, format!("{commit} is not a commit")),
            ));
        }
        let served = self.served_named(Some(&manifest_id))?;
        let asked = commit.clone();
        let found = self
            .forge_asked(served.root(), move |vcs: &dyn crate::VersionControl, root| vcs.commit_patches(root, &asked))
            .await
            .ok_or_else(|| {
                Refusal::Fault(self.pr_refusal(
                    UNREADABLE,
                    format!("the forge would not say what commit {commit} changed on pull request {number}"),
                ))
            })?;
        let files = found.into_iter().map(|file| file_patch_of(&manifest_id, number, file)).collect();
        Ok(PullRequestFilePatches { files })
    }

    async fn write_pull_request(
        &self,
        manifest_id: ManifestId,
        write: WritePullRequest,
    ) -> Result<PullRequestPage, Refusal> {
        let served = self.served_named(Some(&manifest_id))?;
        let root = served.root();
        let number = write.pull_request;
        let to_write = write_of(&write)
            .map_err(|(code, said)| Refusal::Unacceptable(self.pr_refusal(code, said)))?;
        if let Some(id) = &write.session_id {
            let kept = self
                .store()
                .lock()
                .await
                .session(id.as_str())
                .map_err(|why| self.refusal(crate::adrift::Adrift::Writing(why)))?;
            if kept.is_none() {
                return Err(Refusal::Unacceptable(self.pr_refusal(
                    SESSION_UNKNOWN,
                    format!("no job `{}` has reported to Fleet", id.as_str()),
                )));
            }
        }
        self.vcs()
            .write_pull_request(root, &number.to_string(), &to_write)
            .map_err(|said| Refusal::IllegalMove(self.pr_refusal(WRITE_REFUSED, said)))?;
        // The review is kept before the page is read, so a read that lags the write cannot hide it.
        let read_at = write.commit.clone().filter(|commit| !commit.trim().is_empty());
        let reviewed = written_said(&to_write);
        if let Some(said) = reviewed {
            self.review_written(&manifest_id, root, number, said, read_at.clone()).await;
        }
        // **The write is taken whatever follows**: the ledger is kept current on
        // a best effort, and a standing the forge would not read leaves the rows
        // as they were.
        if let Ok(state) = self.pull_request_read(&manifest_id, root, number) {
            self.ledger_follows(&state).await;
        }
        let mut page = self.page_served(&manifest_id, root, number).await?;
        // Written on the branch as it stands: the head the page shows, which nothing came after.
        if let (Some(said), None, Some(head)) = (reviewed, read_at, page.head.clone()) {
            let wrote = page.my_review.as_ref().is_some_and(|it| it.commit.is_none());
            let kept = self.review_written(&manifest_id, root, number, said, Some(head)).await;
            if wrote && kept.is_some() {
                page.my_review = kept;
                if let Some(since) = page.since_my_review.as_mut() {
                    since.commits = Some(0);
                }
            }
        }
        Ok(page)
    }

    async fn get_review_lists(self: std::sync::Arc<Self>, project: Option<String>) -> Result<PullReviewLists, Refusal> {
        self.review_lists_answered(project).await
    }

    async fn list_review_tools(&self, manifest_id: ManifestId) -> Result<ipc::ReviewTools, Refusal> {
        self.review_tools_read(manifest_id).await
    }

    async fn save_review_tool(
        &self,
        manifest_id: ManifestId,
        save: ipc::SaveReviewTool,
    ) -> Result<ipc::ReviewTools, Refusal> {
        self.review_tool_saved(manifest_id, save).await
    }

    async fn start_review_run(
        self: std::sync::Arc<Self>,
        manifest_id: ManifestId,
        start: ipc::StartReviewRun,
    ) -> Result<ipc::ReviewRun, Refusal> {
        self.review_run_started_by_hand(manifest_id, start).await
    }

    async fn stop_review_run(&self, manifest_id: ManifestId, stop: ipc::StopReviewRun) -> Result<ipc::ReviewRun, Refusal> {
        self.review_run_stopped(manifest_id, stop).await
    }

    async fn waive_check_finding(&self, waive: ipc::WaiveCheckFinding) -> Result<ipc::CheckFindingMarked, Refusal> {
        self.check_finding_waived(waive).await
    }

    async fn send_back_check_finding(self: std::sync::Arc<Self>, back: ipc::SendBackCheckFinding) -> Result<ipc::CheckFindingMarked, Refusal> {
        self.check_finding_sent_back(back).await
    }

    async fn dismiss_check_finding(&self, dismiss: ipc::DismissCheckFinding) -> Result<ipc::DismissCheckFinding, Refusal> {
        self.check_finding_dismissed(dismiss).await
    }

    async fn rule_on_dispute(self: std::sync::Arc<Self>, ruling: ipc::RuleOnDispute) -> Result<ipc::CheckFindingMarked, Refusal> {
        self.check_dispute_ruled(ruling).await
    }

    async fn release_check_cap(self: std::sync::Arc<Self>, release: ipc::ReleaseCheckCap) -> Result<ipc::ChecksStarted, Refusal> {
        self.check_cap_released(release).await
    }

    async fn run_asked_checks(self: std::sync::Arc<Self>, run: ipc::RunAskedChecks) -> Result<ipc::CheckAskAnswered, Refusal> {
        self.check_asks_run(run).await
    }

    async fn skip_asked_checks(self: std::sync::Arc<Self>, skip: ipc::SkipAskedChecks) -> Result<ipc::CheckAskAnswered, Refusal> {
        self.check_asks_skipped(skip).await
    }

    async fn get_review_runs(&self, manifest_id: ManifestId, number: u64) -> Result<ipc::ReviewRuns, Refusal> {
        self.review_runs_read(manifest_id, number).await
    }

    async fn start_review_search(
        self: std::sync::Arc<Self>,
        start: ipc::StartReviewSearch,
    ) -> Result<ipc::ReviewRun, Refusal> {
        self.review_search_started(start).await
    }

    async fn get_review_searches(&self) -> Result<ipc::ReviewRuns, Refusal> {
        self.review_searches_read().await
    }

    async fn forget_review_search(&self, forget: ipc::ForgetReviewSearch) -> Result<ipc::ReviewRuns, Refusal> {
        self.review_search_forgotten(forget).await
    }

    async fn find_walk_place(&self, manifest_id: ManifestId, number: u64) -> Result<ipc::WalkPlaceFound, Refusal> {
        self.walk_place_found(manifest_id, number).await
    }

    async fn list_walk_places(&self) -> Result<ipc::RememberedPlaces, Refusal> {
        self.walk_places_listed().await
    }

    async fn save_walk_place(
        &self,
        manifest_id: ManifestId,
        save: ipc::SaveWalkPlace,
    ) -> Result<ipc::RememberedPlace, Refusal> {
        self.walk_place_saved(manifest_id, save).await
    }

    async fn forget_walk_place(&self, manifest_id: ManifestId, id: String) -> Result<ipc::RememberedPlaces, Refusal> {
        self.walk_place_forgotten(manifest_id, id).await
    }

    async fn list_pull_request_notes(
        &self,
        manifest_id: ManifestId,
        number: u32,
    ) -> Result<ipc::PullRequestNotes, Refusal> {
        self.pull_request_notes_listed(manifest_id, number).await
    }

    async fn save_pull_request_note(
        &self,
        manifest_id: ManifestId,
        number: u32,
        save: ipc::SavePullRequestNote,
    ) -> Result<ipc::PullRequestNote, Refusal> {
        self.pull_request_note_saved(manifest_id, number, save).await
    }

    async fn remove_pull_request_note(
        &self,
        manifest_id: ManifestId,
        number: u32,
        id: String,
    ) -> Result<ipc::PullRequestNotes, Refusal> {
        self.pull_request_note_removed(manifest_id, number, id).await
    }

    async fn send_pull_request_notes(
        &self,
        manifest_id: ManifestId,
        number: u32,
        send: ipc::SendPullRequestNotes,
    ) -> Result<ipc::PullRequestNotes, Refusal> {
        self.pull_request_notes_sent(manifest_id, number, send).await
    }

    async fn open_review_walk(
        self: std::sync::Arc<Self>,
        manifest_id: ManifestId,
        open: ipc::OpenReviewWalk,
    ) -> Result<ipc::ReviewWalk, Refusal> {
        self.review_walk_opened(manifest_id, open).await
    }

    async fn close_review_walk(&self, manifest_id: ManifestId, id: String) -> Result<ipc::ReviewWalk, Refusal> {
        self.review_walk_closed(manifest_id, id).await
    }

    async fn mark_pull_request_seen(&self, manifest_id: ManifestId, mark: ipc::MarkPullSeen) -> Result<ipc::PullSeen, Refusal> {
        self.pull_seen_marked(manifest_id, mark).await
    }

    async fn mark_file_viewed(&self, manifest_id: ManifestId, mark: ipc::MarkFileViewed) -> Result<ipc::PullViewedFile, Refusal> {
        self.file_viewed_marked(manifest_id, mark).await
    }

    async fn ignore_pull_request(&self, manifest_id: ManifestId, ignore: ipc::IgnorePull) -> Result<ipc::PullIgnored, Refusal> {
        self.pull_ignored(manifest_id, ignore).await
    }

    async fn unignore_pull_request(&self, manifest_id: ManifestId, ignore: ipc::IgnorePull) -> Result<ipc::IgnorePull, Refusal> {
        self.pull_unignored(manifest_id, ignore).await
    }

    async fn unmark_file_viewed(
        &self,
        manifest_id: ManifestId,
        unmark: ipc::UnmarkFileViewed,
    ) -> Result<ipc::UnmarkFileViewed, Refusal> {
        self.file_viewed_unmarked(manifest_id, unmark).await
    }

    async fn get_pull_request_compare(
        &self,
        manifest_id: ManifestId,
        number: u64,
        of: ipc::PullRequestCompareOf,
    ) -> Result<ipc::PullRequestCompare, Refusal> {
        self.pull_request_compared(manifest_id, number, of).await
    }

    async fn list_review_layouts(&self) -> Result<ipc::ReviewLayouts, Refusal> {
        self.review_layouts_listed().await
    }

    async fn save_review_layout(&self, save: ipc::SaveReviewLayout) -> Result<ipc::ReviewLayouts, Refusal> {
        self.review_layout_saved(save).await
    }

    async fn delete_review_layout(&self, named: ipc::NamedReviewLayout) -> Result<ipc::ReviewLayouts, Refusal> {
        self.review_layout_deleted(named).await
    }

    async fn pick_review_layout(&self, named: ipc::NamedReviewLayout) -> Result<ipc::ReviewLayouts, Refusal> {
        self.review_layout_picked(named).await
    }

    async fn resolve_review_thread(
        &self,
        manifest_id: ManifestId,
        resolve: ResolvePullThread,
    ) -> Result<PullThreadResolved, Refusal> {
        let served = self.served_named(Some(&manifest_id))?;
        self.review_thread_resolved(served.root(), resolve)
    }
}
