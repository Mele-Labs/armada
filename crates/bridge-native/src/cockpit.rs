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
    /// What a project's places and chips are read from and saved through: Fleet, or the walks' own projects.
    wire: crate::new_project::wire::Wire,
    /// The chips as Customize has them, until Save keeps them with the places.
    chips: Option<ipc::ValuesSet>,
    /// A project's values as Done sent them, read in place of Fleet's until Fleet says the same.
    sent: Option<(String, ipc::ValuesSet)>,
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

/// A place's row in the layout's `rail`: the Cockpit is kept under `overview` and Jobs under `sessions`,
/// the ids saved layouts have always used. Only Jobs and Reviews are hidden by the layout; a project hides its own places.
fn rail_id(place: &'static str) -> &'static str {
    match place {
        "cockpit" => "overview",
        "jobs" => "sessions",
        other => other,
    }
}

/// The places the window holds a screen for, which a project's order is drawn from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Screens {
    /// This window is the Cockpit: Jobs is drawn as the Cockpit.
    cockpit: bool,
    reviews: bool,
    /// The Project screen, whose Dashboard and library tabs are places of their own.
    project: bool,
}

impl Screens {
    /// Whether the window draws the place: its screen is built and held here. The library's three need the feature catalog.
    fn draws(self, id: &str) -> bool {
        match id {
            "jobs" => true,
            "reviews" => self.reviews,
            "dashboard" => self.project,
            "features" | "since" | "who" => self.project && crate::switches::feature_catalog(),
            _ => false,
        }
    }
}

/// The strip's places: the project's order, each place this window has a screen for, Jobs drawn as the Cockpit where the
/// window is one. Kit, Usage, Vitals and Settings are the whole app's, reached by their keys and the palette, never a place.
fn with_places(mut face: Face, here: &'static str, screens: Screens, order: &[String]) -> Face {
    let mut places: Vec<Place> = Vec::new();
    for id in order {
        let Some(known) = crate::places::find(id).filter(|known| known.built && screens.draws(known.id)) else { continue };
        let place = match (known.id, screens.cockpit) {
            ("jobs", true) => Place { id: "cockpit", label: "Cockpit", glyph: "layout-dashboard", shown: true, hideable: false },
            _ => Place { id: known.id, label: known.label, glyph: known.glyph, shown: true, hideable: true },
        };
        if !places.iter().any(|one| one.id == place.id) {
            places.push(place);
        }
    }
    // The Cockpit is where the window starts, so an order without Jobs still draws it, first.
    if screens.cockpit && !places.iter().any(|place| place.id == "cockpit") {
        places.insert(0, Place { id: "cockpit", label: "Cockpit", glyph: "layout-dashboard", shown: true, hideable: false });
    }
    // Settings > Layout's choice for the places it has a row for, read each time the places are drawn, so a Hide kept by
    // Fleet holds after a restart. One the rail may not hide, such as the Cockpit, reads as shown.
    for place in places.iter_mut().filter(|place| matches!(place.id, "jobs" | "reviews")) {
        place.shown = !crate::settings::layout::hidden("rail", rail_id(place.id));
    }
    // `+ Place` offers each place the window draws that the bar does not hold.
    face.addable = crate::places::KNOWN
        .iter()
        .filter(|known| known.built && screens.draws(known.id))
        .filter(|known| !places.iter().any(|place| place.id == known.id || (place.id == "cockpit" && known.id == "jobs")))
        .map(|known| Place { id: known.id, label: known.label, glyph: known.glyph, shown: true, hideable: true })
        .collect();
    face.places = places;
    face.here = Some(here);
    face
}

