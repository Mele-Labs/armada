//! Native first-run fixture. Draft fields belong to the window, across route changes.

mod boot;
mod command_palette;
mod project_documents;
mod pull_request_fixtures;
mod voyage_dock;
mod discovery;
mod deployment_watches;
mod events;
mod setup_layout;
mod visual_probe;
mod audit_capture;
mod workspace_overview;
mod inbox;
mod foundation_pages;
mod preview_theme;
mod repositories;
mod kickoff;
mod plan_change;
mod sitting_review;
mod reporting;
mod skiffs;

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use gpui::{div, img, MouseButton, prelude::*, AnyElement, App, Context, Div, Entity, Focusable, FocusHandle, Image,
    ImageFormat, Role, ScrollHandle, Task, TitlebarOptions, Window, WindowOptions};
use gpui_component::{button::{Button, ButtonCustomVariant, ButtonVariants}, input::{Input, InputState, TextareaState}, Disableable};

use crate::{labels::{label_root, labelled}, look::home_fixture_tokens as tokens, navigation::{self, History}, preview_update, words};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Route {
    Repositories,
    Discovery,
    SetupSitting,
    FirstVoyage,
    ProjectSettings,
    Foundation(armada_mac_ui::workspace_page::Page),
    Home,
    Voyages,
    Inbox,
    PullRequests,
    PullRequest,
    FixturePullRequest(u16),
    Artifacts,
    CheckLog,
    Files(Option<armada_mac_home::PageId>),
    Skiffs,
    Skiff(SkiffKind),
    Crew,
    Post(Post),
    Sittings,
    Compose,
    Voyage,
    OfflineRecoveryVoyage,
    RecoveryPolicySitting,
    RecoveryReplayLog,
    SampleVoyage(workspace_overview::SampleVoyage),
    PlanChange,
    PlanBaseline,
    PlanEvidence,
    Review,
    Updates,
    Debug,
    AppCleanup,
    Page(armada_mac_home::PageId),
    LocalPage(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Post {
    FirstMate,
    Carpenter,
    Surveyor,
    Navigator,
    Bosun,
    Lookout,
}

const CREW_ROSTER: [Post; 6] = [Post::FirstMate, Post::Navigator, Post::Bosun, Post::Carpenter, Post::Lookout, Post::Surveyor];
const CREW_STEPS: [Post; 3] = [Post::FirstMate, Post::Carpenter, Post::Surveyor];

impl Post {
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::FirstMate => ("onboarding.first_mate", "onboarding.crew_plan"),
            Self::Carpenter => ("onboarding.carpenter", "onboarding.crew_build"),
            Self::Surveyor => ("onboarding.surveyor", "onboarding.crew_review"),
            Self::Navigator => ("crew.navigator", "crew.navigator_brief"),
            Self::Bosun => ("crew.bosun", "crew.bosun_brief"),
            Self::Lookout => ("crew.lookout", "crew.lookout_brief"),
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum SkiffKind {
    Standalone,
    CheckInvestigation,
}

struct Skiff {
    draft: Entity<InputState>,
    requests: Vec<String>,
    ended: bool,
}

impl SkiffKind {
    fn title(self) -> &'static str {
        match self {
            Self::Standalone => "skiffs.standalone",
            Self::CheckInvestigation => "skiffs.investigation",
        }
    }
}

pub(crate) struct Onboarding {
    route: History<Route>,
    palette: Option<command_palette::Palette>,
    project_documents: project_documents::Documents,
    triage: pull_request_fixtures::Triage,
    deployment_watches: deployment_watches::Panel,
    session_row_focus: [FocusHandle; 4],
    voyage_dock: voyage_dock::Dock,
    scrolls: BTreeMap<Route, ScrollHandle>,
    project: Entity<InputState>,
    artifact_query: Entity<InputState>,
    file_query: Entity<InputState>,
    pull_request_query: Entity<InputState>,
    repo: usize,
    repositories: Vec<repositories::Repository>,
    repository_editor: Option<repositories::RepositoryEditor>,
    repository_add_open: bool,
    repository_examples: bool,
    kickoff_request: Entity<TextareaState>,
    kickoff_reply: Entity<InputState>,
    kickoff_thread_scroll: ScrollHandle,
    kickoff_plan: Option<kickoff::Plan>,
    kickoff_excluded: std::collections::BTreeSet<String>,
    kickoff_context: Vec<std::path::PathBuf>,
    kickoff_transition: Option<Task<()>>,
    repository_remove: Option<usize>,
    repository_undo: Option<repositories::RemovedRepository>,
    furthest_setup_step: usize,
    setup_rail_width: Option<gpui::Pixels>,
    setup_footer: armada_mac_home::rail_footer::State,
    setup_rail_focus: FocusHandle,
    setup_rail_drag: Option<armada_mac_ui::rail::Resize>,
    checklist: [bool; 5],
    discovery_phase: Option<usize>,
    discovery_task: Option<Task<()>>,
    discovery_motion_sample: Option<Duration>,
    discovery_stale: bool,
    rollout: bool,
    credential_ready: bool,
    credential_input: Entity<InputState>,
    policy_confirmed: bool,
    home: Option<Entity<armada_mac_home::HomeFixture>>,
    workspace_entered: bool,
    skiffs: BTreeMap<SkiffKind, Skiff>,
    _home_routes: Option<gpui::Subscription>,
    voyage: Option<Voyage>,
    recovery_policy: Option<&'static str>,
    inbox_selection: usize,
    inbox_unread: [bool; 4],
    voyage_gallery: bool,
    voyage_illustrations: BTreeMap<&'static str, std::path::PathBuf>,
    foundation_pages: foundation_pages::Pages,
    preview_theme: Option<String>,
    crew_run: Option<Task<()>>,
    sitting_question: Entity<InputState>,
    sitting_discussion_visible: bool,
    fixture_check: Option<Task<()>>,
    boot_frame: Option<usize>,
    boot_art: boot::Art,
    crew: [Arc<Image>; 6],
    crew_initialized: bool,
    post_enabled: [bool; 6],
    post_assignments: BTreeMap<Post, Vec<Route>>,
    assigning_post: Option<Post>,
    assign_trigger_focus: FocusHandle,
    assign_choice_focus: [FocusHandle; 6],
    post_names: BTreeMap<Post, String>,
    renaming_post: Option<(Post, Entity<InputState>)>,
    focus: FocusHandle,
    look: tokens::Tokens,
    install: Option<preview_update::Install>,
    update_status: preview_update::Status,
    update_channel: preview_update::Channel,
    events: smol::channel::Sender<events::Event>,
    toast: events::Toast,
    report_menu_focus: FocusHandle,
    report_menu: Option<(gpui::Point<gpui::Pixels>, Option<reporting::Target>, Option<FocusHandle>)>,
    report: Option<reporting::ReportDraft>,
    reports: Vec<reporting::ReportReceipt>,
    report_query: Entity<InputState>,
    report_filter: Option<reporting::ReportStatus>,
    report_detail: Option<reporting::ReportDetail>,
    update_error: Option<String>,
}

struct Voyage {
    title: String,
    repo: String,
    approved_plan: Option<kickoff::Plan>,
    change: Option<plan_change::Change>,
    staging_confirmed: bool,
    completed_steps: usize,
    stopped: bool,
    decision: Option<&'static str>,
    hold_selected: bool,
    sitting_questions: Vec<String>,
    inbox_read: bool,
    review_check_passed: bool,
    skiff_shared: bool,
}

impl Voyage {
    fn disabled_assignment(&self, enabled: &[bool]) -> Option<Post> {
        CREW_STEPS.get(self.completed_steps).copied()
            .filter(|post| !self.stopped && !enabled[post.index()])
    }

    fn work_status(&self, enabled: &[bool]) -> (&'static str, &'static str) {
        if self.stopped { return ("repos.work_stopped", "on-surface-variant"); }
        if self.disabled_assignment(enabled).is_some() { return ("kickoff.post_paused", "warning"); }
        if let Some(decision) = self.decision {
            return (decision, if decision == "onboarding.held" { "warning" } else { "success" });
        }
        if self.sitting_ready() { return ("onboarding.sitting_ready", "warning"); }
        if self.crew_finished() { return ("pull_requests.failed", "error"); }
        if self.completed_steps == Post::Surveyor.index() {
            if self.change_holds_uat() { return ("plan_change.held", "warning"); }
            if self.uat_held() { return ("kickoff.held", "warning"); }
        }
        if self.completed_steps == Post::Carpenter.index() { return ("kickoff.running_step_two", "secondary"); }
        ("onboarding.working", "secondary")
    }

    fn crew_finished(&self) -> bool {
        self.completed_steps == CREW_STEPS.len()
    }

    fn uat_held(&self) -> bool {
        !self.staging_confirmed && self.approved_plan.as_ref().is_some_and(|plan| plan.environment == kickoff::Environment::Hold)
    }

    fn uat_skipped(&self) -> bool {
        self.approved_plan.as_ref().is_some_and(|plan| plan.environment == kickoff::Environment::Skip)
    }

    fn change_holds_uat(&self) -> bool {
        self.change.as_ref().is_some_and(plan_change::Change::holds_uat)
    }

    fn can_propose_change(&self) -> bool {
        !self.stopped && !self.review_check_passed && self.approved_plan.is_some() && self.change.is_none()
    }

    fn sitting_ready(&self) -> bool {
        !self.stopped && self.crew_finished() && self.review_check_passed
    }
}

impl Onboarding {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let sitting_question = cx.new(|cx| InputState::new(window, cx).placeholder(words::get("sitting_review.reply_hint")));
        let kickoff_request = cx.new(|cx| {
            let mut input = TextareaState::new(window, cx).placeholder(words::get("kickoff.placeholder"));
            input.set_value(words::get("onboarding.request_example"), window, cx);
            input
        });
        cx.observe(&kickoff_request, |_, _, cx| cx.notify()).detach();
        let project = cx.new(|cx| InputState::new(window, cx).default_value("Shop"));
        let credential_input = cx.new(|cx| InputState::new(window, cx).masked(true).placeholder("DATABASE_URL"));
        cx.observe(&credential_input, |_, _, cx| cx.notify()).detach();
        cx.observe(&project, |_, _, cx| cx.notify()).detach();
        let report_query = cx.new(|cx| InputState::new(window, cx).placeholder(words::get("report.search")));
        cx.observe(&report_query, |_, _, cx| cx.notify()).detach();
        let artifact_query = cx.new(|cx| InputState::new(window, cx));
        cx.observe(&artifact_query, |_, _, cx| cx.notify()).detach();
        let file_query = cx.new(|cx| InputState::new(window, cx));
        cx.observe(&file_query, |_, _, cx| cx.notify()).detach();
        let pull_request_query = cx.new(|cx| InputState::new(window, cx).placeholder(words::get("pr_fixture.search_hint")));
        cx.observe(&pull_request_query, |_, _, cx| cx.notify()).detach();
        let focus = cx.focus_handle();
        project.read(cx).focus_handle(cx).focus(window, cx);
        let crew = [
            include_bytes!("../design/fixtures/home/first-mate.png").as_slice(),
            include_bytes!("../design/fixtures/home/carpenter.png").as_slice(),
            include_bytes!("../design/fixtures/home/surveyor.png").as_slice(),
            include_bytes!("../design/fixtures/home/navigator.png").as_slice(),
            include_bytes!("../design/fixtures/home/bosun.png").as_slice(),
            include_bytes!("../design/fixtures/home/lookout.png").as_slice(),
        ].map(|bytes| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec())));
        let (events, receiver) = smol::channel::unbounded();
        let install = preview_update::Install::current();
        let update_channel = install.as_ref().map(preview_update::Install::channel).unwrap_or_default();
        let look = tokens::Tokens::load();
        let mut view = Self {
            deployment_watches: deployment_watches::Panel::configured(),
            session_row_focus: std::array::from_fn(|_| cx.focus_handle()),
            palette: None, project_documents: project_documents::Documents::default(), triage: pull_request_fixtures::Triage::default(), voyage_dock: voyage_dock::Dock::default(), route: History::new(Route::Repositories), scrolls: BTreeMap::new(), project, artifact_query, file_query, pull_request_query, focus, repo: 0,
            repositories: repositories::Repository::fixtures(), repository_editor: None,
            kickoff_request,
            kickoff_reply: cx.new(|cx| InputState::new(window, cx).placeholder(words::get("kickoff.reply_placeholder"))),
            kickoff_thread_scroll: ScrollHandle::new(), kickoff_plan: None, kickoff_excluded: Default::default(), kickoff_context: Vec::new(), kickoff_transition: None,
            repository_add_open: false, repository_examples: true, repository_remove: None, repository_undo: None,
            furthest_setup_step: 0, setup_rail_width: None, setup_footer: armada_mac_home::rail_footer::State::new(cx), setup_rail_focus: cx.focus_handle(), setup_rail_drag: None, checklist: [true; 5], discovery_phase: None, discovery_task: None, discovery_motion_sample: None, discovery_stale: false, rollout: true, credential_ready: false, credential_input, policy_confirmed: false, home: None, workspace_entered: false, skiffs: BTreeMap::new(), _home_routes: None, voyage: None, recovery_policy: None, inbox_selection: 0, inbox_unread: [true, true, true, false], voyage_gallery: true, voyage_illustrations: BTreeMap::new(), foundation_pages: foundation_pages::Pages::load(), preview_theme: None, crew_initialized: true, post_enabled: [true; 6], post_assignments: BTreeMap::new(), assigning_post: None, assign_trigger_focus: cx.focus_handle(), assign_choice_focus: std::array::from_fn(|_| cx.focus_handle()), post_names: BTreeMap::new(), renaming_post: None, crew_run: None, sitting_question, sitting_discussion_visible: false, fixture_check: None,
            boot_frame: None, boot_art: boot::Art::load(&look), crew, look,
            install, update_channel, events, toast: events::Toast::default(),
            report_menu_focus: cx.focus_handle(), report_menu: None, report: None, reports: Vec::new(), report_query, report_filter: None, report_detail: None,
            update_status: preview_update::Status::default(), update_error: None,
        };
        view.receive_events(receiver, cx);
        view.prepare_home(window, cx);
        if let Some(home) = &view.home {
            home.update(cx, |home, cx| home.set_flow_navigation(true, true, cx));
        }
        view
    }

    fn watch_updates(&mut self, cx: &mut Context<Self>) {
        let Some(install) = self.install.clone() else { return };
        let _ = self.events.try_send(events::Event::UpdateStatus(install.status()));
        cx.spawn(async move |view, cx| {
            cx.background_executor().spawn({
                let install = install.clone();
                async move { install.record_pair_support() }
            }).await;
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let status = install.status();
                if view.update(cx, |this, _| {
                    if this.update_status != status {
                        let _ = this.events.try_send(events::Event::UpdateStatus(status));
                    }
                }).is_err() {
                    break;
                }
            }
        }).detach();
    }

    pub(crate) fn check_updates(&mut self, cx: &mut Context<Self>) {
        let Some(install) = self.install.clone() else { return };
        let updates = self.events.clone();
        cx.background_executor().spawn(async move {
            let _ = updates.send(events::Event::UpdateStatus(install.status())).await;
        }).detach();
    }

    pub(crate) fn select_update_channel(&mut self, channel: preview_update::Channel, cx: &mut Context<Self>) {
        self.update_error = None;
        if let Some(install) = &self.install {
            if let Err(error) = install.store_channel(channel) {
                self.update_error = Some(error.to_string());
                cx.notify();
                return;
            }
        }
        self.update_channel = channel;
        self.refresh_update_entry(cx);
        cx.notify();
    }

    fn refresh_update_entry(&self, cx: &mut Context<Self>) {
        let available = self.update_status.available(self.update_channel);
        if let Some(home) = &self.home {
            home.update(cx, |home, cx| home.set_update_entry(Some(available), self.update_status.includes_fleet(self.update_channel), cx));
        }
    }

    fn apply_rail_update(&mut self, cx: &mut Context<Self>) {
        if let Some(install) = self.install.as_ref().filter(|_| self.update_status.available(self.update_channel)) {
            self.apply_preview_update(install.request_update(), cx);
        }
    }

    pub(crate) fn apply_preview_update(&mut self, requested: std::io::Result<()>, cx: &mut Context<Self>) {
        match requested {
            Ok(()) => cx.quit(),
            Err(why) => {
                self.update_error = Some(why.to_string());
                cx.notify();
            }
        }
    }

    fn card(&self) -> Div {
        crate::chartroom::card(&self.look, self.look.color("surface-container"))
    }

    fn source_link(
        &self, id: &'static str, title: String, cx: &mut Context<Self>,
        open: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let button = Button::new(id).ghost().label(title.clone())
            .text_color(self.look.color("primary"))
            .when(id == "setup.project_settings", |button| button.label("").accessibility_label(title.clone())
                .h(self.look.length("setup-label-line")).child(div().font_family("Fragment Mono")
                    .text_size(self.look.length("label-text")).text_color(self.look.color("secondary")).child(title.clone())))
            .on_click(cx.listener(move |this, _, window, cx| open(this, window, cx)));
        labelled(div().id(format!("{id}.source")).child(button), Role::Button, title).into_any_element()
    }

    fn action(
        &self, id: &'static str, enabled: bool, primary: bool, cx: &mut Context<Self>,
        press: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let label: gpui::SharedString = self.post_names.iter()
            .find(|(post, _)| post.words().0 == id)
            .map_or_else(|| words::get(id).into(), |(_, name)| name.clone().into());
        self.named_action(id, label, enabled, primary, cx, press)
    }

    fn named_action(
        &self, id: &'static str, label: gpui::SharedString, enabled: bool, primary: bool, cx: &mut Context<Self>,
        press: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let mut button = Button::new(id).label(label.clone()).disabled(!enabled);
        if id == "crew.assign" { button = button.track_focus(&self.assign_trigger_focus); }
        let look = &self.look;
        let fill = match id {
            "repos.add_repository" => Some(("primary-container", "on-primary-container")),
            "setup.simulate_ci" => Some(("warning-container", "on-warning-container")),
            "setup.open_sitting_link" => Some(("surface", "warning")),
            _ if primary => Some(("primary", "on-primary")),
            _ => None,
        };
        if let Some((background, foreground)) = fill {
            button = button.custom(ButtonCustomVariant::new(cx).color(look.color(background))
                .foreground(look.color(foreground)).hover(look.color(if primary { "primary-hover" } else { background }))
                .active(look.color(if primary { "primary-pressed" } else { background })));
            if enabled {
                button = button.bg(look.color(background));
            }
        }
        if id == "repos.add_repository" {
            button = button.border(look.length("hairline")).border_color(look.color("primary").opacity(0.4));
        }
        if matches!(id, "onboarding.start" | "onboarding.start_voyage") {
            button = button.h(look.length("setup-start-height"));
        }
        if matches!(id, "repos.edit" | "repos.remove") {
            button = button.h(look.length("repo-action-height")).px(look.length("repo-action-inset")).text_size(look.length("label-text"))
                .bg(look.color("surface-container"));
        }
        if let Some((icon, after)) = match id {
            "repos.add_repository" | "onboarding.new_voyage" => Some(("plus", false)),
            "onboarding.start_voyage" => Some(("sailboat", false)),
            "pr_fixture.run_review" => Some(("play", false)),
            "pr_fixture.request_changes" => Some(("pencil", false)),
            "pr_fixture.approve_pr" => Some(("circle-check", false)),
            "pr_fixture.merge_ready" => Some(("git-merge", false)),
            "setup.read_again" | "pr_fixture.sync" | "pr_fixture.synced" => Some(("refresh-cw", false)),
            "onboarding.start" | "onboarding.open_setup" => Some(("arrow-right", true)),
            _ => None,
        } {
            // The shared button owns focus, activation, and the accessible label.
            let glyph = gpui::svg().path(crate::assets::icon_path(icon)).size(look.length("action-icon-size"))
                .text_color(look.color(fill.map_or("secondary", |(_, foreground)| foreground)));
            let content = div().flex().items_center().gap(look.length("action-icon-gap"));
            let content = if after { content.child(label.clone()).child(glyph) } else { content.child(glyph).child(label.clone()) };
            button = button.label("").accessibility_label(label.clone()).child(content);
        }
        let button = button.on_click(cx.listener(move |this, _, window, cx| press(this, window, cx)));
        let inspecting = self.report_menu.as_ref().and_then(|(_, target, _)| target.as_ref())
            .is_some_and(|target| target.part == id);
        let report_label = label.clone();
        labelled(div().id(id).self_start().relative()
            .child(armada_mac_ui::interaction::hover_feedback(&self.look, id, enabled, button))
            .when(inspecting, |part| part.child(div().absolute().inset_0()
                .border(self.look.length("focus-width")).rounded(self.look.length("item-radius"))
                .border_color(self.look.color("primary"))))
            .on_mouse_down(MouseButton::Right, cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                this.show_part_report_menu(event.position, Some(reporting::Target {
                    part: id.to_owned(), label: report_label.to_string(),
                }), window, cx);
                cx.stop_propagation();
            })), Role::Button, label).into_any_element()
    }

    fn prepare_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.home.is_none() {
            let layout = self.install.as_ref().and_then(|_| crate::fleet::support_dir())
                .map(|dir| dir.join("armada-mac/home-layout.json"));
            let home = match crate::home_fixture::with_layout(cx, layout) {
                Ok(home) => home,
                Err(why) => {
                    crate::log::warn("the workspace Home did not open", [("why", why.into())]);
                    return;
                }
            };
            self._home_routes = Some(cx.subscribe_in(&home, window, |this, _, destination: &armada_mac_home::Destination, window, cx| {
                let route = match destination {
                    armada_mac_home::Destination::CreatePage => {
                        this.create_document(window, cx);
                        return;
                    }
                    armada_mac_home::Destination::Find => {
                        this.toggle_palette(window, cx);
                        return;
                    }
                    armada_mac_home::Destination::Home => Route::Home,
                    armada_mac_home::Destination::Voyages => Route::Voyages,
                    armada_mac_home::Destination::Inbox => Route::Inbox,
                    armada_mac_home::Destination::PullRequests => Route::PullRequests,
                    armada_mac_home::Destination::Artifacts => Route::Artifacts,
                    armada_mac_home::Destination::Files => Route::Files(None),
                    armada_mac_home::Destination::Skiffs => Route::Skiffs,
                    armada_mac_home::Destination::Crew => Route::Crew,
                    armada_mac_home::Destination::Sitting => Route::Sittings,
                    armada_mac_home::Destination::Updates => Route::Updates,
                    armada_mac_home::Destination::Settings => Route::ProjectSettings,
                    armada_mac_home::Destination::Foundation(page) => Route::Foundation(*page),
                    armada_mac_home::Destination::Debug => Route::Debug,
                    armada_mac_home::Destination::ApplyUpdate => {
                        this.apply_rail_update(cx);
                        return;
                    }
                    armada_mac_home::Destination::Report => {
                        let target = this.home.as_ref().and_then(|home| home.read(cx).report_target())
                            .map(|(part, label)| reporting::Target { part, label });
                        this.open_report(target, window, cx);
                        return;
                    }
                    armada_mac_home::Destination::Page(page) => Route::Page(*page),
                };
                this.go(route, window, cx);
            }));
            if let Some(width) = self.setup_rail_width {
                let viewport = window.viewport_size().width;
                home.update(cx, |view, cx| view.set_rail_width(width, viewport, cx));
            }
            self.home = Some(home);
        }
        if let Some(home) = &self.home {
            let name = self.project.read(cx).value().trim().to_owned();
            home.update(cx, |view, cx| view.attach_workspace(&name, cx));
        }
        self.refresh_update_entry(cx);
    }

    fn open_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.prepare_home(window, cx);
        self.workspace_entered = self.home.is_some();
        self.go(Route::Home, window, cx);
    }

    fn focus_route(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(home) = &self.home {
            use armada_mac_home::Destination;
            let setup = self.setup_step().is_some();
            let compact = setup || *self.route.current() == Route::Compose;
            let project = self.project.read(cx).value();
            home.update(cx, |view, cx| {
                view.set_flow_navigation(setup, compact, cx);
                view.attach_workspace(project.trim(), cx);
            });
            let destination = match *self.route.current() {
                Route::Home => Some(Destination::Home),
                Route::Voyages | Route::Compose | Route::Voyage | Route::OfflineRecoveryVoyage | Route::SampleVoyage(_) | Route::PlanChange | Route::PlanBaseline | Route::PlanEvidence => Some(Destination::Voyages),
                Route::Sittings | Route::Review | Route::RecoveryPolicySitting => Some(Destination::Sitting),
                Route::Inbox => Some(Destination::Inbox),
                Route::PullRequests | Route::PullRequest | Route::FixturePullRequest(_) => Some(Destination::PullRequests),
                Route::Artifacts | Route::CheckLog | Route::RecoveryReplayLog => Some(Destination::Artifacts),
                Route::Files(_) => Some(Destination::Files),
                Route::Skiffs | Route::Skiff(_) => Some(Destination::Skiffs),
                Route::Crew | Route::Post(_) => Some(Destination::Crew),
                Route::Updates => Some(Destination::Updates),
                Route::Debug | Route::AppCleanup => Some(Destination::Debug),
                Route::ProjectSettings => Some(Destination::Settings),
                Route::Foundation(page) => Some(Destination::Foundation(page)),
                Route::Page(page) => Some(Destination::Page(page)),
                _ => None,
            };
            if let Some(destination) = destination {
                home.update(cx, |view, cx| view.set_workspace_destination(destination, cx));
                if destination == Destination::Home {
                    home.read(cx).focus.clone().focus(window, cx);
                    return;
                }
            }
        }
        self.focus.focus(window, cx);
    }

    fn open_workspace_settings(&mut self, _: &navigation::OpenAppSettings, window: &mut Window, cx: &mut Context<Self>) {
        if self.report.is_none() && self.palette.is_none() {
            self.go(Route::Foundation(armada_mac_ui::workspace_page::Page::AppSettings), window, cx);
        }
    }

    fn go(&mut self, route: Route, window: &mut Window, cx: &mut Context<Self>) {
        self.report_menu = None;
        if self.route.open(route) {
            self.assigning_post = None;
            self.renaming_post = None;
            self.foundation_pages.close_controls();
            if let Some(step) = self.setup_step() {
                self.furthest_setup_step = self.furthest_setup_step.max(step);
            }
            self.focus_route(window, cx);
            cx.notify();
        }
    }

    fn forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.report.is_some() || self.palette.is_some() {
            return;
        }
        if self.route.forward() {
            self.foundation_pages.close_controls();
            self.focus_route(window, cx);
            cx.notify();
        }
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.report.is_some() || self.palette.is_some() {
            return;
        }
        if self.route.back() {
            self.foundation_pages.close_controls();
            self.focus_route(window, cx);
            cx.notify();
        }
    }

    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.project.read(cx).value().trim().is_empty() || self.repositories.is_empty() {
            return;
        }
        if self.checklist[4] && !self.crew_initialized {
            self.post_enabled.fill(true);
            self.crew_initialized = true;
        }
        self.go(Route::Discovery, window, cx);
        self.scan_repositories(window, cx);
    }

    fn has_setup_landing_policy(&self) -> bool {
        self.checklist[2] && self.repositories.iter().any(|repo| repo.sample.is_some())
    }

    fn setup_decisions_ready(&self) -> bool {
        !self.has_setup_landing_policy() || self.policy_confirmed
    }

    fn setup_sitting(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let has_sample_api = self.repositories.iter().any(|repo| repo.sample == Some("shop-api"));
        let needs_credential = self.checklist[0] && has_sample_api;
        let wide = window.viewport_size().width >= self.look.length("setup-repo-breakpoint");
        let decision_card = || self.card().min_w_0().when(wide, |card| card.flex_1());
        let landing_rule = if has_sample_api { "setup.land_sample_api" } else { "setup.land_main" };
        let look = &self.look;
        let heading = |title, status, tone, fill| div().flex().flex_wrap().items_center().justify_between().gap(look.length("item-gap"))
            .child(div().font_family("Voyage Label").font_weight(look.weight("title-weight")).child(words::get(title)))
            .child(div().px(look.length("item-gap")).rounded(look.length("pill-radius"))
                .font_family("Fragment Mono").text_size(look.length("label-text"))
                .bg(look.color(fill)).text_color(look.color(tone)).child(words::get(status)));
        let mono = || div().font_family("Fragment Mono").text_size(look.length("label-text"))
            .line_height(look.length("date-line")).text_color(look.color("on-surface-variant"));
        div().flex().flex_col().gap(look.length("panel-gap"))
            .child(div().flex().when(!wide, |row| row.flex_col()).gap(look.length("panel-gap"))
                .when(needs_credential, |row| {
                    let card = decision_card();
                    if self.credential_ready {
                        return row.child(card.border_color(look.color("success").opacity(0.45))
                            .child(heading("setup.database_checks", "setup.verified", "success", "surface-container"))
                            .child(words::get("setup.sample_checks_passed")));
                    }
                    row.child(card.border_color(look.color("warning").opacity(0.45))
                        .child(heading("setup.credential_title", "setup.for_testing", "warning", "warning-container"))
                        .child(div().text_color(look.color("on-surface-variant")).child(words::get("onboarding.credential_fixture")))
                        .child(labelled(div().id("setup.database-url").child(Input::new(&self.credential_input)),
                            Role::TextInput, "DATABASE_URL"))
                        .child(self.action("setup.save_credential", !self.credential_input.read(cx).value().trim().is_empty(), true, cx, |this, window, cx| {
                            this.credential_input.update(cx, |input, cx| input.set_value("", window, cx));
                            this.credential_ready = true;
                            cx.notify();
                        })))
                })
                .when(self.has_setup_landing_policy(), |row| row.child(decision_card().border_color(look.color(if self.policy_confirmed { "success" } else { "warning" }).opacity(0.45))
                    .child(if self.policy_confirmed {
                        heading("setup.landing_summary", "setup.confirmed", "success", "success-container")
                    } else {
                        heading("setup.uat_title", "setup.confirm", "warning", "warning-container")
                    })
                    .child(div().flex().flex_col().gap(look.length("caption-gap"))
                        .children([
                            ("setup.proposed_uat", "setup.uat_environment"),
                            ("setup.deploy_path", "setup.staging_deploy"),
                            ("setup.after_signoff", landing_rule),
                        ].into_iter().map(|(label, value)| mono().flex().flex_wrap().gap(look.length("caption-gap"))
                            .child(words::get(label)).child(div().text_color(look.color("on-surface"))
                                .font_weight(look.weight("title-weight")).child(words::get(value))))))
                    .child(self.action("setup.confirm_landing", !self.policy_confirmed, false, cx, |this, _, cx| {
                        this.policy_confirmed = true;
                        cx.notify();
                    })))))
            .when(self.discovery_stale, |page| page.child(self.card()
                .child(words::get("setup.stale_ci"))
                .child(self.action("setup.read_again", true, false, cx, |this, window, cx| {
                    this.go(Route::Discovery, window, cx);
                    this.scan_repositories(window, cx);
                }))))
            .child(self.card().flex_row().flex_wrap().items_center().justify_between()
                .p(look.length("item-gap"))
                .when(self.checklist[..4].iter().all(|selected| *selected) && self.repositories.iter().any(|repo| repo.sample == Some("shop-web")), |card|
                    card.child(mono().min_w_0().max_w_full().text_color(look.color("success")).child(words::get("setup.found_verified"))))
                .when(!self.has_setup_landing_policy(), |card| card.child(mono().child(words::get("setup.no_landing_evidence"))))
                .child(self.action("setup.project_settings", true, false, cx, |this, window, cx| {
                    this.go(Route::ProjectSettings, window, cx);
                })))
            .child(div().flex().justify_between()
                .child(self.action("onboarding.back", true, false, cx, |this, window, cx| this.go(Route::Discovery, window, cx)))
                .child(self.action("setup.continue_voyage", self.setup_decisions_ready(), true, cx,
                    |this, window, cx| this.go(Route::FirstVoyage, window, cx))))
    }

    fn review_status(&self, voyage: &Voyage) -> (&'static str, &'static str) {
        match (voyage.crew_finished(), voyage.review_check_passed) {
            (false, _) => ("pull_requests.pending", "on-surface-variant"),
            (true, false) => ("pull_requests.failed", "error"),
            (true, true) => ("pull_requests.passed", "success"),
        }
    }

    fn pull_requests(&self, cx: &mut Context<Self>) -> Div {
        self.fixture_pull_requests(cx)
    }

    fn connected_pull_request_card(&self, cx: &mut Context<Self>) -> Option<Div> {
        let voyage = self.voyage.as_ref()?;
        let look = &self.look;
        let (status, tone) = self.review_status(voyage);
        Some(self.card()
            .child(div().flex().items_center().justify_between().gap(look.length("item-gap"))
                .child(div().font_family("Voyage Label").font_weight(look.weight("title-weight"))
                    .child(words::get("pull_requests.voyage_stack")))
                .child(div().font_family("Fragment Mono").text_size(look.length("label-text"))
                    .text_color(look.color("on-surface-variant")).child(voyage.repo.clone())))
            .child(crate::chartroom::list_row(look).border(look.length("hairline")).border_color(look.color(tone).opacity(0.4))
                .child(div().flex_1().min_w_0().flex().flex_col()
                    .child(div().font_weight(look.weight("title-weight")).child(voyage.title.clone()))
                    .child(div().font_family("Fragment Mono").text_size(look.length("label-text"))
                        .text_color(look.color(tone)).child(words::get(status))))
                .child(self.action("pull_requests.open", true, true, cx, |this, window, cx| {
                    this.go(Route::PullRequest, window, cx)
                }))))
    }

    fn pull_request(&self, cx: &mut Context<Self>) -> Div {
        let Some(voyage) = &self.voyage else {
            return self.pull_requests(cx);
        };
        let ready = voyage.crew_finished();
        let (status, tone) = self.review_status(voyage);
        let body = self.card().child(voyage.repo.clone())
            .when(voyage.stopped, |card| card.child(words::get("repos.work_stopped")))
            .child(crate::chartroom::list_row(&self.look)
                .child(div().flex_1().child(words::get("pull_requests.check")))
                .child(div().text_color(self.look.color(tone)).child(words::get(status))))
            .when(ready, |card| card
                .child(self.action("artifacts.open_log", true, false, cx, |this, window, cx| this.go(Route::CheckLog, window, cx)))
                .child(self.action("skiffs.investigate", true, false, cx, |this, window, cx| {
                    this.open_skiff(SkiffKind::CheckInvestigation, window, cx);
                }))
                .child(self.action(if self.fixture_check.is_some() { "pull_requests.retrying" } else { "pull_requests.retry" },
                    !voyage.review_check_passed && self.fixture_check.is_none(), true, cx,
                    |this, _, cx| this.retry_fixture_check(cx))))
            .child(self.source_link("pull_requests.source", voyage.title.clone(), cx, |this, window, cx| this.go(Route::Voyage, window, cx)));
        div().flex().flex_col().gap(self.look.length("panel-gap"))
            .child(div().flex().child(self.workspace_breadcrumb("pull_requests.title", Route::PullRequests, cx)))
            .child(div().font_family("Voyage Label").font_weight(self.look.weight("title-weight"))
                .text_size(self.look.length("display-text")).whitespace_normal().child(voyage.title.clone()))
            .child(body)
    }

    fn search_field(&self, id: &'static str, title: &'static str, input: &Entity<InputState>) -> Div {
        div().flex().flex_col().gap(self.look.length("caption-gap"))
            .child(div().text_size(self.look.length("small-text")).child(words::get(title)))
            .child(labelled(div().id(id).child(Input::new(input)), Role::TextInput, words::get(title)))
    }

    fn artifacts(&self, cx: &mut Context<Self>) -> Div {
        let query = self.artifact_query.read(cx).value().trim().to_lowercase();
        let title = words::get("artifacts.check_log");
        let mut card = self.card()
            .child(self.search_field("artifacts.query", "artifacts.search", &self.artifact_query));
        let Some(voyage) = self.voyage.as_ref().filter(|voyage| voyage.crew_finished()) else {
            return card.child(words::get("artifacts.empty"));
        };
        let matches = title.to_lowercase().contains(&query)
            || voyage.repo.to_lowercase().contains(&query)
            || voyage.title.to_lowercase().contains(&query)
            || voyage.approved_plan.as_ref().is_some_and(|plan| plan.brief.to_lowercase().contains(&query));
        if matches {
            card = card.child(crate::chartroom::list_row(&self.look)
                .child(div().flex_1().min_w_0().flex().flex_col()
                    .child(title)
                    .child(div().text_color(self.look.color("on-surface-variant")).child(voyage.repo.clone())))
                .child(self.action("artifacts.open_log", true, true, cx, |this, window, cx| this.go(Route::CheckLog, window, cx))));
        } else {
            card = card.child(words::get("artifacts.no_results"));
        }
        card
    }

    fn check_log(&self, cx: &mut Context<Self>) -> Div {
        let Some(voyage) = self.voyage.as_ref().filter(|voyage| voyage.crew_finished()) else {
            return self.artifacts(cx);
        };
        self.card().child(voyage.repo.clone()).child(words::get("artifacts.failed_attempt"))
            .when(voyage.review_check_passed, |card| card.child(words::get("artifacts.passed_attempt")))
            .child(self.action("pull_requests.open", true, false, cx, |this, window, cx| this.go(Route::PullRequest, window, cx)))
    }

    fn sittings(&self, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let mut page = div().flex().flex_col().gap(look.length("panel-gap"))
            .child(self.overview_heading("onboarding.sittings", "sitting_review.queue_description", div()));
        if self.voyage.as_ref().is_some_and(Voyage::change_holds_uat) {
            page = page.child(self.card().child(self.change_alert(cx)));
        }
        let voyage = self.voyage.as_ref().filter(|v| v.sitting_ready());
        for recorded in [false, true] {
            let recovery = self.recovery_policy.is_some() == recorded;
            let current = voyage.filter(|v| v.decision.is_some() == recorded);
            if !recovery && current.is_none() { continue; }
            let section = if recorded { "sitting_review.completed" } else { "sitting_review.up_next" };
            page = page.child(div().font_family("Voyage Label").font_weight(look.weight("title-weight"))
                .text_size(look.length("title-text")).child(words::get(section)));
            if recovery {
                page = page.child(self.sitting_queue_row(words::get("inbox.policy").to_owned(),
                    self.recovery_policy.unwrap_or("voyage_gallery.needs_decision"),
                    if recorded { "inbox.policy_receipt" } else { "inbox.review" },
                    Route::RecoveryPolicySitting, recorded, cx));
            }
            if let Some(v) = current {
                page = page.child(self.sitting_queue_row(Self::sitting_name(v),
                    v.decision.unwrap_or("onboarding.sitting_ready"),
                    if recorded { "onboarding.open_receipt" } else { "onboarding.review_sitting" },
                    Route::Review, recorded, cx));
            }
        }
        page
    }

    fn sitting_queue_row(&self, title: String, status: &'static str, action: &'static str,
        route: Route, recorded: bool, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        self.card().flex_row().items_center().flex_wrap().gap(look.length("panel-gap"))
            .child(img(self.crew[0].clone()).size(look.length("avatar")).rounded(look.length("item-radius")))
            .child(div().flex_1().min_w(look.length("repo-card-min")).flex().flex_col().gap(look.length("caption-gap"))
                .child(div().font_weight(look.weight("title-weight")).child(title))
                .child(div().text_color(look.color("on-surface-variant")).child(
                    format!("{} · {}", words::get("sitting_review.one_item"), words::get("onboarding.first_mate")))))
            .child(self.voyage_status(status, if recorded && status != "onboarding.held" { "success" } else { "warning" }))
            .child(self.action(action, true, !recorded, cx, move |this, window, cx| this.go(route, window, cx)))
    }

    fn page_words(page: armada_mac_home::PageId) -> (&'static str, &'static str) {
        use armada_mac_home::PageId;
        match page {
            PageId::FileViewerNotes => ("workspace_pages.file_viewer", "workspace_pages.file_viewer_note"),
            PageId::OfflineRecovery => ("workspace_pages.offline_recovery", "workspace_pages.offline_recovery_note"),
            PageId::SequoiaFocusSpec => ("workspace_pages.sequoia", "workspace_pages.sequoia_note"),
            PageId::ChangelogDraft => ("workspace_pages.changelog", "workspace_pages.changelog_note"),
        }
    }


    fn files(&self, selected: Option<armada_mac_home::PageId>, cx: &mut Context<Self>) -> Div {
        use armada_mac_home::PageId;
        let query = self.file_query.read(cx).value().trim().to_lowercase();
        let mut list = self.card().child(self.search_field("files.query", "files.search", &self.file_query));
        let mut has_matches = false;
        for (page, filename) in [
            (PageId::FileViewerNotes, "files.file_viewer"),
            (PageId::OfflineRecovery, "files.offline_recovery"),
            (PageId::SequoiaFocusSpec, "files.sequoia"),
            (PageId::ChangelogDraft, "files.changelog"),
        ] {
            let (title, _) = Self::page_words(page);
            if words::get(filename).to_lowercase().contains(&query) || words::get(title).to_lowercase().contains(&query) {
                has_matches = true;
                list = list.child(self.action(filename, true, Some(page) == selected, cx,
                    move |this, window, cx| this.go(Route::Files(Some(page)), window, cx)));
            }
        }
        let preview = match selected {
            Some(page) => {
                let (title, content) = Self::page_words(page);
                self.card().child(div().font_weight(self.look.weight("title-weight")).child(words::get(title)))
                    .child(words::get(content))
                    .child(self.action("files.open_page", true, false, cx, move |this, window, cx| this.go(Route::Page(page), window, cx)))
            }
            None => self.card().child(words::get("files.select")),
        };
        div().flex().items_start().gap(self.look.length("panel-gap"))
            .child(list.w(gpui::relative(0.25)).min_w(self.look.length("repo-card-min"))
                .when(!has_matches, |list| list.child(words::get("files.no_results"))))
            .child(preview.flex_1().min_w_0())
    }

    fn start_voyage(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_kickoff() || !self.kickoff_plan.as_ref().is_some_and(|plan| plan.stage == kickoff::Stage::Approval) {
            return;
        }
        let Some(plan) = self.kickoff_plan.take() else { return };
        let title = plan.title();
        let repo = plan.primary_repo.clone();
        self.workspace_entered = true;
        self.skiffs.remove(&SkiffKind::CheckInvestigation);
        self.fixture_check = None;
        self.sitting_discussion_visible = false;
        self.sitting_question.update(cx, |input, cx| input.set_value("", window, cx));
        self.dismiss_toast(cx);
        for targets in self.post_assignments.values_mut() { targets.retain(|target| *target != Route::Voyage); }
        self.voyage = Some(Voyage { title, repo, approved_plan: Some(plan), change: None, staging_confirmed: false, completed_steps: 1, stopped: false, decision: None, hold_selected: false, sitting_questions: Vec::new(), inbox_read: false, review_check_passed: false, skiff_shared: false });
        self.go(Route::Voyage, window, cx);
        if cx.reduce_motion() {
            self.run_crew(cx);
        } else {
            self.kickoff_transition = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(950)).await;
                let _ = this.update(cx, |this, cx| {
                    this.kickoff_transition = None;
                    if this.voyage.as_ref().is_some_and(|voyage| !voyage.stopped) {
                        this.run_crew(cx);
                    }
                    cx.notify();
                });
            }));
        }
    }

    fn run_crew(&mut self, cx: &mut Context<Self>) {
        self.crew_run = Some(cx.spawn(async move |this, cx| {
            let start = this.update(cx, |this, _| this.voyage.as_ref().map_or(0, |voyage| voyage.completed_steps)).unwrap_or(0);
            for step in start..CREW_STEPS.len() {
                let skip = step == Post::Surveyor.index() && this.update(cx, |this, _| {
                    this.voyage.as_ref().is_some_and(Voyage::uat_skipped)
                }).unwrap_or(false);
                if !skip {
                    cx.background_executor().timer(Duration::from_millis(1200)).await;
                }
                if !this.update(cx, |this, cx| {
                    let Some(voyage) = this.voyage.as_mut() else { return false };
                    if voyage.stopped
                        || !this.post_enabled[CREW_STEPS[step].index()]
                        || voyage.completed_steps != step
                        || (step == Post::Surveyor.index() && (voyage.uat_held() || voyage.change_holds_uat()))
                    {
                        return false;
                    }
                    voyage.completed_steps += 1;
                    cx.notify();
                    true
                }).unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    fn crew_state(&self, post: Post) -> (&'static str, &'static str) {
        if !self.post_enabled[post.index()] { return ("crew.disabled", "on-surface-variant"); }
        if !CREW_STEPS.contains(&post) {
            return ("crew.available", "on-surface-variant");
        }
        match &self.voyage {
            None => ("crew.available", "on-surface-variant"),
            Some(voyage) if voyage.stopped => ("repos.work_stopped", "on-surface-variant"),
            Some(voyage) if post == Post::Surveyor && voyage.change_holds_uat() => ("plan_change.held", "warning"),
            Some(voyage) if post == Post::Surveyor && voyage.uat_skipped() => ("kickoff.skipped", "on-surface-variant"),
            Some(voyage) if post.index() < voyage.completed_steps => ("onboarding.done", "success"),
            Some(voyage) if post == Post::Surveyor && voyage.uat_held() => ("kickoff.held", "warning"),
            Some(voyage) if post.index() == voyage.completed_steps => ("onboarding.working", "secondary"),
            Some(_) => ("onboarding.queued", "on-surface-variant"),
        }
    }

    fn crew_row(&self, post: Post, cx: &mut Context<Self>) -> Div {
        let (name, original_task) = post.words();
        let task = if self.voyage.as_ref().is_some_and(|voyage| voyage.approved_plan.is_some()) {
            match post {
                Post::FirstMate => "kickoff.first_mate_task",
                Post::Carpenter => "kickoff.step_two_detail",
                Post::Surveyor => "kickoff.step_three_detail",
                _ => original_task,
            }
        } else {
            original_task
        };
        let (state, tone) = self.crew_state(post);
        let look = &self.look;
        crate::chartroom::card(look, look.color("surface-container-low")).flex_1().min_w_0()
            .items_center().gap(look.length("caption-gap")).border_color(look.color(tone).opacity(0.35))
            .child(img(self.crew[post.index()].clone()).size(look.length("avatar")).rounded(look.length("status-pill-radius")))
            .child(div().flex().justify_center()
                .child(self.source_link(name, self.post_name(post), cx, move |this, window, cx| this.go(Route::Post(post), window, cx))))
            .child(div().font_family("Fragment Mono").text_size(look.length("label-text"))
                .text_color(look.color(tone)).child(words::get(state)))
            .child(div().text_color(look.color("on-surface-variant")).text_align(gpui::TextAlign::Center)
                .child(words::get(if self.voyage.is_some() { task } else { "crew.no_assignment" })))
    }

    fn crew(&self, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        div().flex().flex_col().gap(look.length("panel-gap"))
            .child(self.overview_heading("crew.title", "crew.roster_description", div()))
            .child(div().flex().items_center().justify_between()
                .child(div().font_family("Voyage Label").font_weight(look.weight("title-weight"))
                    .text_size(look.length("title-text")).child(words::get("crew.posts")))
                .child(div().font_family("Fragment Mono").text_color(look.color("on-surface-variant"))
                    .child(CREW_ROSTER.len().to_string())))
            .child(div().flex().flex_wrap().gap(look.length("panel-gap"))
                .children(CREW_ROSTER.into_iter().map(|post| {
                    div().w(gpui::relative(0.30)).min_w(look.length("repo-card-min"))
                        .flex().flex_col().child(self.crew_row(post, cx))
                })))
    }

    fn debug_content(&self, cleanup: bool, window: &Window, cx: &mut Context<Self>) -> Div {
        use gpui_component::Selectable;
        let tabs = [("report.sessions", Route::Debug, !cleanup), ("report.cleanup", Route::AppCleanup, cleanup)];
        div().flex().flex_col().pt(self.look.length("panel-gap")).gap(self.look.length("debug-tab-gap"))
            .child(div().flex().items_center().gap(self.look.length("item-gap"))
                .children(tabs.into_iter().map(|(key, route, active)| {
                    let title = words::get(key);
                    let button = Button::new(key).ghost().selected(active).label(title)
                        .when(active, |b| b.bg(self.look.color("surface-container-high")))
                        .on_click(cx.listener(move |this, _, window, cx| this.go(route, window, cx)));
                    labelled(div().id(format!("debug-tab-{key}")).child(button), Role::Button, title)
                })))
            .child(if cleanup { self.cleanup(window, cx) } else { self.debug_sessions(cx) })
    }

    fn post_name(&self, post: Post) -> String {
        self.post_names.get(&post).cloned().unwrap_or_else(|| words::get(post.words().0).to_owned())
    }

    fn finish_post_name(&mut self, save: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((post, input)) = &self.renaming_post {
            if save {
                let name = input.read(cx).value().trim().to_owned();
                if name.is_empty() { return; }
                self.post_names.insert(*post, name);
            }
        }
        self.renaming_post = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn assignment_row(&self, post: Post, id: &'static str, title: String, subtitle: String,
        route: Route, state: &'static str, tone: &str, cx: &mut Context<Self>) -> AnyElement {
        let look = &self.look;
        let accessible = words::get("crew.assigned_voyage").replace("{title}", &title);
        let row = crate::chartroom::list_row(look).w_full().min_h(look.length("assignment-row-height")).gap(look.length("item-gap"))
            .child(img(self.crew[post.index()].clone()).size(look.length("mark-size")).rounded(look.length("status-pill-radius")))
            .child(div().flex_1().min_w_0().flex().flex_col().items_start()
                .child(div().font_weight(look.weight("title-weight")).child(title.clone()))
                .child(div().text_size(look.length("small-text")).text_color(look.color("on-surface-variant")).child(subtitle)))
            .child(self.voyage_status(state, tone))
            .child(gpui::svg().path(crate::assets::icon_path("chevron-right")).size(look.length("page-glyph-size")).text_color(look.color("on-surface-variant")));
        labelled(div().id(format!("crew.assignment.{id}")).child(Button::new(format!("assignment.{id}")).ghost()
            .accessibility_label(accessible.clone()).w_full().h_auto().p(gpui::Pixels::ZERO).child(row)
            .on_click(cx.listener(move |this, _, window, cx| this.go(route, window, cx)))), Role::Button, accessible)
            .into_any_element()
    }

    fn post(&self, post: Post, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let (state, tone) = self.crew_state(post);
        let active = self.voyage.as_ref().filter(|voyage| CREW_STEPS.contains(&post) && !voyage.stopped && !voyage.crew_finished());
        let enabled = self.post_enabled[post.index()];
        let extra = self.post_assignments.get(&post).map(Vec::as_slice).unwrap_or_default();
        let cards = self.voyage_cards();
        let first_available = cards.iter().position(|card| !extra.contains(&card.route)
            && !(card.route == Route::Voyage && CREW_STEPS.contains(&post)));
        let title = if let Some((_, input)) = self.renaming_post.as_ref().filter(|(target, _)| *target == post) {
            div().flex().items_center().gap(look.length("item-gap"))
                .child(Input::new(input))
                .child(self.action("crew.save_name", !input.read(cx).value().trim().is_empty(), true, cx,
                    |this, window, cx| this.finish_post_name(true, window, cx)))
                .child(self.action("crew.cancel_rename", true, false, cx,
                    |this, window, cx| this.finish_post_name(false, window, cx)))
                .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                    match event.keystroke.key.as_str() {
                        "enter" => this.finish_post_name(true, window, cx),
                        "escape" => this.finish_post_name(false, window, cx),
                        _ => return,
                    }
                    cx.stop_propagation();
                }))
        } else {
            div().flex().items_center().gap(look.length("item-gap"))
                .child(div().font_family("Voyage Label").font_weight(look.weight("title-weight"))
                    .text_size(look.length("display-text")).child(self.post_name(post)))
                .child(labelled(div().id("crew.rename-control").child(Button::new("crew.rename").ghost().accessibility_label(words::get("crew.rename"))
                    .child(gpui::svg().path(crate::assets::icon_path("pencil")).size(look.length("page-glyph-size")))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let name = this.post_name(post);
                        let input = cx.new(|cx| InputState::new(window, cx).default_value(name));
                        input.read(cx).focus_handle(cx).focus(window, cx);
                        this.renaming_post = Some((post, input));
                        cx.notify();
                    }))), Role::Button, words::get("crew.rename")))
        };
        let mut page = div().flex().flex_col().gap(look.length("panel-gap"))
            .child(div().flex().child(self.workspace_breadcrumb("crew.title", Route::Crew, cx)))
            .child(div().flex().items_center().flex_wrap().gap(look.length("panel-gap"))
                .pb(look.length("card-padding")).border_b(look.length("hairline")).border_color(look.color("outline-variant"))
                .child(img(self.crew[post.index()].clone()).size(look.length("avatar")).rounded(look.length("status-pill-radius")))
                .child(div().flex_1().min_w_0().flex().flex_col()
                    .child(div().font_family("Fragment Mono").text_size(look.length("label-text"))
                        .text_color(look.color("secondary")).child(words::get("crew.post_eyebrow")))
                    .child(title)
                    .child(div().flex().items_center().gap(look.length("item-gap"))
                        .child(self.voyage_status(state, tone))
                        .when(post == Post::FirstMate, |row| row.child(labelled(div().id("crew.post-rank")
                            .flex().items_center().gap(look.length("hairline"))
                            .children(["secondary", "secondary", "secondary", "success", "surface-container-high"]
                                .map(|tone| div().w(look.length("rank-mark")).h(look.length("rank-height"))
                                    .rounded(look.length("hairline")).bg(look.color(tone)))),
                            Role::Label, words::get("crew.trust_rank"))).child(words::get("crew.trusted")))))
                .child(self.action(if enabled { "crew.disable" } else { "crew.enable" }, !enabled || active.is_none(), false, cx,
                    move |this, _, cx| {
                        this.post_enabled[post.index()] = !this.post_enabled[post.index()];
                        if this.post_enabled[post.index()] && this.voyage.as_ref().is_some_and(|v|
                            !v.stopped && CREW_STEPS.get(v.completed_steps) == Some(&post))
                        {
                            this.run_crew(cx);
                        }
                        this.assigning_post = None;
                        cx.notify();
                    }))
                .child(self.action("crew.assign", enabled && first_available.is_some(), true, cx, move |this, window, cx| {
                    if this.assigning_post == Some(post) {
                        this.assigning_post = None;
                        this.assign_trigger_focus.focus(window, cx);
                    } else {
                        if let Some(index) = first_available {
                            this.assigning_post = Some(post);
                            this.assign_choice_focus[index].focus(window, cx);
                        }
                    }
                    cx.notify();
                })));
        if self.assigning_post == Some(post) {
            page = page.child(self.card().id("crew.assignment-picker").child(words::get("crew.choose_voyage"))
                .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        this.assigning_post = None;
                        this.assign_trigger_focus.focus(window, cx);
                        cx.stop_propagation();
                        cx.notify();
                    }
                }))
                .children(cards.iter().enumerate().map(|(index, card)| {
                    let route = card.route;
                    Button::new(card.id).label(card.title.clone()).disabled(extra.contains(&route)
                        || (route == Route::Voyage && CREW_STEPS.contains(&post)))
                        .track_focus(&self.assign_choice_focus[index])
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let assigned = this.post_assignments.entry(post).or_default();
                            if !assigned.contains(&route) { assigned.push(route); }
                            this.assigning_post = None;
                            this.assign_trigger_focus.focus(window, cx);
                            cx.notify();
                        }))
                })));
        }
        let assigned_count = extra.len() + usize::from(active.is_some());
        let work_counts = [
            ("crew.work_assigned", assigned_count),
            ("crew.work_active", usize::from(state == "onboarding.working")),
            ("crew.work_ready", usize::from(state == "onboarding.done")),
        ];
        let assignments = div().flex().flex_col().w(gpui::relative(0.55)).flex_grow(1.).min_w(look.length("sitting-thread-width"))
            .gap(look.length("panel-gap"))
            .child(div().font_family("Voyage Label").font_weight(look.weight("title-weight"))
                .text_size(look.length("title-text")).child(words::get("crew.work")))
            .child(div().flex().flex_wrap().gap(look.length("item-gap"))
                .children(work_counts.map(|(key, present)| self.card().flex_1()
                    .p(look.length("card-padding")).gap(look.length("caption-gap"))
                    .child(div().text_size(look.length("small-text")).text_color(look.color("on-surface-variant"))
                        .child(words::get(key)))
                    .child(div().font_family("Fragment Mono").text_size(look.length("assignment-count-text"))
                        .when(key == "crew.work_active", |value| value.text_color(look.color("secondary")))
                        .child(present.to_string())))))
            .child(div().flex().items_center().justify_between()
                .child(div().font_family("Voyage Label").font_weight(look.weight("title-weight"))
                    .child(words::get("crew.assignments")))
                .child(div().font_family("Fragment Mono").text_color(look.color("on-surface-variant"))
                    .child(words::get(if assigned_count == 1 { "crew.active_hand" } else { "crew.active_hands" })
                        .replace("{count}", &assigned_count.to_string()))))
            .child(self.card().p(gpui::Pixels::ZERO).gap(gpui::Pixels::ZERO)
                .when(active.is_none() && extra.is_empty(), |card| card.child(div().p(look.length("panel-gap"))
                    .child(words::get("crew.no_assignment"))))
                .children(cards.iter().filter(|card| extra.contains(&card.route)).map(|card| {
                    self.assignment_row(post, card.id, card.title.clone(), self.project.read(cx).value().to_string(),
                        card.route, "crew.work_assigned", "secondary", cx)
                }))
                .when_some(active, |card, voyage| card.child(self.assignment_row(post, "current-voyage",
                    voyage.title.clone(), voyage.repo.clone(), Route::Voyage, state, tone, cx))))
            .children(self.voyage.as_ref().filter(|_| active.is_none() && CREW_STEPS.contains(&post)).map(|voyage| {
                self.source_link("crew.open_voyage", voyage.title.clone(), cx, |this, window, cx| this.go(Route::Voyage, window, cx))
            }));
        let brief_and_ways = self.card().w(gpui::relative(0.40)).flex_grow(1.).min_w(look.length("repo-card-min"))
            .child(div().font_family("Voyage Label").font_weight(look.weight("title-weight"))
                .text_size(look.length("title-text")).child(words::get("crew.brief")))
            .child(words::get(post.words().1))
            .child(div().pt(look.length("panel-gap")).border_t(look.length("hairline"))
                .border_color(look.color("outline-variant")).font_family("Voyage Label")
                .font_weight(look.weight("title-weight")).text_size(look.length("title-text")).child(words::get("crew.ways")))
            .children([
                ("crew.wakes_on", "crew.when_assigned"),
                ("crew.runs_on", "crew.project_default"),
                ("crew.work_goes_to", "crew.assigning_voyage"),
            ].map(|(key, value)| {
                div().flex().flex_col().gap(look.length("caption-gap"))
                    .child(div().text_color(look.color("on-surface-variant")).child(words::get(key)))
                    .child(words::get(value))
            }));
        page.child(div().flex().flex_wrap().items_start().gap(look.length("shell-padding"))
            .child(assignments).child(brief_and_ways))
    }

    fn voyage(&self, cx: &mut Context<Self>) -> Div {
        let Some(voyage) = &self.voyage else { return div() };
        let ready = voyage.sitting_ready();
        let look = &self.look;
        let (status, tone) = voyage.work_status(&self.post_enabled);
        let heading = div().flex().flex_col().gap(look.length("caption-gap"))
            .child(div().flex().flex_wrap().items_center().gap(look.length("item-gap"))
                .child(div().font_family("Fragment Mono").text_size(look.length("label-text"))
                    .text_color(look.color("secondary")).child(words::get("kickoff.detail")))
                .child(self.voyage_status(status, tone))
                .children(voyage.approved_plan.as_ref().map(|plan| div().font_family("Fragment Mono")
                    .text_size(look.length("label-text")).child(format!("{} {}", words::get("kickoff.revision_id"), plan.short_id())))))
            .child(div().font_weight(look.weight("title-weight")).text_size(look.length("header-padding")).child(voyage.title.clone()))
            .child(div().text_color(look.color("on-surface-variant")).child(voyage.approved_plan.as_ref()
                .map_or_else(|| voyage.repo.clone(), |plan| format!("{} {} · {}", words::get("kickoff.targeting"), plan.repositories.join(", "), words::get("kickoff.base")))));
        let work = div().flex_1().min_w_0().flex().flex_col().gap(look.length("rail-padding"))
            .when_some(voyage.approved_plan.as_ref(), |card, plan| card.child(self.kickoff_receipt(plan, voyage, cx)))
            .child(self.card()
                .child(self.action("pull_requests.open", true, false, cx, |this, window, cx| this.go(Route::PullRequest, window, cx)))
                .when(ready, |card| card.child(self.action("onboarding.review_sitting", true, true, cx,
                    |this, window, cx| this.go(Route::Review, window, cx)))));
        let thread = self.card().w(gpui::relative(0.40)).min_w_0().flex_none()
            .child(div().flex().items_center().gap(look.length("item-gap"))
                .child(img(self.crew[0].clone()).size(look.length("mark-size")).rounded(look.length("pill-radius")))
                .child(div().min_w_0().flex_1().child(words::get("onboarding.first_mate")).child(words::get("kickoff.approved_receipt"))))
            .child(crate::chartroom::list_row(look).child(div().min_w_0().flex_1().child(words::get("kickoff.running_note"))))
            .children(self.change_on_voyage(voyage, cx))
            .when(voyage.skiff_shared, |card| card.child(self.card()
                .child(words::get("skiffs.shared_finding")).child(words::get("skiffs.finding"))
                .child(self.action("skiffs.investigation", true, false, cx, |this, window, cx| {
                    this.go(Route::Skiff(SkiffKind::CheckInvestigation), window, cx);
                }))
                .child(self.action("artifacts.open_log", true, false, cx, |this, window, cx| this.go(Route::CheckLog, window, cx)))));
        div().flex().flex_col().gap(look.length("panel-gap"))
            .child(div().flex().items_center().gap(look.length("item-gap")).pb(look.length("voyage-heading-inset"))
                .border_b_1().border_color(look.color("outline-variant"))
                .child(self.workspace_breadcrumb("onboarding.voyages", Route::Voyages, cx))
                .child(div().text_color(look.color("on-surface-variant")).child(voyage.title.clone())))
            .child(div().flex().justify_between().items_start().gap(look.length("panel-gap"))
                .child(heading)
                .child(self.action("kickoff.start_another", true, false, cx, |this, window, cx| {
                    this.kickoff_plan = None;
                    this.kickoff_excluded.clear();
                    this.kickoff_context.clear();
                    this.kickoff_thread_scroll.set_offset(gpui::Point::default());
                    this.kickoff_request.update(cx, |input, cx| input.set_value("", window, cx));
                    this.go(Route::Compose, window, cx);
                })))
            .child(div().flex().items_start().gap(look.length("panel-gap")).child(work).child(thread))
    }

    fn decide(&mut self, decision: &'static str, cx: &mut Context<Self>) {
        if let Some(voyage) = &mut self.voyage {
            if voyage.sitting_ready() && voyage.decision.is_none() {
                voyage.decision = Some(decision);
            }
            cx.notify();
        }

    }
}

