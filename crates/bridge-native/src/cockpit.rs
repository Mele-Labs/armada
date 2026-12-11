//! The window's places in the title bar's strip: the Cockpit, which is the Jobs list with the home of blocks at its right until
//! a Job is opened, then Project, Reviews and Kit, with Usage and Vitals reached by name. What the bar asks that is not a place
//! goes on to the Jobs screen's sink.

use std::rc::Rc;

use gpui::{div, prelude::*, AnyWindowHandle, App, Context, Entity, FocusHandle, Global, SharedString, WeakEntity, Window};

use crate::fleet::FleetConnection;
use crate::jobs::JobsScreen;
use crate::look::{token, ActiveLook};
use crate::titlebar::scenes::Opening;
use crate::titlebar::{self, Asked, AskedSink, Face, Place};

/// Which place is in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Front {
    /// The Jobs screen alone, as the walks of the deck draw it.
    Jobs,
    /// The Jobs list at the left and the home of blocks at the right until a Job is opened. The window's start.
    Cockpit,
    /// The pull requests waiting on him, where a screen holds them.
    Reviews,
    /// The owner's agent setup, kind by kind.
    Kit,
    /// The project's place: its dashboard and its feature library, on the project the bar is scoped to.
    Features,
    /// Where the burn was wasted. No place in the strip: it is reached by name from the palette.
    Usage,
    /// This Mac against its limits. No place in the strip: it is reached by name from the palette or `open_vitals`.
    Vitals,
}

impl Front {
    fn id(self) -> &'static str {
        match self {
            Front::Jobs => "jobs",
            Front::Cockpit => "cockpit",
            Front::Reviews => "reviews",
            Front::Kit => "kit",
            Front::Features => "project",
            Front::Usage => "usage",
            Front::Vitals => "vitals",
        }
    }
}

pub struct CockpitScreen {
    jobs: Entity<JobsScreen>,
    pub front: Front,
    /// This window is the Cockpit: its Jobs place is the Cockpit, with the home of blocks where no Job is open.
    cockpit: bool,
    pub within: FocusHandle,
    reviews: Option<Entity<crate::reviews::ReviewsScreen>>,
    kit: Option<Entity<crate::kit::KitScreen>>,
    features: Option<Entity<crate::project_board::ProjectScreen>>,
    /// The Cockpit's home of blocks, at the right while no Job is open.
    home: Option<Entity<crate::home::HomeScreen>>,
    usage: Option<Entity<crate::usage_page::UsageScreen>>,
    vitals: Option<Entity<crate::vitals::VitalsScreen>>,
    toasts: Entity<crate::toasts::Toasts>,
    /// The Fleet whose repositories a pasted pull request link is read against; the walks' own where none.
    fleet: Option<Entity<FleetConnection>>,
    /// Where the title bar had the window when it last moved, so a move onto another one is told from the bar settling.
    scope: Option<Scope>,
    _subs: Vec<gpui::Subscription>,
}

/// Where the title bar has the window: a project, a repository in none, or No project.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Scope {
    project: Option<String>,
    lone: Option<String>,
    no_project: bool,
}

/// The bar's scope, none until it has settled on one.
fn scope_of(cx: &App) -> Option<Scope> {
    // Before the bar is drawn, the face it will open on: a walk's, set before its screens are made.
    let bar = titlebar::live(cx);
    let opening = cx.try_global::<titlebar::scenes::Opening>().map(|opening| &opening.0);
    let face = match &bar {
        Some(bar) => &bar.read(cx).face,
        None => opening?,
    };
    let scope = Scope { project: face.scoped_project().map(str::to_string), lone: face.lone_repository().map(str::to_string), no_project: face.no_project() };
    (scope.project.is_some() || scope.lone.is_some() || scope.no_project).then_some(scope)
}

/// The screen and its window, for a press from outside them: a banner's.
struct Here(WeakEntity<CockpitScreen>, AnyWindowHandle);

impl Global for Here {}

