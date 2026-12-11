//! A pull request, as the fake answers one: the same open pull request for any
//! number, with its checks passed. What Fleet reads and writes on a forge is
//! `fleet::pull_requesting`'s, against a scripted one.

use ipc::{
    ForgeChecks, ManifestId, PullRequestMergeState, PullRequestMergeable, PullRequestPage, PullRequestReviewState,
    PullRequestStanding, PullRequestState, WritePullRequest,
};

use super::FakeDaemon;
use crate::{PullRequestPanel, PullRequests, Refusal};

fn open(manifest_id: ManifestId, number: u64) -> PullRequestState {
    PullRequestState {
        manifest_id,
        number,
        state: PullRequestStanding::Open,
        auto_merge: false,
        queued: false,
        checks: ForgeChecks::Passed,
        title: "A pull request".into(),
        branch: "a/branch".into(),
        base: "main".into(),
        address: format!("https://forge.invalid/a/b/pull/{number}"),
        body: None,
        closes: Vec::new(),
        merge_state: PullRequestMergeState::Clean,
    }
}

impl PullRequests for FakeDaemon {
    async fn get_pull_request(
        &self,
        manifest_id: ManifestId,
        number: u64,
    ) -> Result<PullRequestState, Refusal> {
        Ok(open(manifest_id, number))
    }

    async fn ready_pull_request(
        self: std::sync::Arc<Self>,
        manifest_id: ManifestId,
        number: u64,
    ) -> Result<PullRequestState, Refusal> {
        Ok(open(manifest_id, number))
    }

    async fn merge_pull_request_by_number(
        self: std::sync::Arc<Self>,
        manifest_id: ManifestId,
        number: u64,
    ) -> Result<PullRequestState, Refusal> {
        Ok(PullRequestState {
            state: PullRequestStanding::Merged,
            ..open(manifest_id, number)
        })
    }

    async fn enable_auto_merge(
        self: std::sync::Arc<Self>,
        manifest_id: ManifestId,
        number: u64,
    ) -> Result<PullRequestState, Refusal> {
        Ok(PullRequestState {
            auto_merge: true,
            ..open(manifest_id, number)
        })
    }

    async fn refresh_pull_request(
        self: std::sync::Arc<Self>,
        manifest_id: ManifestId,
        number: u64,
    ) -> Result<PullRequestState, Refusal> {
        Ok(open(manifest_id, number))
    }
}

fn page(manifest_id: ManifestId, number: u64) -> PullRequestPage {
    PullRequestPage {
        manifest_id,
        number,
        base: "main".into(),
        author: None,
        created_at: None,
        additions: 0,
        deletions: 0,
        mergeable: PullRequestMergeable::Unknown,
        merge_state: PullRequestMergeState::Unknown,
        review: PullRequestReviewState::None,
        approvals: 0,
        conversation: Vec::new(),
        checks: Vec::new(),
        files: Vec::new(),
        commits: Vec::new(),
        head: None,
        body: None,
        threads: Vec::new(),
        reviewers: Vec::new(),
        owner: None,
        draft: None,
        seen: None,
        viewed: Vec::new(),
        my_review: None,
        since_my_review: None,
    }
}

impl PullRequestPanel for FakeDaemon {
    async fn get_pull_request_detail(
        &self,
        manifest_id: ManifestId,
        number: u64,
    ) -> Result<PullRequestPage, Refusal> {
        Ok(page(manifest_id, number))
    }

    async fn pull_request_opened(&self, manifest_id: ManifestId, number: u64) {
        self.opened.lock().expect("not poisoned").push((manifest_id.as_str().to_string(), number));
    }

    async fn get_pull_request_file(
        &self,
        manifest_id: ManifestId,
        number: u64,
        path: String,
    ) -> Result<ipc::PullRequestFilePatch, Refusal> {
        Ok(ipc::PullRequestFilePatch {
            manifest_id,
            number,
            path,
            patch: None,
            said: None,
            blob: None,
        })
    }

    async fn get_pull_request_file_content(
        &self,
        _manifest_id: ManifestId,
        _number: u64,
        path: String,
        side: ipc::PullRequestSide,
    ) -> Result<ipc::RepositoryFile, Refusal> {
        Ok(ipc::RepositoryFile::Text { text: format!("{path} at {side:?}"), media_type: "text/plain".into() })
    }