impl CockpitScreen {
    pub fn live(jobs: Entity<JobsScreen>, fleet: &Entity<FleetConnection>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let reviews = cx.new(|cx| crate::reviews::ReviewsScreen::live(fleet, window, cx));
        let kit = cx.new(|cx| crate::kit::KitScreen::live(fleet, window, cx));
        let features = cx.new(|cx| crate::project_board::ProjectScreen::live(fleet, Some(reviews.clone()), window, cx));
        let usage = cx.new(|cx| crate::usage_page::UsageScreen::live(fleet, cx));
        let vitals = cx.new(|cx| crate::vitals::VitalsScreen::live(fleet, window, cx));
        let mut this = Self::new(jobs, Front::Cockpit, Some(reviews), Some(kit), Some(features), Some(fleet), window, cx);
        this.usage = Some(usage);
        this.vitals = Some(vitals);
        this.name_jobs(cx);
        this.make_home(Some(fleet), window, cx);
        // Where the bar already has the window on a project, it opens on that project's first page.
        if this.scope.is_some() {
            this.open_first(window, cx);
        }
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
        let mut this = Self::new(jobs, Front::Cockpit, Some(reviews), Some(kit), Some(features), None, window, cx);
        this.usage = Some(usage);
        this.vitals = Some(vitals);
        this.name_jobs(cx);
        this.make_home(None, window, cx);
        this.open_first(window, cx);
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
            // Customize: the chips loosen, and Save keeps the places and the chips once.
            if matches!(asked, Asked::Customize | Asked::PlacesDone(_)) {
                let (me, asked) = (me.clone(), asked.clone());
                cx.defer(move |cx| {
                    if let Some(me) = me.upgrade() {
                        me.update(cx, |this, cx| match asked {
                            Asked::PlacesDone(order) => this.save_customized(&order, cx),
                            _ => this.customize(cx),
                        });
                    }
                });
                return;
            }
            // The Project screen's Dashboard and library tabs, each a place of its own in the bar.
            if let Asked::Place(id @ ("dashboard" | "features" | "since" | "who")) = asked {
                let (me, id) = (me.clone(), *id);
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, cx| {
                        if let Some(me) = me.upgrade() {
                            me.update(cx, |this, cx| this.open_place(id, window, cx));
                        }
                    });
                });
                return;
            }
            let to = match asked {
                Asked::Place("jobs") => Some(Front::Jobs),
                Asked::Place("reviews") => Some(Front::Reviews),
                Asked::Place("kit") => Some(Front::Kit),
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
                None => crate::paste_link::asked_by(&text, &crate::mock::repositories()),
            };
            if asked.is_some() {
                open_asked(asked, cx);
                cx.stop_propagation();
            }
        }));
        let scope = scope_of(cx);
        let wire = match fleet {
            Some(fleet) => crate::new_project::wire::Wire::Live(fleet.clone()),
            None => crate::new_project::wire::Wire::Mock(Box::new(crate::new_project::wire::Mock::projects())),
        };
        let mut this = CockpitScreen {
            jobs,
            front,
            cockpit,
            within: cx.focus_handle(),
            reviews,
            kit,
            features,
            home: None,
            usage: None,
            vitals: None,
            toasts,
            fleet: fleet.cloned(),
            scope,
            wire,
            chips: None,
            sent: None,
            _subs: subs,
        };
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

    fn screens(&self) -> Screens {
        Screens { cockpit: self.cockpit, reviews: self.reviews.is_some(), project: self.features.is_some() }
    }

    /// The project the bar has the window on, as Fleet serves it: the walks' own where the screen has no Fleet. Values
    /// Done sent are read in place of Fleet's until Fleet says them too.
    fn project(&self, cx: &App) -> Option<ipc::Project> {
        let id = scope_of(cx)?.project?;
        let mut project = self.wire.project(&id, cx)?;
        if let Some((_, values)) = self.sent.as_ref().filter(|(sent, _)| *sent == id) {
            project.values = Some(values.clone());
        }
        Some(project)
    }

    /// Customize opened in the bar: the chips start from the project's own values.
    fn customize(&mut self, cx: &mut Context<Self>) {
        self.chips = Some(self.project(cx).and_then(|project| project.values).unwrap_or_default());
        cx.notify();
    }

    /// A chip pressed while Customize is open: switched in what Save will keep.
    fn flip_chip(&mut self, chip: crate::chips::Chip, cx: &mut Context<Self>) {
        if let Some(values) = &mut self.chips {
            let on = chip.on(values);
            chip.set(values, !on);
            cx.notify();
        }
    }

    /// Done: the bar's places as he left them, each place it did not draw kept where it stood, and the chips, saved to the
    /// project in one edit.
    fn save_customized(&mut self, bar: &[&'static str], cx: &mut Context<Self>) {
        let chips = self.chips.take();
        let Some(project) = self.project(cx) else { return self.show_places(cx) };
        let (before, first) = crate::places::of(Some(&project));
        let screens = self.screens();
        let drawn: Vec<&str> = before.iter().filter_map(|id| crate::places::find(id)).filter(|known| known.built && screens.draws(known.id)).map(|known| known.id).collect();
        let after: Vec<&str> = bar.iter().map(|id| if *id == "cockpit" { "jobs" } else { *id }).collect();
        let order = crate::places::kept_order(&before, &drawn, &after);
        let mut values = chips.or(project.values.clone()).unwrap_or_default();
        values.look.get_or_insert_with(ipc::LookSet::default).places = Some(ipc::PlacesSet { order, first });
        if project.values.as_ref() == Some(&values) {
            return self.show_places(cx);
        }
        self.sent = Some((project.id.clone(), values.clone()));
        let edit = ipc::EditProject { values: Some(values), ..ipc::EditProject::default() };
        let task = self.wire.edit_project(&project.id, edit, cx);
        cx.spawn(async move |this, cx| {
            // A refusal is told by the wire's toast; the bar goes back to what Fleet holds.
            if task.await.is_err() {
                let _ = this.update(cx, |this, cx| {
                    this.sent = None;
                    this.show_places(cx);
                    cx.notify();
                });
            }
        })
        .detach();
        self.show_places(cx);
        cx.notify();
    }

    /// The place in front, as the strip names it: one of the Project screen's tabs where that screen is in front.
    fn here(&self, cx: &App) -> &'static str {
        match (self.front, &self.features) {
            (Front::Features, Some(project)) => project.read(cx).place(),
            _ => self.front.id(),
        }
    }

    /// The bar's strip says which place is in front: the bar there now, and the one the next screen opens.
    fn show_places(&mut self, cx: &mut Context<Self>) {
        // Once Fleet holds what Save sent, Fleet's own values are read again.
        if let Some((id, values)) = &self.sent {
            if self.wire.project(id, cx).and_then(|project| project.values).as_ref() == Some(values) {
                self.sent = None;
            }
        }
        let held = titlebar::live(cx).map(|bar| bar.read(cx).face.clone());
        // While he customizes, the bar's places are his to move: Fleet's events leave them be.
        if held.as_ref().is_some_and(|face| face.customizing) {
            return;
        }
        let (order, _) = crate::places::of(self.project(cx).as_ref());
        let face = with_places(held.or_else(|| cx.try_global::<Opening>().map(|opening| opening.0.clone())).unwrap_or_else(Face::bare), self.here(cx), self.screens(), &order);
        cx.set_global(Opening(face.clone()));
        if let Some(bar) = titlebar::live(cx) {
            // Fleet's events come often: the bar draws again only when its places or the one in front changed.
            if bar.read(cx).face.places == face.places && bar.read(cx).face.here == face.here && bar.read(cx).face.addable == face.addable {
                return;
            }
            bar.update(cx, |bar, cx| {
                bar.face.places = face.places.clone();
                bar.face.addable = face.addable.clone();
                bar.face.here = face.here;
                cx.notify();
            });
        }
    }

    /// The chips row at the window's foot, on a project: the chips that are on, or while Customize is open all seven to
    /// switch. Nothing where none is on.
    fn chips_row(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        use crate::chips::Chip;
        let customizing = self.chips.is_some();
        let values = match &self.chips {
            Some(values) => values.clone(),
            None => self.project(cx)?.values.unwrap_or_default(),
        };
        let look = cx.look().clone();
        let shown: Vec<Chip> = Chip::ALL.into_iter().filter(|chip| customizing || chip.on(&values)).collect();
        if shown.is_empty() {
            return None;
        }
        let ring = look.edge(token::FOCUS_RING).map_or(look.color(token::ACCENT), |(_, colour)| colour);
        let hover = look.color(token::BG_HOVER);
        let chips = shown.into_iter().map(|chip| {
            let on = chip.on(&values);
            let (ground, ink, edge) = if on {
                (look.color(token::ACCENT_MUTED), look.color(token::ACCENT), look.color(token::ACCENT_MUTED))
            } else {
                (gpui::transparent_black(), look.color(token::FG_MUTED), look.color(token::BORDER_DEFAULT))
            };
            let said = chip.said(&values);
            let face = div()
                .id(SharedString::from(format!("chip-{}", chip.id())))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .px(look.length(token::SPACE_2))
                .py(look.length(token::SPACE_1))
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(edge)
                .bg(ground)
                .text_size(look.length(token::TEXT_2XS))
                .text_color(ink)
                .child(crate::titlebar::parts::glyph(chip.glyph(), look.length(token::SPACE_3), ink))
                .child(chip.label())
                .tooltip(crate::titlebar::parts::tip(said.clone()));
            if !customizing {
                return crate::labels::labelled(face, gpui::Role::Status, format!("{}, {said}", chip.label())).into_any_element();
            }
            let face = face
                .cursor_pointer()
                .focusable()
                .tab_stop(true)
                .focus_visible(move |style| style.border_color(ring))
                .hover(move |style| style.bg(hover))
                .on_click(cx.listener(move |this, _, _, cx| this.flip_chip(chip, cx)));
            crate::labels::labelled(face, gpui::Role::Switch, chip.label()).into_any_element()
        });
        Some(
            div()
                .flex()
                .flex_none()
                .flex_wrap()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .px(look.length(token::SPACE_3))
                .py(look.length(token::SPACE_2))
                .border_t(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .bg(look.color(token::BG_BASE))
                .children(chips)
                .into_any_element(),
        )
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

    /// A place by its id in front: the Project screen on the tab the place is.
    pub fn open_place(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        match id {
            "cockpit" | "jobs" => self.bring(Front::Jobs, window, cx),
            "reviews" => self.bring(Front::Reviews, window, cx),
            "dashboard" | "features" | "since" | "who" => {
                let Some(project) = self.features.clone() else { return };
                project.update(cx, |project, cx| project.show_place(id, window, cx));
                self.bring(Front::Features, window, cx);
                // Already in front, `bring` drew nothing: the strip lights the tab now in front.
                self.show_places(cx);
                cx.notify();
            }
            _ => {}
        }
    }

    /// The window lands on the project's first page, where its screen is built, else the first built place after it.
    fn open_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (order, first) = crate::places::of(self.project(cx).as_ref());
        let screens = self.screens();
        let id = crate::places::opening(&order, first.as_deref(), |id| screens.draws(id));
        self.open_place(id, window, cx);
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
    /// left, and the window lands on the new one's first page. The bar settling on its first scope opens its first page and
    /// leaves a Job open.
    fn scope_moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = scope_of(cx);
        let before = std::mem::replace(&mut self.scope, now.clone());
        if before == now {
            return;
        }
        if before.is_none() {
            return self.open_first(window, cx);
        }
        self.jobs.update(cx, |jobs, cx| {
            jobs.leave_job(window, cx);
        });
        self.open_first(window, cx);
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
        let chips = self.chips_row(cx);
        let shown = match chips {
            Some(chips) => div().size_full().flex().flex_col().child(div().flex_1().min_h_0().child(shown)).child(chips).into_any_element(),
            None => shown,
        };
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

    fn unsaved() -> Vec<String> {
        crate::places::UNSAVED.iter().map(|id| id.to_string()).collect()
    }

    const ALL: Screens = Screens { cockpit: false, reviews: true, project: true };

    #[test]
    fn the_bar_draws_the_projects_order_and_leaves_out_places_with_no_screen_yet() {
        let face = with_places(Face::bare(), "jobs", ALL, &unsaved());
        let ids: Vec<_> = face.places.iter().map(|place| place.id).collect();
        assert_eq!(ids, ["jobs", "dashboard", "features", "since", "who", "reviews"], "a project with none saved draws the bar from before, Project's tabs as places");
        let order: Vec<String> = crate::places::Kind::Team.places().iter().map(|id| id.to_string()).collect();
        let team = with_places(Face::bare(), "jobs", ALL, &order);
        assert_eq!(team.places.iter().map(|place| place.id).collect::<Vec<_>>(), ["reviews", "jobs", "dashboard"], "Areas, Issues, Health and Wiki wait for their screens");
        let bare = with_places(Face::bare(), "jobs", Screens { cockpit: false, reviews: false, project: false }, &unsaved());
        assert_eq!(bare.places.len(), 1, "a window without the screens draws no place for them");
    }

    #[test]
    fn settings_layout_hides_jobs_and_reviews_and_kit_is_never_a_place() {
        let drawn_ids = |face: &Face| face.drawn_places().map(|place| place.id).collect::<Vec<_>>();
        crate::settings::layout::hold(r#"{"version":1,"rail":{"hidden":["reviews"]}}"#);
        let hidden = with_places(Face::bare(), "jobs", ALL, &unsaved());
        assert_eq!(drawn_ids(&hidden), ["jobs", "dashboard", "features", "since", "who"]);
        crate::settings::layout::hold("");
        let back = with_places(hidden, "jobs", ALL, &unsaved());
        assert_eq!(drawn_ids(&back), ["jobs", "dashboard", "features", "since", "who", "reviews"], "places in the bar are read again");
        assert!(!back.places.iter().any(|place| place.id == "kit"));
    }

    #[gpui::test]
    fn dashboard_is_a_place_and_a_press_brings_project_to_the_front_and_features_reads_the_library(cx: &mut TestAppContext) {
        ready(cx);
        let (screen, cx) = cx.add_window_view(|window, cx| {
            let jobs = jobs_screen(window, cx);
            CockpitScreen::mock_reviews(jobs, window, cx)
        });
        redraw(cx);
        let tab = drawn(cx, Role::Tab, "Dashboard").expect("the strip draws Dashboard, named as the person reads it");
        assert!(!entered(&screen, cx));
        cx.simulate_click(tab.center(), gpui::Modifiers::default());
        redraw(cx);
        assert_eq!(screen.read_with(cx, |screen, _| screen.front), Front::Features);
        assert!(entered(&screen, cx), "the screen follows Fleet once it is in front");
        assert!(drawn(cx, Role::Region, "Needs you").is_some(), "the place is the Dashboard");
        let features = drawn(cx, Role::Tab, "Features").expect("the strip draws Features as a place of its own");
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
    fn done_saves_the_places_and_the_chips_in_one_edit_and_keeps_the_places_with_no_screen(cx: &mut TestAppContext) {
        ready(cx);
        // The walks' bar, on armada: Ship fast with walks, whose order names places with no screen yet.
        cx.update(|cx| cx.set_global(Opening(crate::titlebar::scenes::rest())));
        let (screen, cx) = cx.add_window_view(|window, cx| {
            let jobs = jobs_screen(window, cx);
            CockpitScreen::mock_reviews(jobs, window, cx)
        });
        redraw(cx);
        screen.update(cx, |screen, cx| {
            screen.customize(cx);
            screen.flip_chip(crate::chips::Chip::Versions, cx);
            screen.flip_chip(crate::chips::Chip::Walk, cx);
            // He moved Dashboard first and took Features out.
            screen.save_customized(&["dashboard", "jobs"], cx);
        });
        redraw(cx);
        let saved = screen.read_with(cx, |screen, cx| screen.wire.project("armada", cx)).and_then(|project| project.values).expect("saved");
        let places = saved.look.as_ref().and_then(|look| look.places.clone()).expect("places");
        assert_eq!(places.order, ["needs", "dashboard", "jobs", "walks", "previews", "design", "wiki"], "a place with no screen stays where it stood");
        assert_eq!(places.first.as_deref(), Some("needs"), "the first page is kept");
        assert_eq!(saved.versions, Some(crate::chips::VERSIONS_ON));
        assert!(!crate::chips::Chip::Walk.on(&saved), "the walk chip was on and is switched off");
        assert!(crate::chips::Chip::LandsItself.on(&saved), "a chip he left keeps its value");
        assert!(screen.read_with(cx, |screen, _| screen.chips.is_none()), "Done closes the chips");
    }

    #[gpui::test]
    fn command_digits_follow_the_projects_order(cx: &mut TestAppContext) {
        ready(cx);
        let (screen, cx) = cx.add_window_view(|window, cx| {
            let jobs = jobs_screen(window, cx);
            CockpitScreen::mock_reviews(jobs, window, cx)
        });
        redraw(cx);
        cx.simulate_keystrokes("cmd-2");
        redraw(cx);
        assert_eq!(screen.read_with(cx, |screen, _| screen.front), Front::Features);
        assert_eq!(screen.read_with(cx, |screen, cx| screen.here(cx)), "dashboard");
        cx.simulate_keystrokes("cmd-3");
        redraw(cx);
        assert_eq!(screen.read_with(cx, |screen, cx| screen.here(cx)), "features", "the places after it take the digits after it");
        cx.simulate_keystrokes("cmd-6");
        redraw(cx);
        assert_eq!(screen.read_with(cx, |screen, _| screen.front), Front::Reviews);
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
    fn the_cockpit_strip_draws_jobs_as_the_cockpit_first() {
        let cockpit = Screens { cockpit: true, ..ALL };
        let face = with_places(Face::bare(), "cockpit", cockpit, &unsaved());
        let ids: Vec<_> = face.places.iter().map(|place| place.id).collect();
        assert_eq!(ids, ["cockpit", "dashboard", "features", "since", "who", "reviews"]);
        assert_eq!((face.places[0].label, face.here), ("Cockpit", Some("cockpit")));
        let order: Vec<String> = ["reviews", "dashboard"].iter().map(|id| id.to_string()).collect();
        let without = with_places(Face::bare(), "cockpit", cockpit, &order);
        assert_eq!(without.places.iter().map(|place| place.id).collect::<Vec<_>>(), ["cockpit", "reviews", "dashboard"], "an order without Jobs still draws the Cockpit, first");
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
        bar.update(cx, |bar, cx| bar.scope_to(Some(1), None, cx));
        redraw(cx);
        assert_eq!(screen.read_with(cx, |screen, _| screen.front), Front::Reviews, "Storefront opens on its first built place");
        cx.update(|window, cx| screen.update(cx, |screen, cx| screen.bring(Front::Jobs, window, cx)));
        redraw(cx);
        open_first(&screen, cx);
        cx.update(|window, cx| screen.update(cx, |screen, cx| screen.bring(Front::Kit, window, cx)));
        redraw(cx);
        // Kit draws the window's bar afresh: the switch is made on the bar he sees.
        let bar = bar_on_projects(cx);
        bar.update(cx, |bar, cx| bar.scope_to(Some(0), None, cx));
        redraw(cx);
        assert_eq!(screen.read_with(cx, |screen, _| screen.front), Front::Cockpit, "Armada opens on Jobs, the Cockpit");
        assert!(home(&screen, cx), "the Job of the project before is left for the new one's home");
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
        // Storefront opens on Reviews, which draws the window's bar afresh.
        let bar = bar_on_projects(cx);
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