/// A place's row in the layout's `rail`: the Cockpit is kept under `overview`, Jobs under `sessions` and Project under
/// `features`, the ids saved layouts have always used. Every place the bar draws has a row, so each Hide is kept by Fleet.
fn rail_id(place: &'static str) -> &'static str {
    match place {
        "cockpit" => "overview",
        "jobs" => "sessions",
        "project" => "features",
        other => other,
    }
}

/// The strip's places: the Cockpit first, where the window is one, else Jobs as Electron's `DECK_TABS` have it.
fn with_places(mut face: Face, here: Front, cockpit: bool, reviews: bool, kit: bool, features: bool) -> Face {
    if cockpit {
        // The Cockpit is the Jobs list and the home together: the list is no place of its own.
        face.places.retain(|place| place.id != "jobs");
        if !face.places.iter().any(|place| place.id == "cockpit") {
            face.places.insert(0, Place { id: "cockpit", label: "Cockpit", glyph: "layout-dashboard", shown: true, hideable: false });
        }
    } else if !face.places.iter().any(|place| place.id == "jobs") {
        face.places.insert(0, Place { id: "jobs", label: "Jobs", glyph: "box", shown: true, hideable: true });
    }
    // Project is the second place, straight after the Cockpit. With the feature catalog switched off it is no place at
    // all, so View does not offer it either.
    let features = features && crate::switches::feature_catalog();
    if !features {
        face.places.retain(|place| place.id != "project");
    }
    if features && !face.places.iter().any(|place| place.id == "project") {
        face.places.push(Place { id: "project", label: "Project", glyph: "layout-dashboard", shown: true, hideable: true });
    }
    if reviews && !face.places.iter().any(|place| place.id == "reviews") {
        face.places.push(Place { id: "reviews", label: "Reviews", glyph: "git-pull-request", shown: true, hideable: true });
    }
    if kit && !face.places.iter().any(|place| place.id == "kit") {
        face.places.push(Place { id: "kit", label: "Kit", glyph: "briefcase", shown: true, hideable: true });
    }
    // Settings > Layout's choice for each place, read each time the places are drawn, so a Hide kept by Fleet holds after a
    // restart. One the rail may not hide, such as the Cockpit, reads as shown.
    for place in face.places.iter_mut() {
        place.shown = !crate::settings::layout::hidden("rail", rail_id(place.id));
    }
    face.here = Some(here.id());
    face
}

impl CockpitScreen {
    pub fn live(jobs: Entity<JobsScreen>, fleet: &Entity<FleetConnection>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let reviews = cx.new(|cx| crate::reviews::ReviewsScreen::live(fleet, window, cx));
        let kit = cx.new(|cx| crate::kit::KitScreen::live(fleet, window, cx));
        let features = cx.new(|cx| crate::project_board::ProjectScreen::live(fleet, Some(reviews.clone()), window, cx));
        let catalog = features.read(cx).library_screen();
        let design = cx.new(|cx| crate::design::DesignScreen::live(fleet, catalog, window, cx));
        features.update(cx, |features, cx| features.with_design(design, window, cx));
        let usage = cx.new(|cx| crate::usage_page::UsageScreen::live(fleet, cx));
        let vitals = cx.new(|cx| crate::vitals::VitalsScreen::live(fleet, window, cx));
        let mut this = Self::new(jobs, Front::Cockpit, Some(reviews), Some(kit), Some(features), Some(fleet), window, cx);
        this.usage = Some(usage);
        this.vitals = Some(vitals);
        this.name_jobs(cx);
        this.make_home(Some(fleet), window, cx);
        // A link that launched the app is held for this screen, and decided as Fleet's answers arrive.
        this._subs.push(cx.observe(fleet, |_, _, cx| crate::deep_link::settle(cx)));
        cx.defer(crate::deep_link::settle);
        // A layout saved in Settings arrives with Fleet's answer: the strip draws again where it hides or shows a place.
        let layout = cx.observe(fleet, |this, _, cx| this.show_places(cx));
        this._subs.push(layout);
        this
    }

    /// On the walk's Fleet, with the Jobs screen in front.
    pub fn mock_behind(jobs: Entity<JobsScreen>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new(jobs, Front::Jobs, None, None, None, None, window, cx)
    }

    /// On the walk's Fleet, with the Jobs screen in front and Reviews in the strip, on its own mock,
    /// whose work lands on the walk's `Lands` steps.
    pub fn mock_reviews(jobs: Entity<JobsScreen>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Made first: the mocks after it name scenarios of their own, and this one reads the scenario the walk named.
        let usage = cx.new(crate::usage_page::UsageScreen::mock);
        let vitals = cx.new(|cx| crate::vitals::VitalsScreen::mock(window, cx));
        let reviews = cx.new(|cx| {
            let mut reviews = crate::reviews::ReviewsScreen::mock(window, cx);
            reviews.walk(cx);
            reviews
        });
        let kit = cx.new(|cx| crate::kit::KitScreen::mock(window, cx));
        let features = cx.new(|cx| crate::project_board::ProjectScreen::mock(Some(reviews.clone()), window, cx));
        let design = cx.new(|cx| crate::design::DesignScreen::mock(window, cx));
        features.update(cx, |features, cx| features.with_design(design, window, cx));
        let mut this = Self::new(jobs, Front::Jobs, Some(reviews), Some(kit), Some(features), None, window, cx);
        this.usage = Some(usage);
        this.vitals = Some(vitals);
        this.name_jobs(cx);
        this
    }

    /// On the walk's Fleet as the live window is: the Cockpit in front, with Reviews, Kit and Features in the strip.
    pub fn mock_cockpit(jobs: Entity<JobsScreen>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::mock_cockpit_holding(jobs, crate::features::mock::floor_library(), window, cx)
    }

    /// As [`Self::mock_cockpit`], with the feature library the Cockpit's floor draws given.
    pub fn mock_cockpit_holding(jobs: Entity<JobsScreen>, library: ipc::FeatureLibrary, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let usage = cx.new(crate::usage_page::UsageScreen::mock);
        let vitals = cx.new(|cx| crate::vitals::VitalsScreen::mock(window, cx));
        let reviews = cx.new(|cx| {
            let mut reviews = crate::reviews::ReviewsScreen::mock(window, cx);
            reviews.walk(cx);
            reviews
        });
        let kit = cx.new(|cx| crate::kit::KitScreen::mock(window, cx));
        let features = cx.new(|cx| crate::project_board::ProjectScreen::mock_holding(Some(reviews.clone()), library, window, cx));
        let design = cx.new(|cx| crate::design::DesignScreen::mock(window, cx));
        features.update(cx, |features, cx| features.with_design(design, window, cx));
        let mut this = Self::new(jobs, Front::Cockpit, Some(reviews), Some(kit), Some(features), None, window, cx);
        this.usage = Some(usage);
        this.vitals = Some(vitals);
        this.name_jobs(cx);
        this.make_home(None, window, cx);
        this
    }

    /// As [`Self::mock_reviews`], with the Usage page in front: `--mock usage-week` and its kin.
    pub fn mock_usage(jobs: Entity<JobsScreen>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self::mock_reviews(jobs, window, cx);
        this.bring(Front::Usage, window, cx);
        this
    }

    /// As [`Self::mock_reviews`], with the Vitals page in front: `--mock vitals-stall` and its kin.
    pub fn mock_vitals(jobs: Entity<JobsScreen>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self::mock_reviews(jobs, window, cx);
        this.bring(Front::Vitals, window, cx);
        this
    }

    /// As [`Self::mock_reviews`], with the Project place in front on its Design tab: `--mock design-place`.
    pub fn mock_design(jobs: Entity<JobsScreen>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self::mock_reviews(jobs, window, cx);
        this.open_design(window, cx);
        this
    }

    /// The palette's Design and `open_design`: the Project place in front, on its Design tab, where the project has one.
    fn open_design(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.features.clone() else { return };
        if !project.update(cx, |project, cx| project.show_design(window, cx)) {
            return;
        }
        self.bring(Front::Features, window, cx);
    }

    #[allow(clippy::too_many_arguments)]
    fn new(
        jobs: Entity<JobsScreen>,
        front: Front,
        reviews: Option<Entity<crate::reviews::ReviewsScreen>>,
        kit: Option<Entity<crate::kit::KitScreen>>,
        features: Option<Entity<crate::project_board::ProjectScreen>>,
        fleet: Option<&Entity<FleetConnection>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let cockpit = front == Front::Cockpit;
        let list = jobs.read(cx).list.clone();
        // Reviews reads a Job's readings of the pull requests it holds from the same list.
        if let Some(reviews) = &reviews {
            reviews.update(cx, |reviews, cx| reviews.watch_jobs(list.clone(), cx));
        }
        // The Usage page names the Jobs the list holds.
        let subs = vec![cx.observe(&list, |this, _, cx| this.name_jobs(cx))];
        let handle = window.window_handle();
        let me = cx.entity().downgrade();
        cx.set_global(Here(me.clone(), handle));
        let behind = cx.try_global::<AskedSink>().cloned();
        let drawn = reviews.as_ref().map(|reviews| reviews.downgrade());
        cx.set_global(AskedSink(Rc::new(move |asked: &Asked, cx: &mut App| {
            // Hide on a place, or its View row: his own choice for the rail, kept by Fleet. Every place has a row
            // (`rail_id`); the check keeps an id the registry lacks out of the saved text.
            if let Asked::PlaceShown { id, shown } = asked {
                let (id, shown) = (rail_id(*id), *shown);
                if crate::settings::layout::row_of("rail", id).is_some() {
                    cx.defer(move |cx| crate::hiding::set_shown("rail", id, shown, cx));
                }
            }
            // A project or a repository picked: the inbox draws only its pull requests, so it draws again once the bar has taken the pick.
            if matches!(asked, Asked::Project(_) | Asked::Repository(_) | Asked::NoProject) {
                if let Some(reviews) = drawn.clone() {
                    cx.defer(move |cx| {
                        if let Some(reviews) = reviews.upgrade() {
                            reviews.update(cx, |_, cx| cx.notify());
                        }
                    });
                }
                // In the Cockpit the window lands on the new one's home, out of the Job it had open.
                if cockpit {
                    let me = me.clone();
                    cx.defer(move |cx| {
                        let _ = handle.update(cx, |_, window, cx| {
                            if let Some(me) = me.upgrade() {
                                me.update(cx, |this, cx| this.scope_moved(window, cx));
                            }
                        });
                    });
                }
            }
            // The palette's Kit: a kind brings Kit to the front on that kind.
            if let Asked::KitAt(kind) = asked {
                let (me, kind) = (me.clone(), *kind);
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, cx| {
                        if let Some(me) = me.upgrade() {
                            me.update(cx, |this, cx| this.open_kit(Some(kind), window, cx));
                        }
                    });
                });
                return;
            }
            // The Cockpit's tab, which means more there than a place: pressed again it leaves the Job.
            if cockpit && matches!(asked, Asked::Place("cockpit")) {
                let me = me.clone();
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, cx| {
                        if let Some(me) = me.upgrade() {
                            me.update(cx, |this, cx| this.press_cockpit(window, cx));
                        }
                    });
                });
                return;
            }
            // Design is a tab of the Project place.
            if matches!(asked, Asked::Place("design")) {
                let me = me.clone();
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, cx| {
                        if let Some(me) = me.upgrade() {
                            me.update(cx, |this, cx| this.open_design(window, cx));
                        }
                    });
                });
                return;
            }
            let to = match asked {
                Asked::Place("jobs") => Some(Front::Jobs),
                Asked::Place("reviews") => Some(Front::Reviews),
                Asked::Place("kit") => Some(Front::Kit),
                Asked::Place("project") => Some(Front::Features),
                Asked::Place("usage") => Some(Front::Usage),
                Asked::Place("vitals") => Some(Front::Vitals),
                _ => None,
            };
            match to {
                Some(to) => go(&me, handle, to, cx),
                None => {
                    if let Some(behind) = &behind {
                        (behind.0)(asked, cx);
                    }
                }
            }
        })));
        let toasts = crate::toasts::Toasts::mount(fleet.cloned(), cx.entity().downgrade(), window, cx);
        let mut subs = subs;
        // ⌘V on a pull request's link, outside a text box, opens it in Reviews.
        let here = window.window_handle().window_id();
        let pasted_into = cx.entity().downgrade();
        subs.push(cx.intercept_keystrokes(move |event, window, cx| {
            let key = &event.keystroke;
            if key.key != "v" || !key.modifiers.platform || key.modifiers.alt || key.modifiers.shift || window.window_handle().window_id() != here {
                return;
            }
            if window.context_stack().iter().any(|context| context.contains(crate::keymap::TEXT_BOX)) {
                return;
            }
            let Some(me) = pasted_into.upgrade() else { return };
            let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else { return };
            let asked = match &me.read(cx).fleet {
                Some(fleet) => crate::paste_link::asked_by(&text, fleet.read(cx).held().repositories.as_deref().unwrap_or_default()),
                None => crate::paste_link::asked_by(&text, &crate::data_source::get().repositories()),
            };
            if asked.is_some() {
                open_asked(asked, cx);
                cx.stop_propagation();
            }
        }));
        let scope = scope_of(cx);
        let mut this = CockpitScreen { jobs, front, cockpit, within: cx.focus_handle(), reviews, kit, features, home: None, usage: None, vitals: None, toasts, fleet: fleet.cloned(), scope, _subs: subs };
        this.name_jobs(cx);
        this.show_places(cx);
        this
    }

    /// The Cockpit's home of blocks, on the right while no Job is open, with the keys. `fleet` is the Fleet it keeps its layout on,
    /// none on the walks'.
    fn make_home(&mut self, fleet: Option<&Entity<FleetConnection>>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.features.clone().filter(|_| self.cockpit) else { return };
        let library = project.read(cx).library_screen();
        let list = self.jobs.read(cx).list.clone();
        let blocks = match fleet {
            Some(fleet) => cx.new(|cx| crate::home::HomeScreen::live(fleet, library, list, cx)),
            None => cx.new(|cx| crate::home::HomeScreen::mock(library, list, cx)),
        };
        // A feature pressed in the System overview opens in the Features place.
        let opened = cx.subscribe_in(&blocks, window, |this, _, event: &crate::home::HomeEvent, window, cx| {
            let crate::home::HomeEvent::Feature(slug) = event;
            this.bring(Front::Features, window, cx);
            if let Some(project) = this.features.clone() {
                project.update(cx, |project, cx| project.show_feature(slug, window, cx));
            }
        });
        self._subs.push(opened);
        let keys = blocks.read(cx).keys().clone();
        self.jobs.update(cx, |jobs, cx| jobs.set_home(blocks.clone(), cx));
        self.home = Some(blocks);
        if self.front == Front::Cockpit {
            window.focus(&keys, cx);
        }
    }

    /// The Usage page names every Job the list holds by its title, ended ones too.
    fn name_jobs(&mut self, cx: &mut Context<Self>) {
        let Some(usage) = self.usage.clone() else { return };
        let list = self.jobs.read(cx).list.clone();
        let titles: std::collections::HashMap<String, String> = list.read(cx).records().iter().filter_map(|job| job.title.clone().map(|title| (job.id.as_str().to_string(), title))).collect();
        usage.update(cx, |usage, cx| usage.set_titles(&titles, cx));
    }

    /// The bar's strip says which place is in front: the bar there now, and the one the next screen opens.
    fn show_places(&mut self, cx: &mut Context<Self>) {
        let held = titlebar::live(cx).map(|bar| bar.read(cx).face.clone());
        let face = with_places(held.or_else(|| cx.try_global::<Opening>().map(|opening| opening.0.clone())).unwrap_or_else(Face::bare), self.front, self.cockpit, self.reviews.is_some(), self.kit.is_some(), self.features.is_some());
        cx.set_global(Opening(face.clone()));
        if let Some(bar) = titlebar::live(cx) {
            // Fleet's events come often: the bar draws again only when its places or the one in front changed.
            if bar.read(cx).face.places == face.places && bar.read(cx).face.here == face.here {
                return;
            }
            bar.update(cx, |bar, cx| {
                bar.face.places = face.places.clone();
                bar.face.here = face.here;
                cx.notify();
            });
        }
    }

    /// Bring a place to the front.
    pub fn bring(&mut self, to: Front, window: &mut Window, cx: &mut Context<Self>) {
        // In the Cockpit the Jobs screen is the Cockpit.
        let to = if self.cockpit && to == Front::Jobs { Front::Cockpit } else { to };
        if to == self.front || (to == Front::Reviews && self.reviews.is_none()) || (to == Front::Kit && self.kit.is_none()) || (to == Front::Features && self.features.is_none()) || (to == Front::Usage && self.usage.is_none()) || (to == Front::Vitals && self.vitals.is_none()) {
            return;
        }
        if self.front == Front::Reviews {
            if let Some(reviews) = &self.reviews {
                reviews.update(cx, |reviews, cx| reviews.leave(cx));
            }
        }
        if self.front == Front::Kit {
            if let Some(kit) = &self.kit {
                kit.update(cx, |kit, cx| kit.leave(cx));
            }
        }
        if self.front == Front::Features {
            if let Some(features) = &self.features {
                features.update(cx, |features, cx| features.leave(cx));
            }
        }
        if self.front == Front::Usage {
            if let Some(usage) = &self.usage {
                usage.update(cx, |usage, cx| usage.leave(cx));
            }
        }
        if self.front == Front::Vitals {
            if let Some(vitals) = &self.vitals {
                vitals.update(cx, |vitals, cx| vitals.leave(cx));
            }
        }
        self.front = to;
        self.show_places(cx);
        match to {
            Front::Cockpit => {
                // The home has the keys where no Job is open; with one open they stay on the list.
                let home = self.home.clone().filter(|_| self.jobs.read(cx).list.read(cx).at_home());
                let keys = match &home {
                    Some(home) => home.read(cx).keys().clone(),
                    None => self.jobs.read(cx).list.read(cx).focus_handle().clone(),
                };
                window.focus(&keys, cx);
                // Features may have been in front and left: the home reads the library and its layout again where it stands.
                if let Some(home) = &self.home {
                    home.update(cx, |home, cx| home.follow(cx));
                }
            }
            Front::Jobs => {
                let keys = self.jobs.read(cx).list.read(cx).focus_handle().clone();
                window.focus(&keys, cx);
            }
            Front::Reviews => {
                if let Some(reviews) = &self.reviews {
                    reviews.update(cx, |reviews, cx| reviews.enter(window, cx));
                }
            }
            Front::Kit => {
                if let Some(kit) = &self.kit {
                    kit.update(cx, |kit, cx| kit.enter(window, cx));
                }
            }
            Front::Features => {
                if let Some(features) = &self.features {
                    features.update(cx, |features, cx| features.enter(window, cx));
                }
            }
            Front::Usage => {
                if let Some(usage) = &self.usage {
                    usage.update(cx, |usage, cx| usage.enter(window, cx));
                }
            }
            Front::Vitals => {
                if let Some(vitals) = &self.vitals {
                    vitals.update(cx, |vitals, cx| vitals.enter(window, cx));
                }
            }
        }
        cx.notify();
    }

    /// Where he is: the place in front and, on the Jobs screen, the Job open on it. The Job is no part of another place.
    pub fn at(&self, cx: &App) -> (Front, Option<SharedString>) {
        let job = (self.front == Front::Jobs).then(|| self.jobs.read(cx).list.read(cx).opened_id()).flatten();
        (self.front, job)
    }

    /// The Job the window shows: the one open on the Jobs screen, or over the Cockpit's home.
    pub fn job_shown(&self, cx: &App) -> Option<SharedString> {
        let list = self.jobs.read(cx).list.read(cx);
        match self.front {
            Front::Jobs => list.opened_id(),
            Front::Cockpit if !list.at_home() => list.opened_id(),
            _ => None,
        }
    }

    /// The feature whose page the Features place shows, where it shows one.
    pub fn feature_shown(&self, cx: &App) -> Option<crate::features::of_path::Mapped> {
        (self.front == Front::Features).then(|| self.features.as_ref()?.read(cx).open_feature(cx)).flatten()
    }

    /// The Jobs list, whose opened Job is part of [`Self::at`].
    pub fn list(&self, cx: &App) -> Entity<crate::jobs::JobsList> {
        self.jobs.read(cx).list.clone()
    }

    /// Back or Forward to a place: it comes to the front, and on the Jobs screen the Job open there opens as no pick does,
    /// so the keys stay where `bring` put them. A Job the list no longer holds is left shut.
    pub fn restore(&mut self, front: Front, job: Option<SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        self.bring(front, window, cx);
        if front == Front::Jobs {
            let list = self.list(cx);
            let job = job.filter(|id| list.read(cx).record(id).is_some());
            list.update(cx, |list, cx| list.open_quietly(job, cx));
        }
    }

    /// The Usage page this screen holds.
    #[cfg(test)]
    pub fn usage_for_test(&self) -> Option<Entity<crate::usage_page::UsageScreen>> {
        self.usage.clone()
    }

    /// Kit in front, on a kind of its own when one is named.
    pub fn open_kit(&mut self, kind: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        self.bring(Front::Kit, window, cx);
        if let (Some(kind), Some(kit)) = (kind, &self.kit) {
            kit.update(cx, |kit, cx| kit.show_kind(kind, window, cx));
        }
    }

    /// A toast's press: the Jobs screen in front, the Job open on it.
    pub fn open_job(&mut self, job: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.bring(Front::Jobs, window, cx);
        let list = self.jobs.read(cx).list.clone();
        list.update(cx, |list, cx| {
            list.open_job(job, cx);
        });
    }

    /// A press on a review asked of him, on its toast or its banner: Reviews in front, that pull request open. A
    /// request no longer standing brings Reviews alone.
    pub fn open_review(&mut self, asked: Option<&ipc::ReviewAsked>, window: &mut Window, cx: &mut Context<Self>) {
        self.bring(Front::Reviews, window, cx);
        if let (Some(asked), Some(reviews)) = (asked, &self.reviews) {
            reviews.update(cx, |reviews, cx| reviews.open_asked(asked, window, cx));
        }
    }
}