impl Render for Onboarding {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(frame) = self.boot_frame {
            return self.boot_art.draw(frame, &self.look).into_any_element();
        }
        if *self.route.current() == Route::Home {
            return label_root(div().id("workspace").relative().size_full().track_focus(&self.focus).key_context(navigation::CONTEXT)
                .on_action(cx.listener(|this, _: &navigation::Back, window, cx| this.back(window, cx)))
                .on_action(cx.listener(|this, _: &navigation::Forward, window, cx| this.forward(window, cx)))
                .on_action(cx.listener(Self::open_workspace_settings))
                .on_action(cx.listener(Self::open_command_palette))
                .on_mouse_down(MouseButton::Right, cx.listener(Self::show_report_menu))
                .children(self.home.clone()).children(self.toast(cx)).children(self.report_menu(cx)).children(self.report_preview(window, cx)).children(self.command_palette(cx))).into_any_element();
        }
        let (title, content) = match self.route.current() {
            Route::Repositories => ("onboarding.title", self.setup_repositories(window, cx)),
            Route::Discovery => ("onboarding.discovery", self.discovery(cx)),
            Route::SetupSitting => ("onboarding.setup_sitting", self.setup_sitting(window, cx)),
            Route::FirstVoyage => ("setup.first_voyage", self.first_voyage_setup(cx)),
            Route::ProjectSettings => ("setup.project_settings", self.project_settings_page(cx)),
            Route::Foundation(page) => (page.title_key(), self.foundation_page(*page, cx)),
            Route::Home => ("onboarding.home", div()),
            Route::Voyages => ("onboarding.voyages", self.voyages(window, cx)),
            Route::Inbox => ("inbox.title", self.inbox(cx)),
            Route::PullRequests => ("pull_requests.title", self.pull_requests(cx)),
            Route::PullRequest => ("pull_requests.review", self.pull_request(cx)),
            Route::FixturePullRequest(number) => ("pull_requests.review", self.fixture_pull_request(*number, window, cx)),
            Route::Artifacts => ("artifacts.title", self.artifacts(cx)),
            Route::CheckLog => ("artifacts.check_log", self.check_log(cx)),
            Route::Files(selected) => ("files.title", self.files(*selected, cx)),
            Route::Skiffs => ("skiffs.title", self.skiffs(cx)),
            Route::Skiff(kind) => (kind.title(), self.skiff(*kind, cx)),
            Route::Crew => ("crew.title", self.crew(cx)),
            Route::Post(post) => (post.words().0, self.post(*post, cx)),
            Route::Sittings => ("onboarding.sittings", self.sittings(cx)),
            Route::Compose => ("onboarding.compose", self.kickoff(window, cx)),
            Route::PlanEvidence => ("plan_change.open_evidence", self.plan_evidence(cx)),
            Route::PlanBaseline => ("plan_change.baseline", self.plan_baseline(cx)),
            Route::PlanChange => ("plan_change.title", self.plan_change(cx)),
            Route::Voyage => ("onboarding.voyage", self.voyage(cx)),
            Route::OfflineRecoveryVoyage => ("workspace_pages.offline_recovery", self.offline_recovery_voyage(cx)),
            Route::RecoveryPolicySitting => ("inbox.policy", self.recovery_policy_sitting(cx)),
            Route::RecoveryReplayLog => ("inbox.replay_file", self.recovery_log(cx)),
            Route::SampleVoyage(sample) => (sample.title(), self.sample_voyage(*sample, cx)),
            Route::Review => ("onboarding.review", self.review(window, cx)),
            Route::Page(page) => (Self::page_words(*page).0, self.document_page(project_documents::Key::Fixture(*page), cx)),
            Route::LocalPage(id) => ("workspace_pages.new_page", self.document_page(project_documents::Key::Local(*id), cx)),
            Route::Debug => ("report.debug", self.debug_content(false, window, cx)),
            Route::AppCleanup => ("report.debug", self.debug_content(true, window, cx)),
            Route::Updates => ("preview_update.title", preview_update::render(
                self.install.clone(), &self.update_status, self.update_channel, &self.look, cx,
            ).children(self.update_error.clone())),
        };
        let route = *self.route.current();
        let scroll = self.scrolls.entry(route).or_default().clone();
        let in_workspace = self.home.is_some();
        if let Some(step) = self.setup_step() {
            return self.setup_shell(step, content, scroll, window, cx).into_any_element();
        }
        let command_held = window.modifiers().platform;
        let main = div().id("workspace-content").flex_1().min_w_0().h_full()
            .overflow_y_scroll().track_scroll(&scroll).bg(self.look.color("surface")).text_color(self.look.color("on-surface"))
            .p(self.look.length("shell-padding")).flex().flex_col().gap(self.look.length("grid-gap"))
            .when(route == Route::Voyages, |main| main.p_0())
            .when(matches!(route, Route::Updates | Route::Compose), |main| main.pt(self.look.length("sitting-padding")))
            .font_family("Maritime Body").text_size(self.look.length("body-text")).line_height(self.look.length("body-line"))
            .when(!matches!(route, Route::Updates | Route::Compose | Route::Voyage | Route::OfflineRecoveryVoyage | Route::SampleVoyage(_) | Route::Review | Route::Voyages | Route::Sittings | Route::Crew | Route::Post(_) | Route::Inbox | Route::PullRequests | Route::PullRequest | Route::FixturePullRequest(_)), |main| main.child(div().flex().items_center().justify_between()
                .child(labelled(div().id("workspace.heading").font_family("Voyage Label")
                    .font_weight(self.look.weight("title-weight")).text_size(self.look.length("display-text"))
                    .line_height(self.look.length("display-line")).child(words::get(title)), Role::Heading, words::get(title)))
                .child(div().flex().gap(self.look.length("item-gap"))
                    .child(Button::new("onboarding.back").label(words::get("onboarding.back"))
                        .child(navigation::key_hint(&self.look, "⌘[", command_held && self.route.can_back()))
                        .disabled(!self.route.can_back()).on_click(cx.listener(|this, _, window, cx| this.back(window, cx))))
                    .child(Button::new("onboarding.forward").label(words::get("onboarding.forward"))
                        .child(navigation::key_hint(&self.look, "⌘]", command_held && self.route.can_forward()))
                        .disabled(!self.route.can_forward()).on_click(cx.listener(|this, _, window, cx| this.forward(window, cx)))))))
            .child(content);
        label_root(div().id("workspace").relative().size_full().flex().track_focus(&self.focus).key_context(navigation::CONTEXT)
            .on_key_down(cx.listener(Self::sitting_key))
            .on_modifiers_changed(cx.listener(|_, _: &gpui::ModifiersChangedEvent, _, cx| cx.notify()))
            .on_key_down(navigation::tab)
            .on_action(cx.listener(|this, _: &navigation::Back, window, cx| this.back(window, cx)))
            .on_action(cx.listener(|this, _: &navigation::Forward, window, cx| this.forward(window, cx)))
            .on_action(cx.listener(Self::open_workspace_settings))
                .on_action(cx.listener(Self::open_command_palette))
            .on_action(cx.listener(|this, _: &navigation::TogglePageControls, window, cx| {
                if this.report.is_none() {
                    this.toggle_foundation_controls(window, cx);
                }
            }))
            .children(self.home.clone().filter(|_| in_workspace))
            .when(!in_workspace, |shell| shell
                .child(self.setup_rail(self.furthest_setup_step, window, cx))
                .child(self.setup_splitter(window, cx)).child(self.setup_resize_tracker(cx)))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::show_report_menu))
            .child(main).children(self.toast(cx)).children(self.session_dialog(cx)).children(self.report_detail_dialog(cx)).children(self.report_menu(cx)).children(self.report_preview(window, cx))
            .children(self.kickoff_transition_panel()).children(self.command_palette(cx))).into_any_element()
    }
}

