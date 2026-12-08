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
    CheckFailed,
    ReviewReady,
    ReviewRecorded,
    PlanBaseline,
}

pub(super) fn screen(name: &str) -> Result<Screen, String> {
    use armada_mac_home::PageId;
    use Sample::*;
    let (route, sample) = match name {
        "home" => (Route::Home, Workspace),
        "project-settings" => (Route::ProjectSettings, Workspace),
        "voyages" => (Route::Voyages, Running),
        "inbox" => (Route::Inbox, ReviewReady),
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
        "receipt" => (Route::Review, ReviewRecorded),
        "plan-baseline" => (Route::PlanBaseline, PlanBaseline),
        "debug" => (Route::Debug, Workspace),
        "app-cleanup" => (Route::AppCleanup, Workspace),
        "offline-recovery" => (Route::Page(PageId::OfflineRecovery), Workspace),
        _ => return Err(format!("unknown audit screen {name}")),
    };
    Ok(Screen { route, sample })
}

impl Screen {
    pub(super) fn prepare(self, view: &mut Onboarding, window: &mut Window, cx: &mut Context<Onboarding>) {
        view.open_home(window, cx);
        view.update_status = preview_update::Status::fixture();
        view.refresh_update_entry(cx);
        if !matches!(self.sample, Sample::Workspace) {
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
                if matches!(self.sample, Sample::CheckFailed | Sample::ReviewReady | Sample::ReviewRecorded) {
                    voyage.completed_steps = CREW_STEPS.len();
                    voyage.staging_confirmed = true;
                }
                if matches!(self.sample, Sample::ReviewReady | Sample::ReviewRecorded) {
                    voyage.review_check_passed = true;
                }
                if matches!(self.sample, Sample::ReviewRecorded) {
                    voyage.decision = Some("onboarding.approved");
                }
            }
        }
        if let Route::Skiff(kind) = self.route {
            view.open_skiff(kind, window, cx);
        } else {
            view.go(self.route, window, cx);
        }
    }
}