impl CockpitScreen {
    /// Whether the home is what the Cockpit shows: no Job is open over it.
    #[cfg(test)]
    pub(crate) fn home_shown(&self, cx: &App) -> bool {
        self.front == Front::Cockpit && self.jobs.read(cx).list.read(cx).at_home()
    }

    /// Where the keys rest on the home, which has them while no Job is open: the walk stage starts there.
    pub(crate) fn home_keys(&self, cx: &App) -> Option<FocusHandle> {
        self.home.as_ref().map(|home| home.read(cx).keys().clone())
    }

    /// The Cockpit's tab: from another place it brings the Cockpit, and on it it leaves the open Job for the home.
    fn press_cockpit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.front != Front::Cockpit {
            return self.bring(Front::Cockpit, window, cx);
        }
        self.jobs.update(cx, |jobs, cx| jobs.leave_job(window, cx));
    }

    /// The title bar moved the window onto another project, a repository or No project: the Job open from the one before is
    /// left, and the Cockpit comes to the front on the new one's home. The bar settling on its first scope moves nothing.
    fn scope_moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = scope_of(cx);
        let before = std::mem::replace(&mut self.scope, now.clone());
        if before.is_none() || before == now {
            return;
        }
        self.bring(Front::Cockpit, window, cx);
        self.jobs.update(cx, |jobs, cx| {
            jobs.leave_job(window, cx);
        });
        // The floor draws the new project's plan, though the bar was drawn after the floor first followed it.
        if let Some(project) = &self.features {
            let library = project.read(cx).library_screen();
            library.update(cx, |library, cx| library.follow_bar(cx));
        }
    }
}

