//! Representative states of the connected Mac fixture for headless visual audits.

use super::*;

#[derive(Clone, Copy)]
pub(super) struct Screen {
    route: Route,
    sample: Sample,
}

#[derive(Clone, Copy)]
enum Sample {
    Workspace,
    Running,
    VoyageDockOpen,
    DebugSession,
    CleanupQueue,
    CheckFailed,
    ReviewReady,
    ReviewThread,
    ReviewRecorded,
    PlanBaseline,
    Theme(&'static str),
}

pub(super) fn screen(name: &str) -> Result<Screen, String> {
    use armada_mac_home::PageId;
    use Sample::*;
    use armada_mac_ui::workspace_page::Page;
    let (route, sample) = match name {
        "home" => (Route::Home, Workspace),
        "project-settings" => (Route::ProjectSettings, Workspace),
        "voyage-dock" => (Route::OfflineRecoveryVoyage, Workspace),
        "voyage-dock-open" => (Route::OfflineRecoveryVoyage, VoyageDockOpen),
        "voyages" => (Route::Voyages, Running),
        "voyages-gallery" => (Route::Voyages, Workspace),
        "inbox" => (Route::Inbox, ReviewReady),
        "triage-fixture" | "triage-fixture-narrow" => (Route::PullRequests, Workspace),
        "pr-422-fixture" => (Route::FixturePullRequest(422), Workspace),
        "pull-requests" => (Route::PullRequests, CheckFailed),
        "pull-request" => (Route::PullRequest, CheckFailed),
        "artifacts" => (Route::Artifacts, CheckFailed),
        "check-log" => (Route::CheckLog, ReviewReady),
        "files" => (Route::Files(None), Workspace),
        "file-preview" => (Route::Files(Some(PageId::OfflineRecovery)), Workspace),
        "skiffs" => (Route::Skiffs, Workspace),
        "standalone-skiff" => (Route::Skiff(SkiffKind::Standalone), Workspace),
        "linked-skiff" => (Route::Skiff(SkiffKind::CheckInvestigation), CheckFailed),
        "crew" => (Route::Crew, Running),
        "first-mate" => (Route::Post(Post::FirstMate), Running),
        "carpenter" => (Route::Post(Post::Carpenter), Running),
        "surveyor" => (Route::Post(Post::Surveyor), Running),
        "sittings" => (Route::Sittings, ReviewReady),
        "review-narrow" => (Route::Review, ReviewReady),
        "review-narrow-thread" => (Route::Review, ReviewThread),
        "review-ready" => (Route::Review, ReviewReady),
        "receipt" => (Route::Review, ReviewRecorded),
        "plan-baseline" => (Route::PlanBaseline, PlanBaseline),
        "debug-session" => (Route::Debug, DebugSession),
        "debug" | "debug-proof" => (Route::Debug, Workspace),
        "theme-nord" => (Route::Foundation(Page::AppSettings), Theme("catalogue:nord")),
        "theme-nord-light" => (Route::Foundation(Page::AppSettings), Theme("catalogue:nord-light")),
        "app-cleanup-queue" | "app-cleanup-queue-narrow" => (Route::AppCleanup, CleanupQueue),
        "app-cleanup" => (Route::AppCleanup, Workspace),
        "offline-recovery" => (Route::Page(PageId::OfflineRecovery), Workspace),
        _ => {
            let page = Page::ALL.into_iter().find(|page| page.id() == name)
                .ok_or_else(|| format!("unknown audit screen {name}"))?;
            (Route::Foundation(page), Workspace)
        }
    };
    Ok(Screen { route, sample })
}

impl Screen {
    pub(super) fn prepare(self, view: &mut Onboarding, window: &mut Window, cx: &mut Context<Onboarding>) {
        view.open_home(window, cx);
        view.update_status = preview_update::Status::fixture();
        view.refresh_update_entry(cx);
        if let Sample::Theme(id) = self.sample {
            view.select_preview_theme(Some(id), cx);
        } else if matches!(self.sample, Sample::VoyageDockOpen) {
            view.voyage_dock.open_fixture_reference();
        } else if matches!(self.sample, Sample::CleanupQueue) {
            view.reports = reporting::audit_reports(cx);
        } else if !matches!(self.sample, Sample::Workspace | Sample::DebugSession) {
            view.begin_kickoff(window, cx);
            view.answer_kickoff("kickoff.selected_repo", cx);
            view.answer_kickoff("kickoff.three_rounds", cx);
            view.answer_kickoff("kickoff.hold", cx);
            view.start_voyage(window, cx);
            view.crew_run = None;
            if matches!(self.sample, Sample::PlanBaseline) {
                view.propose_plan_change(cx);
            }
            if let Some(voyage) = &mut view.voyage {
                if matches!(self.sample, Sample::CheckFailed | Sample::ReviewReady | Sample::ReviewThread | Sample::ReviewRecorded) {
                    voyage.completed_steps = CREW_STEPS.len();
                    voyage.staging_confirmed = true;
                }
                if matches!(self.sample, Sample::ReviewReady | Sample::ReviewThread | Sample::ReviewRecorded) {
                    voyage.review_check_passed = true;
                }
                if matches!(self.sample, Sample::ReviewRecorded) {
                    voyage.decision = Some("onboarding.approved");
                }
            }
        }
        if matches!(self.sample, Sample::ReviewThread) {
            view.sitting_discussion_visible = true;
        }
        if let Route::Skiff(kind) = self.route {
            view.open_skiff(kind, window, cx);
        } else {
            view.go(self.route, window, cx);
            if matches!(self.sample, Sample::DebugSession) {
                view.open_fixture_session("workspace_pages.offline_recovery", view.session_row_focus[0].clone(), window, cx);
            }
        }
    }
}