    async fn get_pull_request_patches(
        &self,
        manifest_id: ManifestId,
        number: u64,
    ) -> Result<ipc::PullRequestFilePatches, Refusal> {
        Ok(ipc::PullRequestFilePatches {
            files: vec![ipc::PullRequestFilePatch {
                manifest_id,
                number,
                path: "a.rs".into(),
                patch: Some("@@ -1 +1 @@\n-a\n+b".into()),
                said: None,
                blob: None,
            }],
        })
    }

    /// One file, named after the commit asked, so a test sees which commit reached the daemon.
    async fn get_pull_request_commit_patches(
        &self,
        manifest_id: ManifestId,
        number: u64,
        commit: String,
    ) -> Result<ipc::PullRequestFilePatches, Refusal> {
        Ok(ipc::PullRequestFilePatches {
            files: vec![ipc::PullRequestFilePatch {
                manifest_id,
                number,
                path: format!("{commit}.rs"),
                patch: Some("@@ -1 +1 @@\n-a\n+b".into()),
                said: None,
                blob: None,
            }],
        })
    }

    async fn write_pull_request(
        &self,
        manifest_id: ManifestId,
        write: WritePullRequest,
    ) -> Result<PullRequestPage, Refusal> {
        Ok(page(manifest_id, write.pull_request))
    }

    async fn get_review_lists(self: std::sync::Arc<Self>, _project: Option<String>) -> Result<ipc::PullReviewLists, Refusal> {
        Ok(ipc::PullReviewLists {
            me: "octocat".into(),
            fetched_at: "2026-10-16T09:00:00Z".into(),
            requested: Vec::new(),
            team: Vec::new(),
            assigned: Vec::new(),
            mine: Vec::new(),
            reviewing: Vec::new(),
            silent: Vec::new(),
            rate_limited: None,
            refreshing: false,
        })
    }

    async fn list_review_tools(&self, _manifest_id: ManifestId) -> Result<ipc::ReviewTools, Refusal> {
        Ok(ipc::ReviewTools {
            tools: Vec::new(),
            left_out: Vec::new(),
        })
    }

    async fn save_review_tool(
        &self,
        _manifest_id: ManifestId,
        _save: ipc::SaveReviewTool,
    ) -> Result<ipc::ReviewTools, Refusal> {
        Ok(ipc::ReviewTools {
            tools: Vec::new(),
            left_out: Vec::new(),
        })
    }

    async fn start_review_run(
        self: std::sync::Arc<Self>,
        manifest_id: ManifestId,
        start: ipc::StartReviewRun,
    ) -> Result<ipc::ReviewRun, Refusal> {
        Ok(ipc::ReviewRun {
            manifest_id,
            number: start.number,
            kind: start.kind,
            name: start.name,
            head: "0".repeat(40),
            since: start.since,
            state: ipc::ReviewRunState::Queued,
            started_at: "2026-10-16T09:00:00Z".into(),
            finished_at: None,
            failed: None,
            result: None,
            cost_micros: None,
        })
    }

    async fn stop_review_run(&self, manifest_id: ManifestId, stop: ipc::StopReviewRun) -> Result<ipc::ReviewRun, Refusal> {
        Ok(ipc::ReviewRun {
            manifest_id,
            number: stop.number,
            kind: stop.kind,
            name: stop.name,
            head: "0".repeat(40),
            since: None,
            state: ipc::ReviewRunState::Stopped,
            started_at: "2026-10-16T09:00:00Z".into(),
            finished_at: Some("2026-10-16T09:01:00Z".into()),
            failed: None,
            result: None,
            cost_micros: None,
        })
    }

    async fn waive_check_finding(&self, waive: ipc::WaiveCheckFinding) -> Result<ipc::CheckFindingMarked, Refusal> {
        Ok(ipc::CheckFindingMarked { number: waive.number, finding: waive.finding, mark: ipc::FindingMark::Waived { reason: waive.reason } })
    }

    async fn send_back_check_finding(self: std::sync::Arc<Self>, back: ipc::SendBackCheckFinding) -> Result<ipc::CheckFindingMarked, Refusal> {
        Ok(ipc::CheckFindingMarked { number: back.number, finding: back.finding, mark: ipc::FindingMark::SentBack })
    }

    async fn dismiss_check_finding(&self, dismiss: ipc::DismissCheckFinding) -> Result<ipc::DismissCheckFinding, Refusal> {
        Ok(dismiss)
    }