/// What a link is decided with: whether `features.deepLinks` is on and the repositories Fleet serves, each `None`
/// until Fleet has said. `None` where the screen is not up yet, or has no Fleet to read.
pub fn link_state(cx: &App) -> Option<(Option<bool>, Option<Vec<ipc::RepositorySummary>>)> {
    let screen = cx.try_global::<Here>()?.0.upgrade()?;
    let fleet = screen.read(cx).fleet.clone()?;
    let held = fleet.read(cx).held();
    Some((held.deep_links, held.repositories.clone()))
}

/// The Fleet a link is linked through, where the screen has one.
pub fn link_fleet(cx: &App) -> Option<Entity<FleetConnection>> {
    cx.try_global::<Here>()?.0.upgrade()?.read(cx).fleet.clone()
}

impl CockpitScreen {
    /// A ready review: the pull request in Reviews, on Review comments.
    pub fn open_review_findings(&mut self, asked: &ipc::ReviewAsked, window: &mut Window, cx: &mut Context<Self>) {
        self.bring(Front::Reviews, window, cx);
        if let Some(reviews) = &self.reviews {
            reviews.update(cx, |reviews, cx| reviews.open_asked_findings(asked, window, cx));
        }
    }
}

/// A banner's press on a ready review: [`CockpitScreen::open_review_findings`] from outside the screen.
pub fn open_findings(asked: ipc::ReviewAsked, cx: &mut App) {
    let Some(Here(me, handle)) = cx.try_global::<Here>().map(|here| Here(here.0.clone(), here.1)) else { return };
    cx.defer(move |cx| {
        let _ = handle.update(cx, |_, window, cx| {
            let _ = me.update(cx, |this, cx| this.open_review_findings(&asked, window, cx));
        });
    });
}