fn load_chartroom_fonts(cx: &mut App) {
    let faces: [&[u8]; 3] = [
        include_bytes!(concat!(env!("OUT_DIR"), "/home-title.ttf")),
        include_bytes!(concat!(env!("OUT_DIR"), "/home-body.ttf")),
        include_bytes!(concat!(env!("OUT_DIR"), "/fragment-mono.ttf")),
    ];
    if let Err(why) = cx.text_system().add_fonts(faces.into_iter().map(std::borrow::Cow::Borrowed).collect()) {
        crate::log::warn("the Chartroom fonts did not load", [("why", why.to_string().into())]);
    }
}

pub(crate) fn capture(path: &std::path::Path) -> Result<(), String> {
    let stage = std::env::var("ARMADA_ONBOARDING_STAGE").unwrap_or_default();
    let discovery_motion_time = std::env::var("ARMADA_DISCOVERY_MOTION_MS").ok()
        .map(|time| time.parse::<u64>().map(Duration::from_millis))
        .transpose().map_err(|why| why.to_string())?;
    let probe = visual_probe::Probe::from_env()?;
    let platform = gpui_platform::current_platform(true);
    let mut cx = gpui::HeadlessAppContext::with_platform(
        platform.text_system(), Arc::new(crate::assets::Assets),
        gpui_platform::current_headless_renderer,
    );
    cx.update(|cx| {
        if let Some(probe) = probe {
            cx.set_global(probe);
        }
        gpui_component::init(cx);
        crate::look::init(cx);
        load_chartroom_fonts(cx);
        cx.set_reduce_motion(discovery_motion_time.is_none());
        navigation::bind(cx);
    });
    let look = tokens::Tokens::load();
    let width = if matches!(stage.as_str(), "setup-narrow" | "sitting-narrow" | "report-narrow" | "audit-app-cleanup-queue-narrow" | "audit-triage-fixture-narrow" | "audit-review-narrow" | "audit-review-narrow-thread") { look.length("report-narrow-reference-width") }
        else { look.length("setup-reference-width") };
    let size = gpui::size(width, look.length("setup-reference-height"));
    let audit = stage.strip_prefix("audit-").map(audit_capture::screen).transpose()?;
    let route = match stage.as_str() {
        "inspector" | "splitter-home" => Route::Home,
        "discovery" | "discovery-mid" | "discovery-results" | "discovery-no-checks" | "discovery-stale" => Route::Discovery,
        "sitting" | "sitting-narrow" | "sitting-confirmed" => Route::SetupSitting,
        "first-voyage" => Route::FirstVoyage,
        "kickoff-entry" | "kickoff-scope" | "kickoff-checks" | "kickoff-environment" | "kickoff-checking" | "kickoff-approval" | "kickoff-running" => Route::Compose,
        "updates" | "rail-menu" | "rail-menu-over-status" | "rail-menu-hover" | "rail-menu-dismiss" | "rail-status" => Route::Updates,
        _ if stage.starts_with("kickoff-") => Route::Compose,
        _ => Route::Repositories,
    };
    let boot_frame = std::env::var("ARMADA_BOOT_FRAME").ok()
        .map(|frame| frame.parse::<usize>().ok().filter(|frame| *frame < boot::FRAMES)
            .ok_or_else(|| format!("ARMADA_BOOT_FRAME must be between 0 and {}", boot::FRAMES - 1)))
        .transpose()?;
    let window = cx.open_window(size, |window, cx| {
        cx.new(|cx| {
            let mut view = Onboarding::new(window, cx);
            view.boot_frame = boot_frame;
            view.discovery_motion_sample = discovery_motion_time;
            if stage.starts_with("discovery") || matches!(stage.as_str(), "setup" | "setup-narrow" | "sitting" | "first-voyage"
                | "setup-update" | "setup-menu" | "setup-menu-over-status" | "setup-menu-hover" | "setup-menu-dismiss" | "setup-status")
            {
                view.update_status = preview_update::Status::fixture();

            }
            if route == Route::Home {
                view.open_home(window, cx);
            }
            if route == Route::Updates {
                view.open_home(window, cx);
                view.update_status = preview_update::Status::fixture();
                view.refresh_update_entry(cx);
            }
            view.go(route, window, cx);
            view.discovery_phase = match stage.as_str() {
                "discovery" => Some(0),
                "discovery-mid" => Some(2),
                _ => None,
            };
            if stage == "sitting-confirmed" {
                view.policy_confirmed = true;
                view.credential_ready = true;
            }
            if stage == "discovery-no-checks" { view.checklist[0] = false; }
            view.discovery_stale = stage == "discovery-stale";
            if stage.starts_with("kickoff-") {
                view.project.update(cx, |input, cx| input.set_value("Armada", window, cx));
                view.repositories = repositories::Repository::kickoff_examples();
                view.update_status = preview_update::Status::fixture();
                view.refresh_update_entry(cx);
                view.focus_route(window, cx);
            }
            if stage.starts_with("kickoff-") && stage != "kickoff-entry" {
                view.kickoff_request.update(cx, |input, cx| input.set_value(
                    "Restore my draft when Armada reconnects after going offline", window, cx));
                view.begin_kickoff(window, cx);
                if stage != "kickoff-scope" {
                    view.answer_kickoff("kickoff.first_two", cx);
                }
                let running = matches!(stage.as_str(), "kickoff-running" | "kickoff-change" | "kickoff-change-evidence" | "kickoff-change-inbox" | "kickoff-change-sittings" | "kickoff-final-review");
                if running || matches!(stage.as_str(), "kickoff-environment" | "kickoff-checking" | "kickoff-approval") {
                    view.answer_kickoff("kickoff.three_rounds", cx);
                }
                if running || matches!(stage.as_str(), "kickoff-checking" | "kickoff-approval") {
                    if stage == "kickoff-checking" {
                        cx.set_reduce_motion(false);
                    }
                    view.answer_kickoff("kickoff.hold", cx);
                    cx.set_reduce_motion(true);
                }
                if running {
                    view.start_voyage(window, cx);
                    if stage.starts_with("kickoff-change") {
                        view.propose_plan_change(cx);
                        view.go(match stage.as_str() {
                            "kickoff-change-inbox" => Route::Inbox,
                            "kickoff-change-evidence" => Route::PlanEvidence,
                            "kickoff-change-sittings" => Route::Sittings,
                            _ => Route::PlanChange,
                        }, window, cx);
                    }
                    if stage == "kickoff-final-review" {
                        if let Some(voyage) = view.voyage.as_mut() {
                            voyage.staging_confirmed = true;
                            voyage.completed_steps = CREW_STEPS.len();
                            voyage.review_check_passed = true;
                        }
                        view.go(Route::Review, window, cx);
                    }
                }
            }
            if let Some(audit) = audit {
                audit.prepare(&mut view, window, cx);
            }
            view.refresh_update_entry(cx);
            view.furthest_setup_step = view.setup_step().unwrap_or_default();
            view.focus.focus(window, cx);
            view
        })
    }).map_err(|why| why.to_string())?;
    cx.update_window(window.into(), |_, window, _| window.activate_window()).map_err(|why| why.to_string())?;
    cx.run_until_parked();
    cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
        .map_err(|why| why.to_string())?;
    if matches!(stage.as_str(), "inspector" | "report-toolbar") {
        cx.update_window(window.into(), |_, window, cx| {
            let (role, name) = if stage == "inspector" {
                (Role::Group, "Next sitting")
            } else {
                (Role::Button, "Add repository")
            };
            let position = cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), role, name)
                .map(|element| element.bounds.center())
                .ok_or_else(|| format!("Missing inspector target {name}"))?;
            window.dispatch_event(gpui::PlatformInput::MouseDown(gpui::MouseDownEvent {
                position, button: MouseButton::Right, modifiers: gpui::Modifiers::none(), click_count: 1, first_mouse: false,
            }), cx);
            Ok::<_, String>(())
        }).map_err(|why| why.to_string())??;
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
            .map_err(|why| why.to_string())?;
    }
    let capture_actions: &[(&str, usize)] = match stage.as_str() {
        "audit-debug-proof" => &[(words::get("report.read_watches"), 0)],
        "repo-add" => &[("Add repository", 0)],
        "repo-add-existing" => &[("Add repository", 0), ("Add existing", 0)],
        "repo-fresh" => &[("Start fresh", 0)],
        "repo-scope" => &[("Edit scope", 1)],
        "repo-remove" | "repo-remove-in-use" => &[("Remove", 0)],
        "repo-undo" => &[("Remove", 1), ("Remove repository", 0)],
        _ => &[],
    };
    if stage == "repo-remove-in-use" {
        cx.update_window(window.into(), |view, window, cx| {
            if let Ok(view) = view.downcast::<Onboarding>() {
                view.update(cx, |this, cx| {
                    this.voyage = Some(Voyage {
                        title: "Review order filters".to_owned(), repo: "shop-web".to_owned(), approved_plan: None, change: None, staging_confirmed: false,
                        completed_steps: 0, stopped: false, decision: None, hold_selected: false, sitting_questions: Vec::new(), inbox_read: false,
                        review_check_passed: false, skiff_shared: false,
                    });
                    let draft = cx.new(|cx| InputState::new(window, cx));
                    this.skiffs.insert(SkiffKind::CheckInvestigation, Skiff {
                        draft, requests: Vec::new(), ended: false,
                    });
                    cx.notify();
                });
            }
        }).map_err(|why| why.to_string())?;
    }
    for &(label, index) in capture_actions {
        cx.update_window(window.into(), |_, window, cx| {
            let position = cx.global::<crate::labels::LabelBook>()
                .drawn(window.window_handle().window_id()).iter()
                .filter(|element| element.role == Role::Button && element.name == label)
                .nth(index).map(|element| element.bounds.center())
                .ok_or_else(|| format!("Missing capture action {label}"))?;
            let modifiers = gpui::Modifiers::none();
            window.dispatch_event(gpui::PlatformInput::MouseDown(gpui::MouseDownEvent {
                position, button: MouseButton::Left, modifiers, click_count: 1, first_mouse: false,
            }), cx);
            window.dispatch_event(gpui::PlatformInput::MouseUp(gpui::MouseUpEvent {
                position, button: MouseButton::Left, modifiers, click_count: 1,
            }), cx);
            Ok::<_, String>(())
        }).map_err(|why| why.to_string())??;
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
            .map_err(|why| why.to_string())?;
    }
    if matches!(stage.as_str(), "report" | "report-off" | "report-narrow") {
        cx.update_window(window.into(), |view, window, cx| {
            if let Ok(view) = view.downcast::<Onboarding>() {
                view.update(cx, |view, cx| {
                    view.open_report(None, window, cx);
                    if stage == "report-off" {
                        view.set_report_screenshot(false, cx);
                    }
                });
            }
        }).map_err(|why| why.to_string())?;
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
            .map_err(|why| why.to_string())?;
    }
    if stage == "splitter-focus" {
        cx.update_window(window.into(), |view, window, cx| {
            if let Ok(view) = view.downcast::<Onboarding>() {
                if let Some(home) = &view.read(cx).home {
                    let handle = home.read(cx).rail_splitter_focus();
                    handle.focus(window, cx);
                } else {
                    view.read(cx).setup_rail_focus.clone().focus(window, cx);
                }
            }
        }).map_err(|why| why.to_string())?;
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
            .map_err(|why| why.to_string())?;
    }
    let menu_hover = if stage.ends_with("menu-over-status") {
        Some((Role::Status, "home_blocks.healthy"))
    } else if stage.ends_with("menu-hover") {
        Some((Role::Button, "rail.update"))
    } else {
        None
    };
    let dismiss_menu = stage.ends_with("menu-dismiss");
    let open_menu = dismiss_menu || menu_hover.is_some() || matches!(stage.as_str(), "rail-menu" | "setup-menu");
    if open_menu || matches!(stage.as_str(), "rail-status" | "setup-status") {
        cx.update_window(window.into(), |_, window, cx| {
            let (role, label) = if open_menu { (Role::Button, "rail.menu") }
                else { (Role::Status, "home_blocks.healthy") };
            let position = cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), role, words::get(label))
                .map(|element| element.bounds.center());
            if let Some(position) = position {
                window.dispatch_event(gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent {
                    position, modifiers: gpui::Modifiers::none(), pressed_button: None,
                }), cx);
                if open_menu {
                    window.dispatch_event(gpui::PlatformInput::MouseDown(gpui::MouseDownEvent {
                        position, button: MouseButton::Left, modifiers: gpui::Modifiers::none(), click_count: 1, first_mouse: false,
                    }), cx);
                    window.dispatch_event(gpui::PlatformInput::MouseUp(gpui::MouseUpEvent {
                        position, button: MouseButton::Left, modifiers: gpui::Modifiers::none(), click_count: 1,
                    }), cx);
                }
            }
        }).map_err(|why| why.to_string())?;
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
            .map_err(|why| why.to_string())?;
    }
    if let Some((role, key)) = menu_hover {
        cx.update_window(window.into(), |_, window, cx| {
            let position = cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), role, words::get(key))
                .map(|item| item.bounds.center()).ok_or("Missing rail hover target")?;
            window.dispatch_event(gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent {
                position, modifiers: gpui::Modifiers::none(), pressed_button: None,
            }), cx);
            Ok::<_, &str>(())
        }).map_err(|why| why.to_string())??;
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
            .map_err(|why| why.to_string())?;
    }
    if dismiss_menu {
        cx.update_window(window.into(), |_, window, cx| {
            let position = gpui::point(window.viewport_size().width / 2., window.viewport_size().height / 2.);
            let modifiers = gpui::Modifiers::none();
            window.dispatch_event(gpui::PlatformInput::MouseDown(gpui::MouseDownEvent {
                position, button: MouseButton::Left, modifiers, click_count: 1, first_mouse: false,
            }), cx);
            window.dispatch_event(gpui::PlatformInput::MouseUp(gpui::MouseUpEvent {
                position, button: MouseButton::Left, modifiers, click_count: 1,
            }), cx);
        }).map_err(|why| why.to_string())?;
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
            .map_err(|why| why.to_string())?;
    }
    cx.capture_screenshot(window.into()).map_err(|why| why.to_string())?
        .save(path).map_err(|why| why.to_string())?;
    cx.update_window(window.into(), |_, window, cx| {
        if let Some(probe) = cx.try_global::<visual_probe::Probe>() {
            probe.save(window)?;
        }
        Ok(())
    }).map_err(|why| why.to_string())?
}