    async fn rule_on_dispute(self: std::sync::Arc<Self>, ruling: ipc::RuleOnDispute) -> Result<ipc::CheckFindingMarked, Refusal> {
        let mark = match ruling.agree {
            true => ipc::FindingMark::Waived { reason: String::from("the Job's reason") },
            false => ipc::FindingMark::SentBack,
        };
        Ok(ipc::CheckFindingMarked { number: ruling.number, finding: ruling.finding, mark })
    }

    async fn release_check_cap(self: std::sync::Arc<Self>, release: ipc::ReleaseCheckCap) -> Result<ipc::ChecksStarted, Refusal> {
        Ok(ipc::ChecksStarted { number: release.number, head: None, tools: Vec::new(), refused: Vec::new() })
    }

    async fn run_asked_checks(self: std::sync::Arc<Self>, run: ipc::RunAskedChecks) -> Result<ipc::CheckAskAnswered, Refusal> {
        Ok(ipc::CheckAskAnswered { number: run.number, head: None, started: Vec::new(), skipped: Vec::new(), refused: Vec::new() })
    }

    async fn skip_asked_checks(self: std::sync::Arc<Self>, skip: ipc::SkipAskedChecks) -> Result<ipc::CheckAskAnswered, Refusal> {
        Ok(ipc::CheckAskAnswered { number: skip.number, head: None, started: Vec::new(), skipped: Vec::new(), refused: Vec::new() })
    }

    async fn get_review_runs(&self, _manifest_id: ManifestId, _number: u64) -> Result<ipc::ReviewRuns, Refusal> {
        Ok(ipc::ReviewRuns { runs: Vec::new() })
    }

    async fn start_review_search(self: std::sync::Arc<Self>, start: ipc::StartReviewSearch) -> Result<ipc::ReviewRun, Refusal> {
        Ok(ipc::ReviewRun {
            manifest_id: ManifestId::carried(ipc::SEARCH_RUN_SCOPE),
            number: 0,
            kind: ipc::ReviewRunKind::Search,
            name: start.words,
            head: String::new(),
            since: None,
            state: ipc::ReviewRunState::Queued,
            started_at: "2026-10-16T09:00:00Z".into(),
            finished_at: None,
            failed: None,
            result: None,
            cost_micros: None,
        })
    }

    async fn get_review_searches(&self) -> Result<ipc::ReviewRuns, Refusal> {
        Ok(ipc::ReviewRuns { runs: Vec::new() })
    }

    async fn forget_review_search(&self, _forget: ipc::ForgetReviewSearch) -> Result<ipc::ReviewRuns, Refusal> {
        Ok(ipc::ReviewRuns { runs: Vec::new() })
    }

    async fn find_walk_place(&self, _manifest_id: ManifestId, _number: u64) -> Result<ipc::WalkPlaceFound, Refusal> {
        Ok(ipc::WalkPlaceFound { area: String::new(), tried: Vec::new(), place: None })
    }

    async fn list_walk_places(&self) -> Result<ipc::RememberedPlaces, Refusal> {
        Ok(ipc::RememberedPlaces { places: Vec::new() })
    }

    async fn save_walk_place(&self, manifest_id: ManifestId, save: ipc::SaveWalkPlace) -> Result<ipc::RememberedPlace, Refusal> {
        Ok(ipc::RememberedPlace {
            id: "01place".into(),
            manifest_id,
            repository: "armada/armada".into(),
            area: save.area,
            place: save.place,
        })
    }

    async fn forget_walk_place(&self, _manifest_id: ManifestId, _id: String) -> Result<ipc::RememberedPlaces, Refusal> {
        Ok(ipc::RememberedPlaces { places: Vec::new() })
    }

    async fn list_pull_request_notes(&self, _manifest_id: ManifestId, _number: u32) -> Result<ipc::PullRequestNotes, Refusal> {
        Ok(ipc::PullRequestNotes { notes: Vec::new() })
    }

    async fn save_pull_request_note(
        &self,
        _manifest_id: ManifestId,
        number: u32,
        save: ipc::SavePullRequestNote,
    ) -> Result<ipc::PullRequestNote, Refusal> {
        Ok(ipc::PullRequestNote {
            id: save.id.unwrap_or_else(|| "01note".into()),
            repository: "armada/armada".into(),
            number,
            path: save.path.unwrap_or_default(),
            line: save.line.unwrap_or_default(),
            side: save.side.unwrap_or(ipc::NoteSide::Right),
            body: save.body,
            status: ipc::NoteStatus::Open,
            sent_to: None,
            sent_title: None,
            sent_at: None,
            created_at: "2026-10-27T09:00:00Z".into(),
        })
    }