impl CockpitScreen {
    /// A pull request under a component's Changes: Reviews in front, on its page.
    pub fn open_change(&mut self, change: crate::design::model::Change, window: &mut Window, cx: &mut Context<Self>) {
        self.bring(Front::Reviews, window, cx);
        if let Some(reviews) = &self.reviews {
            reviews.update(cx, |reviews, cx| reviews.open_merged(&change, window, cx));
        }
    }

    /// A proposed component's Needs you row: the Project place in front, on that component's page in the Design tab. A component
    /// of another project moves the window onto that project, and the window stays on the page rather than the project's home.
    pub fn open_component(&mut self, project: String, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(place) = self.features.clone() else { return };
        if let Some(bar) = titlebar::live(cx) {
            let face = &bar.read(cx).face;
            let at = face.projects.iter().position(|one| &*one.id == project).filter(|_| face.scoped_project() != Some(project.as_str()));
            if let Some(at) = at {
                bar.update(cx, |bar, cx| bar.scope_to(Some(at), None, cx));
                self.scope = scope_of(cx);
            }
        }
        self.bring(Front::Features, window, cx);
        place.update(cx, |place, cx| place.open_component(&name, window, cx));
    }
}

/// A press on a proposed component's Needs you row: [`CockpitScreen::open_component`] from outside the screen.
pub fn open_component(project: String, name: String, cx: &mut App) {
    let Some(Here(me, handle)) = cx.try_global::<Here>().map(|here| Here(here.0.clone(), here.1)) else { return };
    cx.defer(move |cx| {
        let _ = handle.update(cx, |_, window, cx| {
            let _ = me.update(cx, |this, cx| this.open_component(project, name, window, cx));
        });
    });
}

/// A press on a pull request on the Design place: [`CockpitScreen::open_change`] from outside the screen.
pub fn open_change(change: crate::design::model::Change, cx: &mut App) {
    let Some(Here(me, handle)) = cx.try_global::<Here>().map(|here| Here(here.0.clone(), here.1)) else { return };
    cx.defer(move |cx| {
        let _ = handle.update(cx, |_, window, cx| {
            let _ = me.update(cx, |this, cx| this.open_change(change, window, cx));
        });
    });
}

/// A banner's press on a review asked of him: [`CockpitScreen::open_review`] from outside the screen.
pub fn open_asked(asked: Option<ipc::ReviewAsked>, cx: &mut App) {
    let Some(Here(me, handle)) = cx.try_global::<Here>().map(|here| Here(here.0.clone(), here.1)) else { return };
    cx.defer(move |cx| {
        let _ = handle.update(cx, |_, window, cx| {
            let _ = me.update(cx, |this, cx| this.open_review(asked.as_ref(), window, cx));
        });
    });
}

fn go(me: &WeakEntity<CockpitScreen>, handle: AnyWindowHandle, to: Front, cx: &mut App) {
    let me = me.clone();
    cx.defer(move |cx| {
        let _ = handle.update(cx, |_, window, cx| {
            if let Some(me) = me.upgrade() {
                me.update(cx, |this, cx| this.bring(to, window, cx));
            }
        });
    });
}