pub(crate) fn open(cx: &mut App) {
    load_chartroom_fonts(cx);
    navigation::bind(cx);
    let options = WindowOptions {
        titlebar: Some(TitlebarOptions { title: Some(words::get("window.title").into()), ..Default::default() }),
        ..Default::default()
    };
    if let Err(why) = cx.open_window(options, |window, cx| {
        let view = cx.new(|cx| Onboarding::new(window, cx));
        view.update(cx, |this, cx| this.watch_updates(cx));
        window.activate_window();
        boot::start(&view, window, cx);
        view
    }) {
        crate::log::warn("the onboarding fixture did not open", [("why", why.to_string().into())]);
        cx.quit();
        return;
    }
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    }).detach();
    cx.activate(true);
    preview_update::check_in();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn setup_sitting_verifies_a_sample_only_after_input(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| gpui_component::init(cx));
        let (view, cx) = cx.add_window_view(Onboarding::new);
        view.update_in(cx, |view, window, cx| view.go(Route::SetupSitting, window, cx));
        cx.run_until_parked();
        let save = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
            .find(window.window_handle().window_id(), Role::Button, words::get("setup.save_credential"))
            .unwrap().bounds.center());
        cx.simulate_click(save, gpui::Modifiers::none());
        cx.run_until_parked();
        view.update_in(cx, |view, window, cx| {
            assert!(!view.credential_ready);
            view.credential_input.update(cx, |input, cx| input.set_value("sample", window, cx));
        });
        cx.run_until_parked();
        cx.simulate_click(save, gpui::Modifiers::none());
        cx.run_until_parked();
        cx.update(|window, cx| {
            let state = view.read(cx);
            assert!(state.credential_ready);
            assert!(state.credential_input.read(cx).value().is_empty());
            assert!(cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), Role::TextInput, "DATABASE_URL").is_none());
        });
    }

    #[gpui::test]
    fn clearing_the_sample_brief_prevents_kickoff(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| gpui_component::init(cx));
        let (view, cx) = cx.add_window_view(Onboarding::new);
        view.update_in(cx, |view, window, cx| {
            assert_eq!(view.kickoff_request.read(cx).value().as_str(), words::get("onboarding.request_example"));
            view.kickoff_request.update(cx, |input, cx| input.set_value("  ", window, cx));
            view.begin_kickoff(window, cx);
            assert!(view.kickoff_plan.is_none());
        });
    }

    #[gpui::test]
    fn first_voyage_uses_the_repository_chosen_by_keyboard(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| { gpui_component::init(cx); navigation::bind(cx); });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        view.update_in(cx, |view, window, cx| view.go(Route::FirstVoyage, window, cx));
        cx.run_until_parked();
        let click = |cx: &mut gpui::VisualTestContext, name: &str| {
            let at = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), Role::Button, name).unwrap().bounds.center());
            cx.simulate_click(at, gpui::Modifiers::none());
            cx.run_until_parked();
        };
        click(cx, &format!("{} shop-web", words::get("kickoff.target_repo")));
        cx.simulate_keystrokes("down down enter");
        cx.run_until_parked();
        let draft = "Restore unsent messages after reconnect.";
        view.update_in(cx, |view, window, cx| view.kickoff_request.update(cx, |input, cx| input.set_value(draft, window, cx)));
        click(cx, words::get("kickoff.edit_settings"));
        cx.update(|_, cx| assert_eq!(*view.read(cx).route.current(), Route::ProjectSettings));
        cx.simulate_keystrokes("cmd-[");
        cx.run_until_parked();
        cx.update(|_, cx| {
            let state = view.read(cx);
            assert_eq!(*state.route.current(), Route::FirstVoyage);
            assert_eq!(state.kickoff_request.read(cx).value().as_str(), draft);
        });
        click(cx, words::get("onboarding.start_voyage"));
        view.update_in(cx, |view, window, cx| {
            assert_eq!(*view.route.current(), Route::Compose);
            view.begin_kickoff(window, cx);
            assert_eq!(view.kickoff_plan.as_ref().unwrap().repositories, ["shop-api"]);
        });
    }

    #[gpui::test]
    fn narrow_setup_sitting_scrolls_to_continue(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| gpui_component::init(cx));
        let (view, cx) = cx.add_window_view(Onboarding::new);
        let look = tokens::Tokens::load();
        let size = gpui::size(look.length("report-narrow-reference-width"), look.length("setup-reference-height"));
        cx.simulate_resize(size);
        view.update_in(cx, |view, window, cx| {
            view.policy_confirmed = true;
            view.go(Route::SetupSitting, window, cx);
        });
        cx.run_until_parked();
        let next = |cx: &mut gpui::VisualTestContext| cx.update(|window, cx| {
            cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(),
                Role::Button, words::get("setup.continue_voyage")).map(|button| button.bounds.center())
        });
        assert!(next(cx).is_none_or(|position| position.y >= size.height));
        cx.simulate_event(gpui::ScrollEvent {
            position: gpui::point(size.width * 0.8, size.height * 0.8),
            delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::Pixels::ZERO, -size.height)),
            ..Default::default()
        });
        cx.run_until_parked();
        let position = next(cx).expect("Continue is visible after scrolling");
        assert!(position.y < size.height);
        cx.simulate_click(position, gpui::Modifiers::none());
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(*view.read(cx).route.current(), Route::FirstVoyage));
    }

    #[gpui::test]
    fn setup_sitting_allows_a_voyage_with_database_checks_pending(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| gpui_component::init(cx));
        let (view, cx) = cx.add_window_view(Onboarding::new);
        view.update_in(cx, |view, window, cx| {
            view.checklist[2] = false;
            view.go(Route::SetupSitting, window, cx);
        });
        cx.run_until_parked();
        let next = cx.update(|window, cx| {
            let book = cx.global::<crate::labels::LabelBook>();
            let id = window.window_handle().window_id();
            assert!(book.find(id, Role::Button, words::get("setup.confirm_landing")).is_none());
            assert!(book.find(id, Role::TextInput, "DATABASE_URL").is_some());
            book.find(id, Role::Button, words::get("setup.continue_voyage")).unwrap().bounds.center()
        });
        cx.simulate_click(next, gpui::Modifiers::none());
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(*view.read(cx).route.current(), Route::FirstVoyage));
    }

    #[gpui::test]
    fn quartermaster_scans_only_selected_probes(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            cx.set_reduce_motion(false);
        });
        let clock = cx.executor();
        let (view, cx) = cx.add_window_view(Onboarding::new);
        view.update_in(cx, |view, window, cx| {
            view.checklist = [false, true, false, true, false];
            view.start(window, cx);
            assert_eq!(view.discovery_phase, Some(2));
        });
        cx.run_until_parked();
        clock.advance_clock(Duration::from_millis(1050));
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(view.read(cx).discovery_phase, Some(3)));
        clock.advance_clock(Duration::from_millis(950));
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(view.read(cx).discovery_phase, None));
    }

    #[gpui::test]
    fn quartermaster_scan_advances_and_skip_cancels_the_scan(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(false);
        });
        let clock = cx.executor();
        let (view, cx) = cx.add_window_view(Onboarding::new);
        let click = |cx: &mut gpui::VisualTestContext, name| {
            let point = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), Role::Button, name)
                .unwrap_or_else(|| panic!("missing {name}")).bounds.center());
            cx.simulate_click(point, gpui::Modifiers::none());
            cx.run_until_parked();
        };

        click(cx, "Start Quartermaster Setup");
        cx.update(|_, cx| assert_eq!(view.read(cx).discovery_phase, Some(0)));
        for (duration, phase) in [(1050, 1), (1100, 2), (1050, 3)] {
            clock.advance_clock(Duration::from_millis(duration));
            cx.run_until_parked();
            cx.update(|_, cx| assert_eq!(view.read(cx).discovery_phase, Some(phase)));
        }
        click(cx, "Read again");
        cx.update(|_, cx| assert_eq!(view.read(cx).discovery_phase, Some(0)));
        click(cx, "Skip to results");
        clock.advance_clock(Duration::from_secs(5));
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(view.read(cx).discovery_phase, None));

        click(cx, "Simulate CI change");
        cx.update(|_, cx| assert!(view.read(cx).discovery_stale));
        click(cx, "Ignore");
        cx.update(|_, cx| assert!(!view.read(cx).discovery_stale));
        click(cx, "Simulate CI change");
        click(cx, "Fix in Sitting");
        cx.update(|_, cx| assert_eq!(*view.read(cx).route.current(), Route::SetupSitting));
    }

    #[gpui::test]
    fn setup_can_add_and_scope_a_fixture_repository(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            cx.set_reduce_motion(true);
            navigation::bind(cx);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.run_until_parked();
        let target = |cx: &mut gpui::VisualTestContext, role, name| cx.update(|window, cx| {
            cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name)
                .unwrap_or_else(|| panic!("missing {name}")).bounds.center()
        });
        let click = |cx: &mut gpui::VisualTestContext, name| {
            let point = target(cx, Role::Button, name);
            cx.simulate_click(point, gpui::Modifiers::none());
            cx.run_until_parked();
        };
        click(cx, "Add repository");
        click(cx, "Add existing");
        cx.update(|window, cx| {
            let editor = view.read(cx).repository_editor.as_ref().unwrap();
            let name = editor.name.clone();
            let location = editor.location.clone();
            name.update(cx, |input, cx| input.set_value("shop-admin", window, cx));
            location.update(cx, |input, cx| input.set_value("~/Code/shop-admin", window, cx));
        });
        cx.run_until_parked();
        click(cx, "Save repository");
        cx.update(|_, cx| {
            let state = view.read(cx);
            assert_eq!(state.repositories.len(), 4);
            assert!(state.repositories[3].folders.is_empty());
        });
    }

    #[gpui::test]
    fn setup_can_start_fresh_and_create_its_first_repository(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.run_until_parked();
        let click = |cx: &mut gpui::VisualTestContext, name| {
            let position = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), Role::Button, name).unwrap().bounds.center());
            cx.simulate_click(position, gpui::Modifiers::none());
            cx.run_until_parked();
        };
        click(cx, "Start fresh");
        cx.update(|window, cx| {
            let state = view.read(cx);
            assert!(state.repositories.is_empty());
            assert!(state.project.read(cx).value().is_empty());
            let editor = state.repository_editor.as_ref().unwrap();
            let name = editor.name.clone();
            let location = editor.location.clone();
            name.update(cx, |input, cx| input.set_value("shop-api", window, cx));
            location.update(cx, |input, cx| input.set_value("~/Code/shop-api", window, cx));
        });
        click(cx, "Save repository");
        cx.update(|_, cx| {
            let repositories = &view.read(cx).repositories;
            assert_eq!(repositories.len(), 1);
            assert_eq!(repositories[0].name, "shop-api");
            assert!(repositories[0].sample.is_none(), "A matching name cannot grant sample evidence");
            assert!(!view.read(cx).has_setup_landing_policy());
            assert!(view.read(cx).setup_decisions_ready());
        });
        view.update_in(cx, |state, window, cx| {
            state.project.update(cx, |input, cx| input.set_value("New project", window, cx));
            state.checklist[4] = false;
            state.start(window, cx);
            assert!(!state.post_enabled.iter().any(|enabled| *enabled));
            state.checklist[4] = true;
            state.start(window, cx);
            assert!(state.post_enabled.iter().all(|enabled| *enabled));
            state.post_enabled[Post::Surveyor.index()] = false;
            state.start(window, cx);
            assert!(!state.post_enabled[Post::Surveyor.index()]);
        });
    }

    #[gpui::test]
    fn setup_can_edit_an_existing_repository_scope(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.run_until_parked();
        let click = |cx: &mut gpui::VisualTestContext, name| {
            let point = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), Role::Button, name).unwrap().bounds.center());
            cx.simulate_click(point, gpui::Modifiers::none());
            cx.run_until_parked();
        };
        click(cx, "Edit scope");
        cx.update(|window, cx| {
            let folders = view.read(cx).repository_editor.as_ref().unwrap().folders.clone();
            folders.update(cx, |input, cx| input.set_value("src/orders", window, cx));
        });
        cx.run_until_parked();
        click(cx, "Add folder");
        click(cx, "Apply scope");
        cx.update(|_, cx| {
            assert!(view.read(cx).repository_editor.is_none());
            assert_eq!(view.read(cx).repositories[0].folders, ["src/orders"]);
        });
    }

    #[gpui::test]
    fn setup_can_remove_a_fixture_repository(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|_, cx| view.update(cx, |this, cx| {
            this.repositories[0].folders = vec!["src/orders".to_owned()];
            cx.notify();
        }));
        cx.run_until_parked();
        let click = |cx: &mut gpui::VisualTestContext, name| {
            let position = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), Role::Button, name).unwrap_or_else(|| panic!("Missing {name}")).bounds.center());
            cx.simulate_click(position, gpui::Modifiers::none());
            cx.run_until_parked();
        };
        click(cx, "Remove");
        cx.update(|_, cx| assert_eq!(view.read(cx).repositories.len(), 3));
        click(cx, "Cancel");
        cx.update(|_, cx| assert_eq!(view.read(cx).repositories.len(), 3));
        click(cx, "Remove");
        click(cx, "Remove repository");
        cx.update(|_, cx| assert_eq!(view.read(cx).repositories.len(), 2));
        click(cx, "Undo");
        cx.update(|_, cx| {
            let repositories = &view.read(cx).repositories;
            assert_eq!(repositories.len(), 3);
            assert_eq!(repositories[0].name, "shop-web");
            assert_eq!(repositories[0].location, "~/Code/shop-web");
            assert_eq!(repositories[0].folders, ["src/orders"]);
        });
    }

    #[gpui::test]
    fn repository_removal_stops_linked_fixture_work_only_after_confirmation(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| {
            this.voyage = Some(Voyage {
                title: "Review order filters".to_owned(), repo: "shop-web".to_owned(), approved_plan: None, change: None, staging_confirmed: false,
                completed_steps: 0, stopped: false, decision: None, hold_selected: false, sitting_questions: Vec::new(), inbox_read: false,
                review_check_passed: false, skiff_shared: false,
            });
            let draft = cx.new(|cx| InputState::new(window, cx));
            this.skiffs.insert(SkiffKind::CheckInvestigation, Skiff {
                draft, requests: Vec::new(), ended: false,
            });
            cx.notify();
        }));
        cx.run_until_parked();
        let click = |cx: &mut gpui::VisualTestContext, name| {
            let position = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), Role::Button, name).unwrap_or_else(|| panic!("Missing {name}")).bounds.center());
            cx.simulate_click(position, gpui::Modifiers::none());
            cx.run_until_parked();
        };
        click(cx, "Remove");
        click(cx, "Cancel");
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert!(!view.voyage.as_ref().unwrap().stopped);
            assert!(!view.skiffs[&SkiffKind::CheckInvestigation].ended);
        });
        click(cx, "Remove");
        click(cx, "Stop linked work and remove");
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert_eq!(view.repositories.len(), 2);
            assert!(view.voyage.as_ref().unwrap().stopped);
            assert!(view.skiffs[&SkiffKind::CheckInvestigation].ended);
            assert!(view.repository_undo.is_none());
        });
    }

    #[gpui::test]
    fn home_inspector_keeps_inside_clicks_and_dismisses_outside(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| this.open_home(window, cx)));
        cx.run_until_parked();
        let find = |cx: &mut gpui::VisualTestContext, role, name| cx.update(|window, cx|
            cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name)
                .map(|element| element.bounds.center()));
        let click = |cx: &mut gpui::VisualTestContext, name| {
            let position = find(cx, Role::Button, name).unwrap_or_else(|| panic!("Missing {name}"));
            cx.simulate_click(position, gpui::Modifiers::none());
            cx.run_until_parked();
        };
        let open = |cx: &mut gpui::VisualTestContext, name| {
            let target = find(cx, Role::Group, name).expect("Home block");
            cx.simulate_mouse_down(target, MouseButton::Right, gpui::Modifiers::none());
            cx.simulate_mouse_up(target, MouseButton::Right, gpui::Modifiers::none());
            cx.run_until_parked();
        };

        open(cx, "Next sitting");
        for control in ["Text", "Tokens", "Size", "Place", "Visible", "Report", "surface", "primary", "secondary",
            "warning", "error", "S", "M", "L", "Full", "Move up", "Move down", "Split into columns",
            "Report issue on this element", "Apply"] {
            assert!(find(cx, Role::Button, control).is_some(), "missing {control}");
        }
        click(cx, "Text");
        assert!(find(cx, Role::Button, "Apply").is_some());
        cx.simulate_keystrokes("cmd-a");
        cx.simulate_input("Review queue");
        cx.run_until_parked();
        assert!(find(cx, Role::Group, "Review queue").is_some());
        cx.simulate_click(gpui::point(gpui::px(10.), gpui::px(250.)), gpui::Modifiers::none());
        cx.run_until_parked();
        assert!(find(cx, Role::Button, "Apply").is_none());
        assert!(find(cx, Role::Group, "Next sitting").is_some());
        open(cx, "Next sitting");
        let original = find(cx, Role::Group, "Next sitting").unwrap();
        click(cx, "Full");
        let full = find(cx, Role::Group, "Next sitting").unwrap();
        assert!(full.y < original.y, "Full moves the block to the full-width row");
        click(cx, "Split into columns");
        let column = find(cx, Role::Group, "Next sitting").unwrap();
        assert!(column.y > full.y, "Split moves the block to the column row");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(find(cx, Role::Button, "Apply").is_none());
        assert!((f32::from(find(cx, Role::Group, "Next sitting").unwrap().y - original.y)).abs() < 3.);
        open(cx, "Next sitting");
        click(cx, "Text");
        cx.simulate_keystrokes("cmd-a");
        cx.simulate_input("Review queue");
        cx.run_until_parked();
        click(cx, "Apply");
        assert!(find(cx, Role::Button, "Apply").is_none());
        assert!(find(cx, Role::Group, "Review queue").is_some());
        open(cx, "Review queue");
        click(cx, "Report issue on this element");
        cx.update(|_, cx| assert_eq!(view.read(cx).report.as_ref().unwrap().target_part(), "fixture.home.sitting"));
    }

    fn report_button(cx: &mut gpui::VisualTestContext, name: &str) -> gpui::Point<gpui::Pixels> {
        cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
            .find(window.window_handle().window_id(), Role::Button, name)
            .unwrap_or_else(|| panic!("missing {name}")).bounds.center())
    }

    fn open_repository_report_menu(cx: &mut gpui::VisualTestContext) {
        let point = report_button(cx, "Add repository");
        cx.simulate_mouse_down(point, gpui::MouseButton::Right, gpui::Modifiers::none());
        cx.simulate_mouse_up(point, gpui::MouseButton::Right, gpui::Modifiers::none());
        cx.run_until_parked();
    }

    fn press_report_button(cx: &mut gpui::VisualTestContext, name: &str) {
        let point = report_button(cx, name);
        cx.simulate_click(point, gpui::Modifiers::none());
        cx.run_until_parked();
    }

    #[gpui::test]
    fn report_menu_dismisses_and_report_preview_contains_keyboard_focus(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.run_until_parked();
        open_repository_report_menu(cx);
        cx.update(|_, cx| assert!(view.read(cx).report_menu.is_some()));
        cx.simulate_click(gpui::point(gpui::px(5.), gpui::px(5.)), gpui::Modifiers::none());
        cx.run_until_parked();
        cx.update(|_, cx| assert!(view.read(cx).report_menu.is_none()));
        open_repository_report_menu(cx);
        press_report_button(cx, "Report");
        cx.simulate_keystrokes("shift-tab tab tab tab tab");
        cx.update(|window, cx| assert!(view.read(cx).report.as_ref().unwrap().contains_focus(window, cx)));
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.update(|_, cx| assert!(view.read(cx).report.is_none()));
    }

    #[gpui::test]
    fn right_click_opens_and_saves_an_armada_fixture_report(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.run_until_parked();
        open_repository_report_menu(cx);
        press_report_button(cx, "Report");
        cx.simulate_input("The repository row clips.");
        press_report_button(cx, "Save fixture report");
        cx.update(|_, cx| {
            let state = view.read(cx);
            assert_eq!(*state.route.current(), Route::AppCleanup);
            assert_eq!(state.reports.len(), 1);
            assert_eq!(state.reports[0].target.part, "repos.add_repository");
            assert!(state.reports[0].project.is_none());
        });
    }

    #[gpui::test]
    fn report_screenshot_is_on_by_default_and_can_be_excluded(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.run_until_parked();
        let click = |cx: &mut gpui::VisualTestContext, role, name| {
            let point = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), role, name).unwrap().bounds.center());
            cx.simulate_click(point, gpui::Modifiers::none());
            cx.run_until_parked();
        };
        for include in [false, true] {
            cx.update(|window, cx| view.update(cx, |this, cx| {
                this.open_report(None, window, cx);
                this.report.as_mut().unwrap().set_test_screenshot();
            }));
            cx.run_until_parked();
            if !include {
                click(cx, Role::Switch, "Include screenshot");
            }
            click(cx, Role::Button, "Save fixture report");
            cx.update(|_, cx| assert_eq!(view.read(cx).reports.last().unwrap().has_screenshot(), include));
        }
    }

    #[gpui::test]
    fn preview_updates_only_show_in_the_rail_for_the_selected_channel(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        let find = |cx: &mut gpui::VisualTestContext, name| cx.update(|window, cx| {
            cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), Role::Button, name)
                .map(|button| button.bounds.center())
        });
        cx.run_until_parked();
        assert!(find(cx, "Details").is_none());
        assert!(find(cx, "Update now").is_none());
        assert!(find(cx, "Update App").is_none());
        let menu = find(cx, "Menu").expect("setup menu");
        cx.simulate_click(menu, gpui::Modifiers::none());
        cx.run_until_parked();
        let update = find(cx, "Update").expect("update is reachable from the setup menu");
        cx.simulate_click(update, gpui::Modifiers::none());
        cx.run_until_parked();
        cx.update(|window, cx| view.update(cx, |this, cx| {
            assert_eq!(*this.route.current(), Route::Updates);
            this.go(Route::Repositories, window, cx);
        }));
        cx.run_until_parked();
        cx.update(|_, cx| view.read(cx).events.try_send(events::Event::UpdateStatus(preview_update::Status::fixture())).unwrap());
        cx.run_until_parked();
        assert!(find(cx, "Update now").is_some());
        assert!(cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
            .find(window.window_handle().window_id(), Role::Status, "Main is healthy").is_some()));
        let setup_banner = find(cx, "Details").expect("setup rail banner");
        let width = cx.update(|window, _| window.viewport_size().width);
        assert!(setup_banner.x < width / 4.);
        cx.simulate_click(setup_banner, gpui::Modifiers::none());
        cx.run_until_parked();
        cx.update(|_, cx| assert!(*view.read(cx).route.current() == Route::Updates));
        cx.update(|window, cx| view.update(cx, |this, cx| {
            this.select_update_channel(preview_update::Channel::Beta, cx);
            this.open_home(window, cx);
        }));
        cx.run_until_parked();
        assert!(find(cx, "Details").is_none());
        cx.update(|_, cx| view.update(cx, |this, cx| this.select_update_channel(preview_update::Channel::Preview, cx)));
        cx.run_until_parked();
        assert!(find(cx, "Details").is_some());
        cx.update(|_, cx| view.read(cx).events.try_send(events::Event::UpdateStatus(preview_update::Status::default())).unwrap());
        cx.run_until_parked();
        assert!(find(cx, "Details").is_none());
    }

    #[gpui::test]
    fn rail_menu_blocks_hover_from_reaching_main_status(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.run_until_parked();
        let find = |cx: &mut gpui::VisualTestContext, role, name| cx.update(|window, cx| {
            cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), role, name).map(|item| item.bounds.center())
        });
        let tooltip = words::get("rail.main_last_merged");
        for workspace in [false, true] {
            if workspace {
                cx.update(|window, cx| view.update(cx, |this, cx| this.open_home(window, cx)));
                cx.run_until_parked();
            }
            let status = find(cx, Role::Status, "Main is healthy").unwrap();
            let menu = find(cx, Role::Button, "Menu").unwrap();
            cx.simulate_mouse_move(status, None, gpui::Modifiers::none());
            cx.run_until_parked();
            assert!(find(cx, Role::Tooltip, tooltip).is_some(), "direct status hover");
            cx.simulate_click(menu, gpui::Modifiers::none());
            cx.run_until_parked();
            let update = find(cx, Role::Button, "Update").unwrap();
            for point in [update, status] {
                cx.simulate_mouse_move(point, None, gpui::Modifiers::none());
                cx.run_until_parked();
                assert!(find(cx, Role::Button, "Update").is_some(), "menu remains open");
                assert!(find(cx, Role::Tooltip, tooltip).is_none(), "menu covers the status");
            }
            cx.simulate_click(gpui::point(gpui::px(500.), gpui::px(90.)), gpui::Modifiers::none());
            cx.run_until_parked();
            assert!(find(cx, Role::Button, "Update").is_none(), "outside click closes Menu");
            cx.simulate_click(menu, gpui::Modifiers::none());
            cx.run_until_parked();
            assert!(find(cx, Role::Button, "Update").is_some(), "trigger reopens Menu");
            cx.simulate_click(menu, gpui::Modifiers::none());
            cx.run_until_parked();
            assert!(find(cx, Role::Button, "Update").is_none(), "trigger still toggles Menu");
            cx.simulate_mouse_move(status, None, gpui::Modifiers::none());
            cx.run_until_parked();
            assert!(find(cx, Role::Tooltip, tooltip).is_some(), "hover works after closing the menu");
        }
    }

    #[gpui::test]
    fn onboarding_pages_add_opens_an_editable_document(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| boot::start(&view, window, cx));
        cx.run_until_parked();
        let button = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
            .find(window.window_handle().window_id(), Role::Button, words::get("workspace_pages.create"))
            .expect("create page in the onboarding rail").bounds.center());
        cx.simulate_click(button, gpui::Modifiers::none());
        cx.run_until_parked();
        let editor = cx.update(|window, cx| {
            assert!(matches!(view.read(cx).route.current(), Route::LocalPage(_)));
            cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(),
                Role::TextInput, words::get("workspace_pages.edit_block")).expect("first paragraph").bounds.center()
        });
        cx.simulate_click(editor, gpui::Modifiers::none());
        cx.simulate_input("Onboarding notes");
        let save = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
            .find(window.window_handle().window_id(), Role::Button, words::get("workspace_pages.save_block"))
            .expect("save the first paragraph").bounds.center());
        cx.simulate_click(save, gpui::Modifiers::none());
        cx.run_until_parked();
        cx.simulate_keystrokes("cmd-[");
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(*view.read(cx).route.current(), Route::Repositories));
    }

    #[gpui::test]
    fn onboarding_history_preserves_the_edited_project_name(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| boot::start(&view, window, cx));
        cx.run_until_parked();
        cx.update(|_, cx| assert!(view.read(cx).boot_frame.is_none()));
        let field = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
            .find(window.window_handle().window_id(), Role::TextInput, "Project name")
            .expect("project name input").bounds.center());
        cx.simulate_click(field, gpui::Modifiers::none());
        cx.simulate_keystrokes("cmd-a");
        cx.simulate_input("Harbor Shop");

        let start = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
            .find(window.window_handle().window_id(), Role::Button, "Start Quartermaster Setup")
            .expect("setup start button").bounds.center());
        cx.simulate_click(start, gpui::Modifiers::none());
        cx.run_until_parked();
        cx.update(|_, cx| assert!(*view.read(cx).route.current() == Route::Discovery));

        cx.simulate_keystrokes("cmd-[");
        cx.run_until_parked();
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert!(*view.route.current() == Route::Repositories);
            assert_eq!(view.project.read(cx).value().as_ref(), "Harbor Shop");
        });

        cx.simulate_keystrokes("cmd-]");
        cx.run_until_parked();
        cx.update(|_, cx| assert!(*view.read(cx).route.current() == Route::Discovery));

        let sittings = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
            .find(window.window_handle().window_id(), Role::Button, "Sittings")
            .expect("onboarding Sittings link").bounds.center());
        cx.simulate_click(sittings, gpui::Modifiers::none());
        cx.run_until_parked();
        cx.update(|_, cx| assert!(*view.read(cx).route.current() == Route::Sittings));
        cx.simulate_keystrokes("cmd-[");
        cx.run_until_parked();
        cx.update(|_, cx| assert!(*view.read(cx).route.current() == Route::Discovery));
    }

    #[gpui::test]
    fn boot_finishes_before_setup_accepts_input(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(false);
        });
        let clock = cx.executor();
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| boot::start(&view, window, cx));
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(view.read(cx).boot_frame, Some(0)));
        for _ in 0..boot::FRAMES {
            clock.advance_clock(Duration::from_millis(40));
            cx.run_until_parked();
        }
        cx.update(|_, cx| assert!(view.read(cx).boot_frame.is_none()));

    }

    #[gpui::test]
    fn kickoff_keeps_crew_idle_until_plan_approval(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        let brief = "Add filters for archived orders.\nKeep the existing default.";
        cx.update(|window, cx| view.update(cx, |this, cx| {
            this.go(Route::Compose, window, cx);
            this.kickoff_request.update(cx, |input, cx| input.set_value(brief, window, cx));
        }));
        cx.run_until_parked();
        for button in ["Talk with First mate", "Use first two repositories", "Lower to 2 rounds", "Hold UAT until ready"] {
            let point = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), Role::Button, button).unwrap().bounds.center());
            cx.simulate_click(point, gpui::Modifiers::none());
            cx.run_until_parked();
            cx.update(|_, cx| assert!(view.read(cx).voyage.is_none()));
        }
    }

    #[gpui::test]
    fn revised_kickoff_starts_only_the_approved_revision(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        let brief = "Add filters for archived orders.\nKeep the existing default.";
        cx.update(|window, cx| view.update(cx, |this, cx| {
            this.go(Route::Compose, window, cx);
            this.kickoff_request.update(cx, |input, cx| input.set_value(brief, window, cx));
            this.begin_kickoff(window, cx);
            for choice in ["kickoff.first_two", "kickoff.two_rounds", "kickoff.hold"] {
                this.answer_kickoff(choice, cx);
            }
            assert!(this.voyage.is_none());
        }));
        cx.run_until_parked();
        let request_changes = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
            .find(window.window_handle().window_id(), Role::Button, "Request changes").unwrap().bounds.center());
        cx.simulate_click(request_changes, gpui::Modifiers::none());
        cx.run_until_parked();
        cx.update(|_, cx| assert!(view.read(cx).kickoff_plan.as_ref().unwrap().stage == kickoff::Stage::Revision));
        cx.simulate_input("Keep rollback explicit.");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(view.read(cx).kickoff_plan.as_ref().unwrap().revision, 2));
        let approve = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
            .find(window.window_handle().window_id(), Role::Button, "Approve & Kick off Voyage").unwrap().bounds.center());
        cx.simulate_click(approve, gpui::Modifiers::none());
        cx.run_until_parked();
        cx.update(|window, cx| view.update(cx, |this, cx| {
            assert_eq!(*this.route.current(), Route::Voyage);
            assert!(this.kickoff_plan.is_none());
            let approved = this.voyage.as_ref().unwrap().approved_plan.as_ref().unwrap();
            assert_eq!(approved.revision, 2);
            assert_eq!(approved.rounds, 2);
            assert_eq!(approved.repositories, ["shop-web", "shop-api"]);
            assert!(this.voyage.as_ref().unwrap().uat_held());
            let active = this.voyage.as_ref().unwrap().title.clone();
            assert_eq!(approved.brief, brief);
            assert_eq!(active, "Voyage for shop-web");
            this.start_voyage(window, cx);
            assert_eq!(this.voyage.as_ref().unwrap().title, active);
        }));
    }

    #[gpui::test]
    fn approved_uat_hold_waits_for_staging_without_rewriting_the_plan(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(true);
        });
        let clock = cx.executor();
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| {
            this.go(Route::Compose, window, cx);
            this.begin_kickoff(window, cx);
            this.answer_kickoff("kickoff.selected_repo", cx);
            this.answer_kickoff("kickoff.three_rounds", cx);
            this.answer_kickoff("kickoff.hold", cx);
            this.start_voyage(window, cx);
        }));
        cx.run_until_parked();
        for _ in 0..2 {
            clock.advance_clock(Duration::from_millis(1200));
            cx.run_until_parked();
        }
        cx.update(|_, cx| {
            let voyage = view.read(cx).voyage.as_ref().unwrap();
            assert_eq!(voyage.completed_steps, Post::Surveyor.index());
            assert!(voyage.uat_held());
        });
        let point = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
            .find(window.window_handle().window_id(), Role::Button, "Confirm sample staging UAT").unwrap().bounds.center());
        cx.simulate_click(point, gpui::Modifiers::none());
        cx.run_until_parked();
        clock.advance_clock(Duration::from_millis(1200));
        cx.run_until_parked();
        cx.update(|_, cx| {
            let voyage = view.read(cx).voyage.as_ref().unwrap();
            assert!(voyage.crew_finished());
            assert!(!voyage.uat_held());
            assert!(voyage.approved_plan.as_ref().unwrap().environment == kickoff::Environment::Hold);
        });
    }

    #[gpui::test]
    fn setup_opens_first_voyage_and_the_planning_entry(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.run_until_parked();
        for name in ["Start Quartermaster Setup", "Open Setup Sitting", "Save sample credential & run checks",
            "Confirm UAT & landing rules", "Continue to First Voyage", "Start Voyage"] {
            let point = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), Role::Button, name)
                .unwrap_or_else(|| panic!("Missing {name}")).bounds.center());
            cx.simulate_click(point, gpui::Modifiers::none());
            cx.run_until_parked();
        }
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert_eq!(*view.route.current(), Route::Compose);
            assert!(view.kickoff_plan.is_none());
            assert!(view.voyage.is_none());
        });
    }

    #[gpui::test]
    fn running_plan_change_holds_only_surveyor_and_resumes_from_the_approved_revision(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(true);
        });
        let clock = cx.executor();
        let (view, cx) = cx.add_window_view(Onboarding::new);
        let press = |cx: &mut gpui::VisualTestContext, name| {
            let point = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), Role::Button, name)
                .unwrap_or_else(|| panic!("Missing {name}")).bounds.center());
            cx.simulate_click(point, gpui::Modifiers::none());
            cx.run_until_parked();
        };
        cx.update(|window, cx| view.update(cx, |this, cx| {
            this.open_home(window, cx);
            this.go(Route::Compose, window, cx);
            this.begin_kickoff(window, cx);
            this.answer_kickoff("kickoff.selected_repo", cx);
            this.answer_kickoff("kickoff.three_rounds", cx);
            this.answer_kickoff("kickoff.set_host", cx);
            this.start_voyage(window, cx);
        }));
        cx.run_until_parked();
        let original = cx.update(|_, cx| view.read(cx).voyage.as_ref().unwrap().approved_plan.as_ref().unwrap().short_id());
        press(cx, "Propose a UAT plan change");
        press(cx, "Inbox");
        press(cx, "Open plan change");
        press(cx, "Return to First mate");
        for _ in 0..2 {
            clock.advance_clock(Duration::from_millis(1200));
            cx.run_until_parked();
        }
        cx.update(|_, cx| {
            let voyage = view.read(cx).voyage.as_ref().unwrap();
            assert!(voyage.change_holds_uat());
            assert_eq!(voyage.completed_steps, Post::Surveyor.index());
            assert_eq!(voyage.approved_plan.as_ref().unwrap().short_id(), original);
            assert!(!voyage.sitting_ready());
        });
        press(cx, "Sittings");
        press(cx, "Open plan change");
        press(cx, "Review First mate’s revised proposal");
        press(cx, "Approve plan revision");
        clock.advance_clock(Duration::from_millis(1200));
        cx.run_until_parked();
        cx.update(|_, cx| {
            let voyage = view.read(cx).voyage.as_ref().unwrap();
            assert!(voyage.crew_finished());
            assert!(!voyage.change_holds_uat());
            assert_eq!(voyage.approved_plan.as_ref().unwrap().revision, 3);
            assert!(!voyage.review_check_passed);
        });
        press(cx, "Open revision evidence");
        cx.update(|_, cx| assert_eq!(*view.read(cx).route.current(), Route::PlanEvidence));
        press(cx, "Open plan change");
        press(cx, "Open previous approval");
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert_eq!(*view.route.current(), Route::PlanBaseline);
            assert_eq!(view.voyage.as_ref().unwrap().change.as_ref().unwrap().previous_id(), original);
        });
        cx.simulate_keystrokes("cmd-[");
        cx.run_until_parked();
        let source = cx.update(|_, cx| view.read(cx).voyage.as_ref().unwrap().title.clone());
        press(cx, &source);
        press(cx, "Open pull request");
        press(cx, "Retry fixture check");
        clock.advance_clock(Duration::from_millis(400));
        cx.run_until_parked();
        press(cx, "Sittings");
        press(cx, "Review sitting");
        let hold = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
            .find(window.window_handle().window_id(), Role::RadioButton, "Hold the Voyage").unwrap().bounds.center());
        cx.simulate_click(hold, gpui::Modifiers::none());
        cx.run_until_parked();
        cx.simulate_keystrokes("1");
        cx.run_until_parked();
        cx.update(|_, cx| assert!(!view.read(cx).voyage.as_ref().unwrap().hold_selected));
        cx.simulate_keystrokes("2 cmd-enter");
        cx.run_until_parked();
        cx.update(|_, cx| {
            let state = view.read(cx);
            let voyage = state.voyage.as_ref().unwrap();
            assert_eq!(voyage.decision, Some("onboarding.held"));
            assert_eq!(voyage.work_status(&state.post_enabled), ("onboarding.held", "warning"));
        });
    }

    fn press(cx: &mut gpui::VisualTestContext, name: &str) {
        let point = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
            .find(window.window_handle().window_id(), Role::Button, name)
            .unwrap_or_else(|| panic!("Missing button {name}")).bounds.center());
        cx.simulate_click(point, gpui::Modifiers::none());
        cx.run_until_parked();
    }

    #[gpui::test]
    fn fixture_pr_search_filters_by_repository_and_author(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| { gpui_component::init(cx); navigation::bind(cx); cx.set_reduce_motion(true); });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| {
            audit_capture::screen("triage-fixture").unwrap().prepare(this, window, cx);
        }));
        cx.run_until_parked();
        let input = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
            .find(window.window_handle().window_id(), Role::TextInput, words::get("pr_fixture.search")).unwrap().bounds.center());
        cx.simulate_click(input, gpui::Modifiers::none());
        for (query, count) in [("ARMADA-POCKET", "2 pull requests"), ("Alex Rivera", "1 pull request")] {
            cx.simulate_keystrokes("cmd-a");
            cx.simulate_input(query);
            cx.run_until_parked();
            cx.update(|window, cx| assert!(cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), Role::Label, count).is_some(), "{query}"));
        }
    }

    #[gpui::test]
    fn merge_stack_opens_the_selected_pr_and_keeps_navigation_history(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| { gpui_component::init(cx); navigation::bind(cx); cx.set_reduce_motion(true); });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| {
            audit_capture::screen("triage-fixture").unwrap().prepare(this, window, cx);
        }));
        cx.run_until_parked();
        press(cx, &format!("#419 {}", words::get("pr_fixture.stack_pocket")));
        cx.update(|_, cx| assert_eq!(*view.read(cx).route.current(), Route::FixturePullRequest(419)));
        cx.simulate_keystrokes("cmd-[");
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(*view.read(cx).route.current(), Route::PullRequests));
        cx.simulate_keystrokes("cmd-]");
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(*view.read(cx).route.current(), Route::FixturePullRequest(419)));
    }

    #[gpui::test]
    fn approving_a_pr_completes_the_requested_code_owner_review(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| { gpui_component::init(cx); navigation::bind(cx); cx.set_reduce_motion(true); });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| {
            audit_capture::screen("pr-422-fixture").unwrap().prepare(this, window, cx);
        }));
        cx.run_until_parked();
        let check = |cx: &mut gpui::VisualTestContext, count: &str| cx.update(|window, cx| {
            let name = words::get("pr_fixture.required_count").replace("{count}", count);
            assert!(cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), Role::Label, &name).is_some());
        });
        check(cx, "1");
        press(cx, words::get("pr_fixture.approve_pr"));
        check(cx, "0");
        cx.update(|window, cx| assert!(cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(),
            Role::Button, words::get("pr_fixture.approved")).is_some()));
    }

    #[gpui::test]
    fn fixture_merge_ready_recounts_open_requests(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| {
            audit_capture::screen("triage-fixture").unwrap().prepare(this, window, cx);
        }));
        cx.run_until_parked();
        press(cx, &words::get("pr_fixture.merge_ready").replace("{count}", "2"));
        cx.update(|window, cx| {
            let labels = cx.global::<crate::labels::LabelBook>();
            let id = window.window_handle().window_id();
            assert!(labels.find(id, Role::Button, &words::get("pr_fixture.merge_ready").replace("{count}", "0")).is_some());
            assert!(labels.find(id, Role::Label, &words::get("pr_fixture.repo_context").replace("{count}", "6").to_uppercase()).is_some());
        });
    }

    #[gpui::test]
    fn fixture_pr_sync_returns_to_ready_without_changing_the_queue(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(true);
        });
        let clock = cx.executor();
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| {
            audit_capture::screen("triage-fixture").unwrap().prepare(this, window, cx);
        }));
        cx.run_until_parked();
        press(cx, words::get("pr_fixture.sync"));
        let visible = |cx: &mut gpui::VisualTestContext, key| cx.update(|window, cx| {
            cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), Role::Button, words::get(key)).is_some()
        });
        assert!(visible(cx, "pr_fixture.synced"));
        clock.advance_clock(Duration::from_millis(1800));
        cx.run_until_parked();
        assert!(visible(cx, "pr_fixture.sync"));
        cx.update(|_, cx| assert_eq!(*view.read(cx).route.current(), Route::PullRequests));
    }

    #[gpui::test]
    fn enabling_the_waiting_post_resumes_its_voyage(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(true);
        });
        let clock = cx.executor();
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| {
            audit_capture::screen("voyages").unwrap().prepare(this, window, cx);
            this.post_names.insert(Post::Carpenter, "Build crew".to_owned());
            this.post_enabled[Post::Carpenter.index()] = false;
            this.go(Route::Voyage, window, cx);
            this.run_crew(cx);
        }));
        cx.run_until_parked();
        clock.advance_clock(Duration::from_millis(1200));
        cx.run_until_parked();
        let title = cx.update(|_, cx| {
            let state = view.read(cx);
            let voyage = state.voyage.as_ref().unwrap();
            assert_eq!(voyage.completed_steps, Post::Carpenter.index());
            assert!(voyage.disabled_assignment(&state.post_enabled) == Some(Post::Carpenter));
            voyage.title.clone()
        });
        press(cx, "Build crew");
        press(cx, "Enable post");
        clock.advance_clock(Duration::from_millis(1200));
        cx.run_until_parked();
        cx.update(|_, cx| {
            let state = view.read(cx);
            let voyage = state.voyage.as_ref().unwrap();
            assert_eq!(voyage.title, title);
            assert_eq!(voyage.completed_steps, Post::Surveyor.index());
            assert!(voyage.disabled_assignment(&state.post_enabled).is_none());
        });
    }

    #[gpui::test]
    fn approved_voyage_can_investigate_and_retry_a_failed_check(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(true);
        });
        let clock = cx.executor();
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.run_until_parked();

        for name in ["Start Quartermaster Setup", "Open Setup Sitting", "Save sample credential & run checks",
            "Confirm UAT & landing rules", "Continue to First Voyage", "Start Voyage"] {
            press(cx, name);
        }
        for name in ["Talk with First mate", "Use selected repository", "Use 3 rounds",
            "Use sample staging host", "Approve & Kick off Voyage"] {
            press(cx, name);
        }
        cx.run_until_parked();
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert!(*view.route.current() == Route::Voyage);
            assert_eq!(view.voyage.as_ref().expect("the running Voyage").completed_steps, 1);
        });
        for _ in CREW_STEPS {
            clock.advance_clock(Duration::from_millis(1200));
            cx.run_until_parked();
        }
        press(cx, "Sittings");
        cx.update(|window, cx| {
            assert!(cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), Role::Button, "Review sitting").is_none());
        });
        press(cx, "Pull requests");
        press(cx, "Open pull request");
        press(cx, "Open check log");
        cx.update(|_, cx| assert!(*view.read(cx).route.current() == Route::CheckLog));
        press(cx, "Open pull request");
        let source = cx.update(|_, cx| view.read(cx).voyage.as_ref().unwrap().title.clone());
        press(cx, "Retry fixture check");
        cx.update(|_, cx| assert!(!view.read(cx).voyage.as_ref().unwrap().review_check_passed));
        clock.advance_clock(Duration::from_millis(400));
        cx.run_until_parked();
        cx.update(|window, cx| {
            let view = view.read(cx);
            assert!(view.voyage.as_ref().unwrap().review_check_passed);
            assert!(*view.route.current() == Route::PullRequest);
            assert!(cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), Role::Button, "Dismiss").is_some());
        });
        press(cx, "Dismiss");
        cx.update(|window, cx| assert!(cx.global::<crate::labels::LabelBook>()
            .find(window.window_handle().window_id(), Role::Button, "Dismiss").is_none()));
        press(cx, "Sittings");
        press(cx, "Review sitting");
        press(cx, "Approve");
        press(cx, "Sittings");
        press(cx, "Open receipt");
        cx.update(|_, cx| {
            let state = view.read(cx);
            let reviewed = state.voyage.as_ref().unwrap();
            assert_eq!(*state.route.current(), Route::Review);
            assert_eq!(reviewed.title, source);
            assert_eq!(reviewed.decision, Some("onboarding.approved"));
        });
    }

    #[gpui::test]
    fn skiff_investigation_shares_evidence_back_to_the_failed_check(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| {
            audit_capture::screen("pull-request").unwrap().prepare(this, window, cx);
        }));
        cx.run_until_parked();
        press(cx, "Investigate in a Skiff");
        press(cx, "Open check log");
        cx.update(|_, cx| assert!(*view.read(cx).route.current() == Route::CheckLog));
        cx.simulate_keystrokes("cmd-[");
        cx.run_until_parked();
        let message = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
            .find(window.window_handle().window_id(), Role::TextInput, "Message the Skiff").unwrap().bounds.center());
        cx.simulate_click(message, gpui::Modifiers::none());
        cx.simulate_input("Why did the closed-order filter fail?");
        cx.run_until_parked();
        press(cx, "Send message");
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert_eq!(view.skiffs[&SkiffKind::CheckInvestigation].requests.len(), 1);
            assert!(!view.voyage.as_ref().unwrap().skiff_shared);
        });
        press(cx, "Share finding with Voyage");
        press(cx, "End session");
        press(cx, "Open pull request");
        let source = cx.update(|_, cx| view.read(cx).voyage.as_ref().unwrap().title.clone());
        press(cx, &source);
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert!(view.skiffs[&SkiffKind::CheckInvestigation].ended);
            assert!(view.voyage.as_ref().unwrap().skiff_shared);
        });
        press(cx, "Open check log");
        press(cx, "Open pull request");
        cx.update(|_, cx| assert_eq!(*view.read(cx).route.current(), Route::PullRequest));
    }

    #[gpui::test]
    fn post_assignment_picker_restores_focus_and_assigns_from_the_keyboard(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| { gpui_component::init(cx); navigation::bind(cx); cx.set_reduce_motion(true); });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| {
            this.open_home(window, cx);
            this.go(Route::Post(Post::FirstMate), window, cx);
        }));
        cx.run_until_parked();
        press(cx, words::get("crew.assign"));
        cx.update(|window, cx| assert!(view.read(cx).assign_choice_focus[0].is_focused(window)));
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.update(|window, cx| assert!(view.read(cx).assign_trigger_focus.is_focused(window)));
        for _ in 0..2 {
            let key = gpui::Keystroke::parse("enter").unwrap();
            cx.simulate_event(gpui::KeyDownEvent { keystroke: key.clone(), is_held: false, prefer_character_input: false });
            cx.simulate_event(gpui::KeyUpEvent { keystroke: key });
            cx.run_until_parked();
        }
        cx.update(|_, cx| assert_eq!(view.read(cx).post_assignments.get(&Post::FirstMate).unwrap(),
            &[Route::OfflineRecoveryVoyage]));
        press(cx, &words::get("crew.assigned_voyage").replace("{title}", words::get("workspace_pages.offline_recovery")));
        cx.update(|_, cx| assert_eq!(*view.read(cx).route.current(), Route::OfflineRecoveryVoyage));
    }

    #[gpui::test]
    fn post_can_assign_and_open_the_user_created_voyage(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| { gpui_component::init(cx); navigation::bind(cx); cx.set_reduce_motion(true); });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        let fixture = audit_capture::screen("first-mate").unwrap();
        cx.update(|window, cx| view.update(cx, |this, cx| {
            fixture.prepare(this, window, cx);
            this.go(Route::Post(Post::Navigator), window, cx);
        }));
        cx.run_until_parked();
        press(cx, words::get("crew.assign"));
        let title = cx.update(|window, cx| {
            let view = view.read(cx);
            let cards = view.voyage_cards();
            let index = cards.iter().position(|card| card.route == Route::Voyage).unwrap();
            let title = cards[index].title.clone();
            let focus = view.assign_choice_focus[index].clone();
            focus.focus(window, cx);
            title
        });
        cx.run_until_parked();
        let key = gpui::Keystroke::parse("enter").unwrap();
        cx.simulate_event(gpui::KeyDownEvent { keystroke: key.clone(), is_held: false, prefer_character_input: false });
        cx.simulate_event(gpui::KeyUpEvent { keystroke: key });
        cx.run_until_parked();
        press(cx, &words::get("crew.assigned_voyage").replace("{title}", &title));
        cx.update(|_, cx| assert_eq!(*view.read(cx).route.current(), Route::Voyage));
    }

    #[gpui::test]
    fn post_rename_keeps_the_roster_link_and_cancel_discards_edits(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| { gpui_component::init(cx); navigation::bind(cx); cx.set_reduce_motion(true); });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| {
            this.open_home(window, cx);
            this.go(Route::Post(Post::FirstMate), window, cx);
        }));
        cx.run_until_parked();
        press(cx, words::get("crew.rename"));
        cx.simulate_keystrokes("cmd-a");
        cx.simulate_input("Harbor lead");
        press(cx, words::get("crew.save_name"));
        cx.update(|_, cx| assert_eq!(view.read(cx).post_name(Post::FirstMate), "Harbor lead"));
        press(cx, words::get("crew.rename"));
        cx.simulate_input("changed");
        press(cx, words::get("crew.cancel_rename"));
        press(cx, words::get("crew.title"));
        press(cx, "Harbor lead");
        cx.update(|_, cx| assert_eq!(*view.read(cx).route.current(), Route::Post(Post::FirstMate)));
    }

    #[gpui::test]
    fn ready_voyage_can_find_evidence_and_follow_the_crew_assignment(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        let fixture = audit_capture::screen("artifacts").expect("the evidence fixture");
        cx.update(|window, cx| view.update(cx, |this, cx| fixture.prepare(this, window, cx)));
        cx.run_until_parked();
        let search = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
            .find(window.window_handle().window_id(), Role::TextInput, "Search artifacts").unwrap().bounds.center());
        cx.simulate_click(search, gpui::Modifiers::none());
        cx.simulate_input("unrelated");
        cx.run_until_parked();
        cx.update(|window, cx| {
            assert!(cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), Role::Button, "Open check log").is_none());
        });
        cx.simulate_keystrokes("cmd-a");
        cx.simulate_input("shop-web");
        cx.run_until_parked();
        press(cx, "Open check log");
        cx.update(|_, cx| assert!(*view.read(cx).route.current() == Route::CheckLog));
        cx.update(|window, cx| view.update(cx, |this, cx| this.go(Route::Post(Post::Carpenter), window, cx)));
        cx.run_until_parked();
        cx.update(|_, cx| assert!(*view.read(cx).route.current() == Route::Post(Post::Carpenter)));
        let source = cx.update(|_, cx| view.read(cx).voyage.as_ref().unwrap().title.clone());
        press(cx, &source);
        cx.update(|_, cx| assert!(*view.read(cx).route.current() == Route::Voyage));
    }

    #[gpui::test]
    fn ready_sitting_opens_from_the_inbox_and_keeps_its_receipt(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        let fixture = audit_capture::screen("inbox").expect("the ready Inbox fixture");
        cx.update(|window, cx| view.update(cx, |this, cx| fixture.prepare(this, window, cx)));
        cx.run_until_parked();
        let sitting = cx.update(|_, cx| Onboarding::sitting_name(view.read(cx).voyage.as_ref().unwrap()));
        press(cx, words::get("inbox.sitting_ready"));
        press(cx, &sitting);
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert_eq!(*view.route.current(), Route::Review);
            assert!(view.voyage.as_ref().unwrap().inbox_read);
        });
        press(cx, "Approve");
        press(cx, "Sittings");
        press(cx, "Open receipt");
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert!(*view.route.current() == Route::Review);
            let voyage = view.voyage.as_ref().expect("the reviewed Voyage");
            assert_eq!(voyage.decision, Some("onboarding.approved"));
        });
    }


    #[gpui::test]
    fn sidebar_toggle_restores_width_and_keeps_the_setup_route(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.run_until_parked();
        let find = |cx: &mut gpui::VisualTestContext, role, key| cx.update(|window, cx| {
            cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, words::get(key))
                .map(|item| item.bounds.center())
        });
        let splitter = find(cx, Role::Splitter, "module.resize").unwrap();
        let collapse = find(cx, Role::Button, "rail.collapse_sidebar").unwrap();
        cx.simulate_click(collapse, gpui::Modifiers::none());
        cx.run_until_parked();
        assert!(find(cx, Role::Splitter, "module.resize").is_none());
        let expand = find(cx, Role::Button, "rail.expand_sidebar").unwrap();
        cx.simulate_click(expand, gpui::Modifiers::none());
        cx.run_until_parked();
        assert_eq!(find(cx, Role::Splitter, "module.resize"), Some(splitter));
        cx.update(|_, cx| assert_eq!(*view.read(cx).route.current(), Route::Repositories));
    }

    #[gpui::test]
    fn rail_drag_tracks_pointer_across_setup_and_workspace_panes(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.run_until_parked();
        let splitter = |cx: &mut gpui::VisualTestContext| cx.update(|window, cx| {
            cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), Role::Splitter, words::get("module.resize")).unwrap().bounds.center()
        });
        let drag = |cx: &mut gpui::VisualTestContext, start: gpui::Point<gpui::Pixels>, delta| {
            let end = start + gpui::point(gpui::px(delta), gpui::Pixels::ZERO);
            cx.simulate_mouse_down(start, MouseButton::Left, gpui::Modifiers::none());
            cx.run_until_parked();
            for fraction in [0.25, 0.6, 1.] {
                let position = start + (end - start) * fraction;
                cx.simulate_mouse_move(position, Some(MouseButton::Left), gpui::Modifiers::none());
                cx.run_until_parked();
                let drawn = splitter(cx).x;
                assert!((f32::from(drawn - position.x)).abs() < 2., "splitter at {drawn:?}, pointer at {:?}", position.x);
            }
            cx.simulate_mouse_up(end, MouseButton::Left, gpui::Modifiers::none());
            cx.run_until_parked();
            cx.simulate_mouse_move(start, None, gpui::Modifiers::none());
            cx.run_until_parked();
            assert!((f32::from(splitter(cx).x - end.x)).abs() < 2.);
            end
        };
        let keyboard_resize = |cx: &mut gpui::VisualTestContext| {
            let before = splitter(cx);
            cx.simulate_keystrokes("right");
            cx.run_until_parked();
            let after = splitter(cx);
            assert!(after.x > before.x);

            cx.simulate_mouse_down(after, MouseButton::Left, gpui::Modifiers::none());
            cx.run_until_parked();
            let end = after + gpui::point(gpui::px(20.), gpui::Pixels::ZERO);
            cx.simulate_mouse_move(end, Some(MouseButton::Left), gpui::Modifiers::none());
            cx.run_until_parked();
            assert!(splitter(cx).x > after.x);
            cx.simulate_keystrokes("escape");
            cx.run_until_parked();
            cx.simulate_mouse_up(end, MouseButton::Left, gpui::Modifiers::none());
            cx.run_until_parked();
            assert_eq!(splitter(cx).x, after.x);
            after
        };
        let setup = splitter(cx);
        drag(cx, setup, 250. - f32::from(setup.x));
        let setup = keyboard_resize(cx);
        cx.update(|window, cx| view.update(cx, |this, cx| {
            this.open_home(window, cx);
            this.go(Route::Voyages, window, cx);
        }));
        cx.run_until_parked();
        let project = splitter(cx);
        assert!((f32::from(project.x - setup.x)).abs() < 2.);
        drag(cx, project, 48.);
        keyboard_resize(cx);
    }

    #[gpui::test]
    fn workspace_keeps_the_rail_and_history_when_opening_project_pages(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
            // This test exercises routing and hit testing. Use the app's
            // immediate disclosure so clicks do not depend on a rendered frame.
            cx.set_reduce_motion(true);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |view, cx| view.open_home(window, cx)));
        cx.run_until_parked();

        let link = |cx: &mut gpui::VisualTestContext, name| cx.update(|window, cx| {
            cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), Role::Button, name)
                .unwrap_or_else(|| panic!("Missing rail link {name}")).bounds.center()
        });
        let notes = link(cx, "File viewer notes");
        cx.simulate_click(notes, gpui::Modifiers::none());
        cx.run_until_parked();
        assert!(cx.update(|_, cx| *view.read(cx).route.current() == Route::Page(armada_mac_home::PageId::FileViewerNotes)));

        // The same rail is present on the document.
        link(cx, "Voyages");
        cx.simulate_keystrokes("cmd-[");
        cx.run_until_parked();
        assert!(cx.update(|_, cx| *view.read(cx).route.current() == Route::Home));
        cx.simulate_keystrokes("cmd-]");
        cx.run_until_parked();
        assert!(cx.update(|_, cx| *view.read(cx).route.current() == Route::Page(armada_mac_home::PageId::FileViewerNotes)));

        for name in ["More places", "Files", "offline-recovery.md", "Open project page"] {
            let target = link(cx, name);
            cx.simulate_click(target, gpui::Modifiers::none());
            cx.run_until_parked();
            if name == "Files" {
                cx.update(|_, cx| assert_eq!(*view.read(cx).route.current(), Route::Files(None), "Files hit at {target:?}"));
            }
        }
        assert!(cx.update(|_, cx| *view.read(cx).route.current() == Route::Page(armada_mac_home::PageId::OfflineRecovery)));
        cx.simulate_keystrokes("cmd-[");
        cx.run_until_parked();
        assert!(cx.update(|_, cx| *view.read(cx).route.current() == Route::Files(Some(armada_mac_home::PageId::OfflineRecovery))));
        for name in ["Skiffs", "New Skiff"] {
            let target = link(cx, name);
            cx.simulate_click(target, gpui::Modifiers::none());
            cx.run_until_parked();
        }
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert!(*view.route.current() == Route::Skiff(SkiffKind::Standalone));
            assert!(view.voyage.is_none());
        });
    }

}