    async fn remove_pull_request_note(
        &self,
        _manifest_id: ManifestId,
        _number: u32,
        _id: String,
    ) -> Result<ipc::PullRequestNotes, Refusal> {
        Ok(ipc::PullRequestNotes { notes: Vec::new() })
    }

    async fn send_pull_request_notes(
        &self,
        _manifest_id: ManifestId,
        _number: u32,
        _send: ipc::SendPullRequestNotes,
    ) -> Result<ipc::PullRequestNotes, Refusal> {
        Ok(ipc::PullRequestNotes { notes: Vec::new() })
    }

    async fn open_review_walk(
        self: std::sync::Arc<Self>,
        manifest_id: ManifestId,
        open: ipc::OpenReviewWalk,
    ) -> Result<ipc::ReviewWalk, Refusal> {
        Ok(ipc::ReviewWalk {
            id: "01walk".into(),
            manifest_id,
            number: open.number,
            state: ipc::ReviewWalkState::Ready,
            slot: None,
            address: open.place.address,
            api: open.place.api,
            failed: None,
        })
    }

    async fn close_review_walk(&self, manifest_id: ManifestId, id: String) -> Result<ipc::ReviewWalk, Refusal> {
        Ok(ipc::ReviewWalk {
            id,
            manifest_id,
            number: 0,
            state: ipc::ReviewWalkState::Closed,
            slot: None,
            address: String::new(),
            api: String::new(),
            failed: None,
        })
    }

    async fn mark_pull_request_seen(&self, _manifest_id: ManifestId, mark: ipc::MarkPullSeen) -> Result<ipc::PullSeen, Refusal> {
        Ok(ipc::PullSeen { head: mark.head, at: "2026-10-16T09:00:00Z".into() })
    }

    async fn ignore_pull_request(&self, _manifest_id: ManifestId, ignore: ipc::IgnorePull) -> Result<ipc::PullIgnored, Refusal> {
        Ok(ipc::PullIgnored { number: ignore.number, at: "2026-10-16T09:00:00Z".into() })
    }

    async fn unignore_pull_request(&self, _manifest_id: ManifestId, ignore: ipc::IgnorePull) -> Result<ipc::IgnorePull, Refusal> {
        Ok(ignore)
    }

    async fn mark_file_viewed(&self, _manifest_id: ManifestId, mark: ipc::MarkFileViewed) -> Result<ipc::PullViewedFile, Refusal> {
        Ok(ipc::PullViewedFile { path: mark.path, commit: mark.commit, viewed_at: "2026-10-16T09:00:00Z".into(), still: true })
    }

    async fn unmark_file_viewed(
        &self,
        _manifest_id: ManifestId,
        unmark: ipc::UnmarkFileViewed,
    ) -> Result<ipc::UnmarkFileViewed, Refusal> {
        Ok(unmark)
    }

    async fn get_pull_request_compare(
        &self,
        _manifest_id: ManifestId,
        _number: u64,
        of: ipc::PullRequestCompareOf,
    ) -> Result<ipc::PullRequestCompare, Refusal> {
        Ok(ipc::PullRequestCompare::BaseGone { since: of.since, head: of.head })
    }

    async fn list_review_layouts(&self) -> Result<ipc::ReviewLayouts, Refusal> {
        Ok(ipc::ReviewLayouts { layouts: Vec::new(), picked: ipc::DEFAULT_REVIEW_LAYOUT.into() })
    }

    async fn save_review_layout(&self, _save: ipc::SaveReviewLayout) -> Result<ipc::ReviewLayouts, Refusal> {
        self.list_review_layouts().await
    }

    async fn delete_review_layout(&self, _named: ipc::NamedReviewLayout) -> Result<ipc::ReviewLayouts, Refusal> {
        self.list_review_layouts().await
    }

    async fn pick_review_layout(&self, _named: ipc::NamedReviewLayout) -> Result<ipc::ReviewLayouts, Refusal> {
        self.list_review_layouts().await
    }

    async fn resolve_review_thread(
        &self,
        _manifest_id: ManifestId,
        resolve: ipc::ResolvePullThread,
    ) -> Result<ipc::PullThreadResolved, Refusal> {
        Ok(ipc::PullThreadResolved {
            thread: resolve.thread,
            resolved: resolve.resolved,
        })
    }
}