impl Render for CockpitScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = match self.front {
            Front::Jobs | Front::Cockpit => self.jobs.clone().into_any_element(),
            Front::Reviews => {
                let title = crate::chrome::title_row(window, cx);
                let reviews = self.reviews.clone().map(|reviews| reviews.into_any_element());
                div().size_full().flex().flex_col().bg(cx.look().color(token::BG_BASE)).child(title).child(div().flex_1().min_h_0().children(reviews)).into_any_element()
            }
            Front::Kit => {
                let title = crate::chrome::title_row(window, cx);
                let kit = self.kit.clone().map(|kit| kit.into_any_element());
                div().size_full().flex().flex_col().bg(cx.look().color(token::BG_BASE)).child(title).child(div().flex_1().min_h_0().children(kit)).into_any_element()
            }
            Front::Features => {
                let title = crate::chrome::title_row(window, cx);
                let features = self.features.clone().map(|features| features.into_any_element());
                div().size_full().flex().flex_col().bg(cx.look().color(token::BG_BASE)).child(title).child(div().flex_1().min_h_0().children(features)).into_any_element()
            }
            Front::Usage => {
                let title = crate::chrome::title_row(window, cx);
                let usage = self.usage.clone().map(|usage| usage.into_any_element());
                div().size_full().flex().flex_col().bg(cx.look().color(token::BG_BASE)).child(title).child(div().flex_1().min_h_0().children(usage)).into_any_element()
            }
            Front::Vitals => {
                let title = crate::chrome::title_row(window, cx);
                let vitals = self.vitals.clone().map(|vitals| vitals.into_any_element());
                div().size_full().flex().flex_col().bg(cx.look().color(token::BG_BASE)).child(title).child(div().flex_1().min_h_0().children(vitals)).into_any_element()
            }
        };
        // ⌘K and the bar's search open the Jobs screen's palette over whichever place is in front; the Jobs screen
        // draws it itself.
        let palette = !matches!(self.front, Front::Jobs | Front::Cockpit);
        let palette = palette.then(|| self.jobs.read(cx).palette().clone());
        div()
            .id(SharedString::from("cockpit-screen"))
            .track_focus(&self.within)
            .size_full()
            .child(shown).child(self.toasts.clone()).children(palette)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Role, TestAppContext, VisualTestContext};

    use super::*;
    use crate::jobs::JobsList;
    use crate::labels::LabelBook;

    fn ready(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
            crate::keymap::install(&crate::keymap::Rebinding::default(), cx);
            crate::titlebar::bind(cx);
            crate::hand_in_screens(cx);
        });
    }

    fn jobs_screen(window: &mut Window, cx: &mut App) -> Entity<JobsScreen> {
        let records = crate::mock::jobs("jobs-many").expect("the fixture decodes");
        let list = cx.new(|cx| JobsList::mock(&records, cx));
        cx.new(|cx| JobsScreen::new(list, None, window, cx))
    }

    #[gpui::test]
    fn the_palette_opens_over_settings_and_esc_shuts_the_palette_alone(cx: &mut TestAppContext) {
        ready(cx);
        let (screen, cx) = cx.add_window_view(|window, cx| {
            let jobs = jobs_screen(window, cx);
            let held = cx.new(|cx| CockpitScreen::mock_behind(jobs, window, cx));
            crate::settings::SettingsScreen::mock(held.into(), window, cx)
        });
        cx.run_until_parked();
        let settings = screen.read_with(cx, |screen, _| screen.overlay.clone());
        cx.simulate_keystrokes("cmd-,");
        cx.run_until_parked();
        assert!(settings.read_with(cx, |settings, _| settings.open), "⌘, opens Settings");
        let keys = cx.update(|window, cx| window.focused(cx)).expect("Settings holds the keys");
        cx.simulate_keystrokes("cmd-k");
        cx.run_until_parked();
        assert!(cx.update(|_, cx| crate::palette::is_up(cx)), "⌘K opens the palette over Settings");
        assert!(cx.update(|window, cx| cx.default_global::<LabelBook>().find(window.window_handle().window_id(), Role::Dialog, "Command palette").is_some()), "the palette is drawn over Settings");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(!cx.update(|_, cx| crate::palette::is_up(cx)));
        assert!(settings.read_with(cx, |settings, _| settings.open), "Esc on the palette leaves Settings open");
        assert!(cx.update(|window, _| keys.is_focused(window)), "the keys go back into Settings");
    }

    fn redraw(cx: &mut VisualTestContext) {
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    }

    fn drawn(cx: &mut VisualTestContext, role: Role, name: &str) -> Option<gpui::Bounds<gpui::Pixels>> {
        cx.update(|window, cx| cx.try_global::<LabelBook>().and_then(|book| book.find(window.window_handle().window_id(), role, name)).map(|one| one.bounds))
    }

    fn entered(screen: &Entity<CockpitScreen>, cx: &mut VisualTestContext) -> bool {
        screen.read_with(cx, |screen, cx| screen.features.as_ref().expect("the screen holds the Project place").read(cx).entered(cx))
    }

    #[test]
    fn project_is_a_place_of_its_own_after_jobs_and_may_be_hidden() {
        let face = with_places(Face::bare(), Front::Jobs, false, true, true, true);
        let ids: Vec<_> = face.places.iter().map(|place| place.id).collect();
        assert_eq!(ids, ["jobs", "project", "reviews", "kit"], "Project is the second place here, after Jobs");
        let place = face.places.iter().find(|place| place.id == "project").expect("a place");
        assert_eq!((place.label, place.glyph, place.shown, place.hideable), ("Project", "layout-dashboard", true, true));
        assert!(face.may_hide("project"));
        assert_eq!(with_places(Face::bare(), Front::Jobs, false, true, true, false).places.len(), 3, "a screen without the Project place draws no place for it");
    }

    #[test]
    fn settings_layout_hides_project_from_the_strip_as_it_hides_kit() {
        let drawn_ids = |face: &Face| face.drawn_places().map(|place| place.id).collect::<Vec<_>>();
        crate::settings::layout::hold(r#"{"version":1,"rail":{"hidden":["features"]}}"#);
        let hidden = with_places(Face::bare(), Front::Jobs, false, true, true, true);
        assert_eq!(drawn_ids(&hidden), ["jobs", "reviews", "kit"]);
        // Places already in the bar are read again, so a layout saved after they were first drawn takes hold.
        crate::settings::layout::hold(r#"{"version":1,"rail":{"hidden":["kit"]}}"#);
        let swapped = with_places(hidden, Front::Jobs, false, true, true, true);
        assert_eq!(drawn_ids(&swapped), ["jobs", "project", "reviews"], "Project is back and Kit is gone");
        crate::settings::layout::hold("");
        assert_eq!(drawn_ids(&with_places(swapped, Front::Jobs, false, true, true, true)), ["jobs", "project", "reviews", "kit"]);
    }

    #[gpui::test]
    fn project_is_a_tab_named_project_and_a_press_brings_it_to_the_front_and_its_features_tab_reads_the_library(cx: &mut TestAppContext) {
        ready(cx);
        let (screen, cx) = cx.add_window_view(|window, cx| {
            let jobs = jobs_screen(window, cx);
            CockpitScreen::mock_reviews(jobs, window, cx)
        });
        redraw(cx);
        let tab = drawn(cx, Role::Tab, "Project").expect("the strip draws Project, named as the person reads it");
        assert!(!entered(&screen, cx));
        cx.simulate_click(tab.center(), gpui::Modifiers::default());
        redraw(cx);
        assert_eq!(screen.read_with(cx, |screen, _| screen.front), Front::Features);
        assert!(entered(&screen, cx), "the screen follows Fleet once it is in front");
        assert!(drawn(cx, Role::Region, "Needs you").is_some(), "the place opens on its Dashboard");
        let features = drawn(cx, Role::Tab, "Features").expect("the Project place draws its Features tab");
        cx.simulate_click(features.center(), gpui::Modifiers::default());
        redraw(cx);
        assert!(drawn(cx, Role::ListBoxOption, "Start a Job").is_some(), "the library's features are drawn, each named");
    }

    #[gpui::test]
    fn another_place_taking_the_front_has_project_leave(cx: &mut TestAppContext) {
        ready(cx);
        let (screen, cx) = cx.add_window_view(|window, cx| {
            let jobs = jobs_screen(window, cx);
            CockpitScreen::mock_reviews(jobs, window, cx)
        });
        redraw(cx);
        cx.update(|window, cx| screen.update(cx, |screen, cx| screen.bring(Front::Features, window, cx)));
        assert!(entered(&screen, cx));
        cx.update(|window, cx| screen.update(cx, |screen, cx| screen.bring(Front::Kit, window, cx)));
        assert!(!entered(&screen, cx), "Kit in front, Project stops following Fleet");
        cx.update(|window, cx| screen.update(cx, |screen, cx| screen.bring(Front::Features, window, cx)));
        cx.update(|window, cx| screen.update(cx, |screen, cx| screen.bring(Front::Jobs, window, cx)));
        assert!(!entered(&screen, cx), "so does Jobs in front");
    }

    #[gpui::test]
    fn command_2_is_project_with_jobs_before_it_and_reviews_and_kit_after(cx: &mut TestAppContext) {
        ready(cx);
        let (screen, cx) = cx.add_window_view(|window, cx| {
            let jobs = jobs_screen(window, cx);
            CockpitScreen::mock_reviews(jobs, window, cx)
        });
        redraw(cx);
        cx.simulate_keystrokes("cmd-2");
        redraw(cx);
        assert_eq!(screen.read_with(cx, |screen, _| screen.front), Front::Features);
        cx.simulate_keystrokes("cmd-4");
        redraw(cx);
        assert_eq!(screen.read_with(cx, |screen, _| screen.front), Front::Kit, "the places after it take the digits after it");
        assert!(!entered(&screen, cx));
    }

    #[gpui::test]
    fn a_live_cockpit_reads_the_library_its_homes_floor_plan_draws(cx: &mut TestAppContext) {
        ready(cx);
        let (screen, cx) = cx.add_window_view(|window, cx| {
            let jobs = jobs_screen(window, cx);
            let fleet = cx.new(crate::fleet::FleetConnection::idle);
            CockpitScreen::live(jobs, &fleet, window, cx)
        });
        let not_read = |screen: &Entity<CockpitScreen>, cx: &mut VisualTestContext| {
            screen.read_with(cx, |screen, cx| screen.features.as_ref().and_then(|features| features.read(cx).not_read(cx)))
        };
        assert_eq!(not_read(&screen, cx).as_deref(), Some("Fleet is not connected"), "the home's floor plan draws the library, so it is read at once, and an idle Fleet says so");
        cx.update(|window, cx| screen.update(cx, |screen, cx| screen.bring(Front::Features, window, cx)));
        assert_eq!(not_read(&screen, cx).as_deref(), Some("Fleet is not connected"), "the Project place reads the same library");
    }

    const PASTED: &str = "https://forge.example/acme-labs/sample-api/pull/41";

    #[gpui::test]
    fn pasting_a_pull_request_link_outside_a_text_box_opens_reviews(cx: &mut TestAppContext) {
        ready(cx);
        let (screen, cx) = cx.add_window_view(|window, cx| {
            let jobs = jobs_screen(window, cx);
            CockpitScreen::mock_reviews(jobs, window, cx)
        });
        cx.run_until_parked();
        assert_eq!(screen.read_with(cx, |screen, _| screen.front), Front::Jobs);
        cx.update(|_, cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string(PASTED.to_string())));
        cx.simulate_keystrokes("cmd-v");
        cx.run_until_parked();
        assert_eq!(screen.read_with(cx, |screen, _| screen.front), Front::Reviews);
    }

    #[gpui::test]
    fn pasting_a_pull_request_link_into_a_text_box_stays_the_boxs(cx: &mut TestAppContext) {
        ready(cx);
        let (screen, cx) = cx.add_window_view(|window, cx| {
            let records = crate::mock::jobs("jobs-many").expect("the fixture decodes");
            let list = cx.new(|cx| JobsList::mock(&records, cx));
            let threads = crate::mock::threads("job-view").expect("the threads decode");
            let jobs = cx.new(|cx| JobsScreen::new(list, Some(threads), window, cx));
            CockpitScreen::mock_reviews(jobs, window, cx)
        });
        let (list, area) = screen.read_with(cx, |screen, cx| (screen.jobs.read(cx).list.clone(), screen.jobs.read(cx).area().cloned().expect("the Job view is handed in")));
        list.update(cx, |list, cx| list.open("mock-04".into(), cx));
        redraw(cx);
        // The open Job's message box takes the keys.
        cx.update(|window, cx| area.to_composer(window, cx));
        redraw(cx);
        cx.update(|_, cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string(PASTED.to_string())));
        cx.simulate_keystrokes("cmd-v");
        cx.run_until_parked();
        assert_eq!(screen.read_with(cx, |screen, _| screen.front), Front::Jobs, "the field took the paste");
    }

    // -- the Cockpit ---------------------------------------------------------------------------------------------

    fn cockpit_screen(cx: &mut TestAppContext) -> (Entity<CockpitScreen>, &mut VisualTestContext) {
        ready(cx);
        let (screen, cx) = cx.add_window_view(|window, cx| {
            let records = crate::mock::jobs("jobs-many").expect("the fixture decodes");
            let list = cx.new(|cx| JobsList::mock(&records, cx));
            let threads = crate::mock::threads("job-view").expect("the threads decode");
            let jobs = cx.new(|cx| JobsScreen::new(list, Some(threads), window, cx));
            CockpitScreen::mock_cockpit(jobs, window, cx)
        });
        redraw(cx);
        (screen, cx)
    }

    fn home(screen: &Entity<CockpitScreen>, cx: &mut VisualTestContext) -> bool {
        screen.read_with(cx, |screen, cx| screen.home_shown(cx))
    }

    fn open_first(screen: &Entity<CockpitScreen>, cx: &mut VisualTestContext) {
        let row = drawn(cx, Role::Row, "Fix the merge line freshness chip").expect("the Job's row is drawn");
        cx.simulate_click(row.center(), gpui::Modifiers::default());
        redraw(cx);
        assert!(!home(screen, cx), "the Job is open over the home");
    }

    #[test]
    fn the_cockpit_strip_is_cockpit_project_reviews_and_kit_with_no_jobs_place() {
        let held = Face::bare();
        let face = with_places(held, Front::Cockpit, true, true, true, true);
        let ids: Vec<_> = face.places.iter().map(|place| place.id).collect();
        assert_eq!(ids, ["cockpit", "project", "reviews", "kit"]);
        assert_eq!((face.places[0].label, face.here), ("Cockpit", Some("cockpit")));
        // A bar that already holds Jobs, as the walk's mock bar does, loses it.
        let before = with_places(Face::bare(), Front::Jobs, false, true, true, true);
        let after = with_places(before, Front::Cockpit, true, true, true, true);
        assert_eq!(after.places.iter().map(|place| place.id).collect::<Vec<_>>(), ["cockpit", "project", "reviews", "kit"]);
    }

    #[gpui::test]
    fn the_cockpit_is_the_front_with_its_own_tab_and_the_home_at_its_right(cx: &mut TestAppContext) {
        let (screen, cx) = cockpit_screen(cx);
        assert_eq!(screen.read_with(cx, |screen, _| screen.front), Front::Cockpit);
        assert!(home(&screen, cx), "no Job is open: the home is at the right");
        assert!(drawn(cx, Role::Tab, "Cockpit").is_some(), "the strip draws the Cockpit");
        assert!(drawn(cx, Role::Tab, "Jobs").is_none(), "Jobs is no tab of its own");
        assert!(drawn(cx, Role::Region, "Needs you").is_some(), "the home draws its blocks");
        let keys = screen.read_with(cx, |screen, cx| screen.home.as_ref().expect("a home").read(cx).keys().clone());
        assert!(cx.update(|window, _| keys.is_focused(window)), "the home has the keys");
    }

    #[gpui::test]
    fn the_cockpit_tab_pressed_again_leaves_the_open_job_for_the_home(cx: &mut TestAppContext) {
        let (screen, cx) = cockpit_screen(cx);
        open_first(&screen, cx);
        let tab = drawn(cx, Role::Tab, "Cockpit").expect("the Cockpit's tab");
        cx.simulate_click(tab.center(), gpui::Modifiers::default());
        redraw(cx);
        assert!(home(&screen, cx), "the home is back");
        assert_eq!(screen.read_with(cx, |screen, _| screen.front), Front::Cockpit);
    }

    #[gpui::test]
    fn the_cockpit_tab_from_another_place_brings_the_cockpit_and_leaves_an_open_job_open(cx: &mut TestAppContext) {
        let (screen, cx) = cockpit_screen(cx);
        open_first(&screen, cx);
        cx.update(|window, cx| screen.update(cx, |screen, cx| screen.bring(Front::Kit, window, cx)));
        redraw(cx);
        let tab = drawn(cx, Role::Tab, "Cockpit").expect("the Cockpit's tab");
        cx.simulate_click(tab.center(), gpui::Modifiers::default());
        redraw(cx);
        assert_eq!(screen.read_with(cx, |screen, _| screen.front), Front::Cockpit);
        assert!(!home(&screen, cx), "coming back to the Cockpit finds the Job as it was");
    }

    /// The Cockpit on the Jobs of the project switcher's walk, which belong to Armada and Storefront: on `jobs-many` no Job
    /// is in a project, so a bar on one leaves the list empty.
    fn cockpit_on_projects(cx: &mut TestAppContext) -> (Entity<CockpitScreen>, &mut VisualTestContext) {
        ready(cx);
        let (screen, cx) = cx.add_window_view(|window, cx| {
            let records = crate::mock::jobs("project-filter").expect("the fixture decodes");
            let list = cx.new(|cx| JobsList::mock(&records, cx));
            let threads = crate::mock::threads("project-filter").expect("the threads decode");
            let jobs = cx.new(|cx| JobsScreen::new(list, Some(threads), window, cx));
            CockpitScreen::mock_cockpit(jobs, window, cx)
        });
        redraw(cx);
        (screen, cx)
    }

    /// The window's own title bar, drawn by the Cockpit's chrome, on the mock projects (Armada, Storefront).
    fn bar_on_projects(cx: &mut VisualTestContext) -> Entity<titlebar::TitleBar> {
        let bar = cx.update(|_, cx| titlebar::live(cx)).expect("the Cockpit draws the window's bar");
        let served = crate::mock::repositories();
        bar.update(cx, |bar, cx| {
            bar.set_repositories(&served, cx);
            bar.set_projects(&served, &crate::mock::projects(), cx);
        });
        redraw(cx);
        bar
    }

    #[gpui::test]
    fn switching_project_leaves_the_open_job_and_lands_on_the_cockpit_home(cx: &mut TestAppContext) {
        let (screen, cx) = cockpit_on_projects(cx);
        let bar = bar_on_projects(cx);
        bar.update(cx, |bar, cx| bar.scope_to(Some(0), None, cx));
        redraw(cx);
        open_first(&screen, cx);
        cx.update(|window, cx| screen.update(cx, |screen, cx| screen.bring(Front::Kit, window, cx)));
        redraw(cx);
        // Kit draws the window's bar afresh: the switch is made on the bar he sees.
        let bar = bar_on_projects(cx);
        bar.update(cx, |bar, cx| bar.scope_to(Some(1), None, cx));
        redraw(cx);
        assert_eq!(screen.read_with(cx, |screen, _| screen.front), Front::Cockpit, "the Cockpit comes to the front");
        assert!(home(&screen, cx), "the Job of the project before is left for the new one's home");
    }

    #[gpui::test]
    fn a_proposed_components_row_opens_its_page_in_the_design_place_and_an_unknown_one_the_grid(cx: &mut TestAppContext) {
        ready(cx);
        let (screen, cx) = cx.add_window_view(|window, cx| {
            let jobs = jobs_screen(window, cx);
            CockpitScreen::mock_reviews(jobs, window, cx)
        });
        redraw(cx);
        cx.update(|_, cx| open_component(crate::features::mock::PROJECT.into(), "Chip".into(), cx));
        redraw(cx);
        assert_eq!(screen.read_with(cx, |screen, _| screen.front), Front::Features, "the Project place comes to the front");
        assert_eq!(component_open(&screen, cx).as_deref(), Some("Chip"), "on the component's page");
        assert!(drawn(cx, Role::Heading, "Chip").is_some(), "its name heads the page");
        cx.update(|_, cx| open_component(crate::features::mock::PROJECT.into(), "Nothing of that name".into(), cx));
        redraw(cx);
        assert_eq!(component_open(&screen, cx), None, "the page before is left");
        assert!(drawn(cx, Role::Button, "Rank").is_some(), "the grid of components is drawn");
    }

    #[gpui::test]
    fn a_component_of_another_project_moves_the_window_onto_it_and_stays_on_its_page(cx: &mut TestAppContext) {
        let (screen, cx) = cockpit_on_projects(cx);
        let bar = bar_on_projects(cx);
        bar.update(cx, |bar, cx| bar.scope_to(Some(0), None, cx));
        redraw(cx);
        cx.update(|window, cx| screen.update(cx, |screen, cx| screen.open_component("storefront".into(), "Chip".into(), window, cx)));
        redraw(cx);
        assert_eq!(bar.read_with(cx, |bar, _| bar.face.scoped_project().map(str::to_string)).as_deref(), Some("storefront"));
        assert_eq!(screen.read_with(cx, |screen, _| screen.front), Front::Features, "the switch leaves the window where the row sent it");
        assert_eq!(component_open(&screen, cx).as_deref(), Some("Chip"));
    }

    fn component_open(screen: &Entity<CockpitScreen>, cx: &mut VisualTestContext) -> Option<String> {
        screen.read_with(cx, |screen, cx| screen.features.as_ref().expect("the screen holds the Project place").read(cx).component_open(cx))
    }

    /// The project the Cockpit's floor draws for.
    fn floor_project(screen: &Entity<CockpitScreen>, cx: &mut VisualTestContext) -> Option<String> {
        screen.read_with(cx, |screen, cx| {
            let project = screen.features.clone().expect("the Cockpit holds the Project place");
            project.read(cx).library_screen().read(cx).project_shown(cx)
        })
    }

    #[gpui::test]
    fn the_floor_draws_the_project_the_title_bar_moves_to(cx: &mut TestAppContext) {
        let (screen, cx) = cockpit_on_projects(cx);
        let bar = bar_on_projects(cx);
        bar.update(cx, |bar, cx| bar.scope_to(Some(0), None, cx));
        redraw(cx);
        assert_eq!(floor_project(&screen, cx).as_deref(), Some("armada"), "the floor starts on the bar's project");
        bar.update(cx, |bar, cx| bar.scope_to(Some(1), None, cx));
        redraw(cx);
        assert_eq!(floor_project(&screen, cx).as_deref(), Some("storefront"), "the floor follows the bar to the second project");
        bar.update(cx, |bar, cx| bar.scope_to(Some(0), None, cx));
        redraw(cx);
        assert_eq!(floor_project(&screen, cx).as_deref(), Some("armada"), "and back to the first");
    }

    #[gpui::test]
    fn the_bar_settling_or_picking_the_same_project_keeps_the_open_job(cx: &mut TestAppContext) {
        let (screen, cx) = cockpit_on_projects(cx);
        let bar = bar_on_projects(cx);
        bar.update(cx, |bar, cx| bar.scope_to(Some(0), None, cx));
        redraw(cx);
        open_first(&screen, cx);
        bar.update(cx, |bar, cx| bar.scope_to(Some(0), None, cx));
        redraw(cx);
        assert!(!home(&screen, cx), "the same project picked again leaves the Job open");
    }

    #[gpui::test]
    fn command_j_on_the_cockpit_with_no_job_open_does_nothing(cx: &mut TestAppContext) {
        let (screen, cx) = cockpit_screen(cx);
        cx.simulate_keystrokes("cmd-j");
        redraw(cx);
        assert_eq!(screen.read_with(cx, |screen, _| screen.front), Front::Cockpit, "no other screen is switched to");
        assert!(home(&screen, cx), "no Job is opened");
    }

    #[gpui::test]
    fn command_j_with_a_job_open_keeps_the_job_open(cx: &mut TestAppContext) {
        let (screen, cx) = cockpit_screen(cx);
        open_first(&screen, cx);
        cx.simulate_keystrokes("cmd-j");
        redraw(cx);
        assert!(!home(&screen, cx), "the Job stays open");
        assert_eq!(screen.read_with(cx, |screen, _| screen.front), Front::Cockpit);
    }
}
