//! The Design place: a project's components, each drawn live on fixture data. Needs your review first, the components a Job proposed
//! that wait for his Approve, then the library's blocks, cards and parts three across. A press or Enter opens a component's
//! page: its states drawn live three to a row, the features that use it, its files, tokens and last change, and Approve on a proposed one.
//! It is a tab of the Project place (`project_board/mod.rs`), which the palette's Design and `open_design` bring up, and a
//! feature's page names the components it uses. On the fixtures (`mock.rs`) or on Fleet (`live.rs`): the library is read for
//! the project on screen when the place comes to front and again after an answer, as Fleet tells nothing of a change.

mod live;
mod mock;
pub mod model;
#[cfg(test)]
mod tests;
mod view;
pub mod walk;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{prelude::*, AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Global, KeyDownEvent, ScrollHandle, Subscription, Task, Window};
use gpui_component::input::{InputEvent, InputState};

use crate::dropdown::{Dropdown, Entry, Picked, Row};
use crate::features::FeaturesScreen;
use crate::fleet::FleetConnection;
use crate::job_view::rank::Rank;
use crate::keymap::Act;
use model::{moved, shown, used_by, Component, Section, Sort, Specimen, Standing};

/// How many of a component's latest pull requests its page lists under Changes.
pub(crate) const CHANGES_SHOWN: usize = 5;

/// Set once a Design place exists in the app, so the palette offers the row that brings it up: each component's name and
/// the features that use it, which a feature's page reads.
pub struct Mounted(Vec<Component>);

impl Global for Mounted {}

/// How a component's name brings up its page, set by the place that holds the Design tab.
pub struct Opener(pub Rc<dyn Fn(&str, &mut Window, &mut App)>);

impl Global for Opener {}

/// What the place asks of the one that holds it.
pub enum DesignEvent {
    /// A Used in chip pressed: the feature of this slug opens in the catalog.
    Feature(String),
}

/// The page's buttons, in Tab's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Press {
    Back,
    AskForChanges,
    Approve,
}

/// Where the components come from.
enum Source {
    Mock,
    Live(Entity<FleetConnection>),
}

/// What his Ask for changes sends the Job with it: Fleet refuses a change asked with no words, and the page has no box for his own.
const ASKED_WORDS: &str = "Changes asked in the Design place.";

pub struct DesignScreen {
    pub within: FocusHandle,
    source: Source,
    /// The project whose library is on screen, by its id, where the place is on Fleet.
    project: Option<String>,
    /// The feature library, which titles each Used in chip, where the place is on Fleet.
    features: Option<Entity<FeaturesScreen>>,
    /// The place is in front: Fleet is read again for it.
    front: bool,
    reading: Option<Task<()>>,
    answering: Option<Task<()>>,
    components: Vec<Component>,
    /// A stop a card, by the component's place in `components`.
    cards: Vec<FocusHandle>,
    /// The card the keys were last on.
    at: usize,
    search: Entity<InputState>,
    words: String,
    sort: Sort,
    sort_stop: FocusHandle,
    /// The sort button's lower right corner, where its menu hangs.
    sort_corner: Rc<Cell<gpui::Point<gpui::Pixels>>>,
    menu: Option<(Entity<Dropdown>, Vec<Subscription>)>,
    /// The component whose page is open.
    open: Option<usize>,
    /// The page's root and its buttons.
    page: FocusHandle,
    presses: [(Press, FocusHandle); 3],
    /// A stop for each Used in chip of the open page, in order.
    used: Vec<FocusHandle>,
    /// A stop for each file of the open page, in order.
    file_stops: Vec<FocusHandle>,
    /// A stop for each pull request under Changes, in order.
    change_stops: Vec<FocusHandle>,
    /// The folder of the repository its files are in, where Fleet has said which it is: none on the fixtures.
    root: Option<std::path::PathBuf>,
    /// The paths pressed on the fixtures, which open nothing there.
    #[allow(dead_code)] // Written by a press on the fixtures; the checks of a press read it.
    opened: Vec<String>,
    /// Each block page a card draws, by its document's title.
    pages: HashMap<String, AnyView>,
    rank: Entity<Rank>,
    scroll: ScrollHandle,
    page_scroll: ScrollHandle,
    _subs: Vec<Subscription>,
}

impl DesignScreen {
    /// On the fixtures' components.
    pub fn mock(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(Source::Mock, mock::components(), None, window, cx)
    }

    /// On Fleet: the library of the project given by `set_project`, with each feature a component is used in titled from the
    /// feature library `features` holds.
    pub fn live(fleet: &Entity<FleetConnection>, features: Entity<FeaturesScreen>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self::build(Source::Live(fleet.clone()), Vec::new(), Some(features.clone()), window, cx);
        // A title the feature library gains or changes is drawn on the chips at once; the library's own reads are what moves it.
        this._subs.push(cx.observe(&features, |this, _, cx| this.retitle(cx)));
        this
    }

    fn build(source: Source, components: Vec<Component>, features: Option<Entity<FeaturesScreen>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a component"));
        let subs = vec![cx.subscribe_in(&search, window, |this, state, event: &InputEvent, window, cx| match event {
            InputEvent::Change => {
                let words = state.read(cx).value().to_string();
                if words != this.words {
                    this.words = words;
                    cx.notify();
                }
            }
            InputEvent::PressEnter { .. } => this.to_cards(window, cx),
            _ => {}
        })];
        let pages = mock::documents().into_iter().map(|document| {
            let title = document.title.clone();
            let view = crate::job_view::miniature(&format!("design:{title}"), document, window, cx);
            (title, view)
        });
        let pages = pages.collect();
        cx.set_global(Mounted(components.clone()));
        let most = components.iter().map(|component| component.used_in.len()).max().unwrap_or(0);
        let most_files = components.iter().map(|component| component.files.len()).max().unwrap_or(0);
        let rank = cx.new(|cx| Rank::new("Rank", mock::rank_items(), cx));
        DesignScreen {
            within: cx.focus_handle(),
            source,
            project: None,
            features,
            front: false,
            reading: None,
            answering: None,
            cards: components.iter().map(|_| cx.focus_handle().tab_stop(true)).collect(),
            components,
            at: 0,
            search,
            words: String::new(),
            sort: Sort::Kind,
            sort_stop: cx.focus_handle().tab_stop(true),
            sort_corner: Rc::default(),
            menu: None,
            open: None,
            page: cx.focus_handle(),
            presses: [(Press::Back, cx.focus_handle().tab_stop(true)), (Press::AskForChanges, cx.focus_handle().tab_stop(true)), (Press::Approve, cx.focus_handle().tab_stop(true))],
            used: (0..most).map(|_| cx.focus_handle().tab_stop(true)).collect(),
            file_stops: (0..most_files).map(|_| cx.focus_handle().tab_stop(true)).collect(),
            change_stops: (0..CHANGES_SHOWN).map(|_| cx.focus_handle().tab_stop(true)).collect(),
            root: None,
            opened: Vec::new(),
            pages,
            rank,
            scroll: ScrollHandle::new(),
            page_scroll: ScrollHandle::new(),
            _subs: subs,
        }
    }

    fn sections(&self) -> Vec<(Section, Vec<usize>)> {
        shown(&self.components, &self.words, self.sort)
    }

    /// The keys on the card they were last on, or the first card shown where that one is not.
    fn to_cards(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let sections = self.sections();
        let shown: Vec<usize> = sections.iter().flat_map(|(_, cards)| cards.iter().copied()).collect();
        if !shown.contains(&self.at) {
            match shown.first() {
                Some(first) => self.at = *first,
                None => return window.focus(&self.within, cx),
            }
        }
        window.focus(&self.cards[self.at], cx);
        cx.notify();
    }

    fn card_now(&self, window: &Window) -> Option<usize> {
        self.cards.iter().position(|card| card.is_focused(window))
    }

    pub(crate) fn open(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.at = at;
        self.open = Some(at);
        self.page_scroll = ScrollHandle::new();
        window.focus(&self.page, cx);
        cx.notify();
    }

    /// The page of the component of this name, from a feature's page.
    pub(crate) fn open_named(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.words.clear();
        self.search.update(cx, |search, cx| search.set_value("", window, cx));
        if let Some(at) = self.components.iter().position(|component| component.name == name) {
            self.open(at, window, cx);
        }
    }

    /// The page of the component of this name, from a Needs you row. On Fleet a component the place does not hold yet is read
    /// for first, and the grid stays where Fleet holds none of that name.
    pub(crate) fn open_asked(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open = None;
        let held = self.components.iter().any(|component| component.name == name);
        let asked = match &self.source {
            Source::Live(fleet) if !held => fleet.read(cx).held().port().zip(self.project.clone()),
            _ => None,
        };
        let Some((port, project)) = asked else { return self.open_or_cards(name, window, cx) };
        self.to_cards(window, cx);
        let task = live::library(port, &project, cx);
        let name = name.to_string();
        self.reading = Some(cx.spawn_in(window, async move |this, cx| {
            let read = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.project.as_deref() != Some(project.as_str()) {
                    return;
                }
                if let Ok(library) = read {
                    this.took(&library, cx);
                }
                this.open_or_cards(&name, window, cx);
            });
        }));
    }

    /// The name of the component whose page is open.
    #[cfg(test)]
    pub(crate) fn opened(&self) -> Option<&str> {
        self.open.map(|at| self.components[at].name.as_str())
    }

    fn open_or_cards(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_named(name, window, cx);
        if self.open.is_none() {
            self.to_cards(window, cx);
        }
    }

    /// A Used in chip pressed: the feature's page, in the catalog.
    pub(crate) fn open_feature(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(used) = self.open.and_then(|open| self.components[open].used_in.get(at)) {
            cx.emit(DesignEvent::Feature(used.slug.clone()));
        }
    }

    /// A file pressed: the app macOS names for it opens it, from the repository's root. On the fixtures there is no root, and the
    /// path is only noted.
    pub(crate) fn open_file(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(path) = self.open.and_then(|open| self.components[open].files.get(at)).map(|file| file.path.clone()) else { return };
        let Some(root) = self.root.clone() else {
            self.opened.push(path);
            return;
        };
        let full = root.join(path);
        cx.background_executor()
            .spawn(async move {
                let _ = std::process::Command::new("open").arg(full).status();
            })
            .detach();
    }

    /// A pull request under Changes pressed: its page opens in Reviews.
    /// A live project's change opens only where Fleet named its forge repository; a project with no remote has none, so
    /// its row is drawn without a press. The fixtures name none and open from what Reviews holds.
    pub(crate) fn opens_in_reviews(&self, change: &model::Change) -> bool {
        self.project.is_none() || !change.repository.is_empty()
    }

    pub(crate) fn open_change(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(change) = self.open.and_then(|open| self.components[open].changes.get(at)).cloned() else { return };
        if !self.opens_in_reviews(&change) {
            return;
        }
        crate::cockpit::open_change(change, cx);
    }

    pub(crate) fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.take().is_some() {
            self.to_cards(window, cx);
        }
    }

    /// Approve: the component joins the library. On Fleet the answer is sent, and the library read again.
    pub(crate) fn approve(&mut self, cx: &mut Context<Self>) {
        let Some(at) = self.open else { return };
        self.components[at].standing = Standing::Library;
        cx.set_global(Mounted(self.components.clone()));
        self.answer(at, ipc::ComponentVerdict::Approve, cx);
        cx.notify();
    }

    /// Ask for changes: the Job's card says so, and it waits for the Job's next take. On Fleet the answer is sent, and the
    /// library read again.
    pub(crate) fn ask_for_changes(&mut self, cx: &mut Context<Self>) {
        let Some(at) = self.open else { return };
        if let Standing::Proposed { changes_asked, .. } = &mut self.components[at].standing {
            *changes_asked = true;
        }
        self.answer(at, ipc::ComponentVerdict::Changes { words: ASKED_WORDS.to_string() }, cx);
        cx.notify();
    }

    /// His answer to a proposed component, sent to Fleet where the place is on it. The page shows it as answered at once, and
    /// the read after it is what Fleet holds: it puts the page back if the answer was refused.
    fn answer(&mut self, at: usize, verdict: ipc::ComponentVerdict, cx: &mut Context<Self>) {
        let Source::Live(fleet) = &self.source else { return };
        let (Some(port), Some(project)) = (fleet.read(cx).held().port(), self.project.clone()) else { return };
        let sent = ipc::AnswerComponent { project, name: self.components[at].name.clone(), verdict };
        let task = live::answer(port, &sent, cx);
        self.answering = Some(cx.spawn(async move |this, cx| {
            let _ = task.await;
            let _ = this.update(cx, |this, cx| this.read(cx));
        }));
    }

    // ---- reading Fleet -------------------------------------------------------------------------

    /// The project whose library the place shows, by its id: the one on screen in the Project place. It is read at once where the
    /// place is in front, and the last project's components are not drawn meanwhile.
    pub fn set_project(&mut self, project: Option<String>, cx: &mut Context<Self>) {
        // The fixtures are every project's, and name none.
        if self.project == project || matches!(self.source, Source::Mock) {
            return;
        }
        self.project = project;
        self.take(Vec::new(), cx);
        if self.front {
            self.read(cx);
        }
    }

    /// The library of the project, read off the main thread. A read that fails leaves what was read before.
    fn read(&mut self, cx: &mut Context<Self>) {
        let Source::Live(fleet) = &self.source else { return };
        let (Some(port), Some(project)) = (fleet.read(cx).held().port(), self.project.clone()) else { return };
        let task = live::library(port, &project, cx);
        self.reading = Some(cx.spawn(async move |this, cx| {
            let read = task.await;
            let _ = this.update(cx, |this, cx| {
                // The project moved while it was read: another read is the one that counts.
                if this.project.as_deref() != Some(project.as_str()) {
                    return;
                }
                if let Ok(library) = read {
                    this.took(&library, cx);
                }
            });
        }));
    }

    fn took(&mut self, library: &ipc::DesignLibrary, cx: &mut Context<Self>) {
        let features = self.features.clone();
        let title_of = |slug: &str| features.as_ref().and_then(|features| features.read(cx).title_of(slug));
        let components = live::components(library, &title_of, chrono::Utc::now());
        self.take(components, cx);
    }

    /// The components replaced by a read. The page left open and the card the keys were on stay on the component of their name,
    /// where the new components hold it, and a stop is made for each card, chip and file there is room for.
    fn take(&mut self, components: Vec<Component>, cx: &mut Context<Self>) {
        let place_of = |name: Option<&str>| name.and_then(|name| components.iter().position(|component| component.name == name));
        let open = place_of(self.open.map(|at| self.components[at].name.as_str()));
        let at = place_of(self.components.get(self.at).map(|component| component.name.as_str())).unwrap_or(0);
        while self.cards.len() < components.len() {
            self.cards.push(cx.focus_handle().tab_stop(true));
        }
        let (most_used, most_files) = (components.iter().map(|component| component.used_in.len()).max().unwrap_or(0), components.iter().map(|component| component.files.len()).max().unwrap_or(0));
        while self.used.len() < most_used {
            self.used.push(cx.focus_handle().tab_stop(true));
        }
        while self.file_stops.len() < most_files {
            self.file_stops.push(cx.focus_handle().tab_stop(true));
        }
        self.open = open;
        self.at = at;
        self.components = components;
        cx.set_global(Mounted(self.components.clone()));
        cx.notify();
    }

    /// The titles of the Used in chips again, from the feature library as it is now.
    fn retitle(&mut self, cx: &mut Context<Self>) {
        let Some(features) = self.features.clone() else { return };
        let mut changed = false;
        for used in self.components.iter_mut().flat_map(|component| component.used_in.iter_mut()) {
            let title = features.read(cx).title_of(&used.slug).unwrap_or_else(|| used.slug.clone());
            if used.title != title {
                used.title = title;
                changed = true;
            }
        }
        if changed {
            cx.set_global(Mounted(self.components.clone()));
            cx.notify();
        }
    }

    pub(crate) fn press(&mut self, press: Press, window: &mut Window, cx: &mut Context<Self>) {
        match press {
            Press::Back => self.back(window, cx),
            Press::AskForChanges => self.ask_for_changes(cx),
            Press::Approve => self.approve(cx),
        }
        // Its buttons go once it is answered: the keys stay on the page, on Back.
        if press != Press::Back {
            window.focus(&self.presses[0].1, cx);
        }
    }

    fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = None;
        let keys = self.search.read(cx).focus_handle(cx);
        window.focus(&keys, cx);
        cx.notify();
    }

    pub(crate) fn pick_sort(&mut self, sort: Sort, cx: &mut Context<Self>) {
        self.sort = sort;
        cx.notify();
    }

    /// The sort's menu under its button, the keys on its first choice; they come back to the button when it shuts.
    pub(crate) fn open_sort(&mut self, at: gpui::Point<gpui::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let entries = Sort::ALL.iter().map(|sort| Entry::Row(Row::new(sort.id(), sort.said()).ticked(*sort == self.sort))).collect();
        let menu = cx.new(|cx| Dropdown::new("Sort", entries, at, gpui::Anchor::TopRight, true, cx));
        let picked = cx.subscribe_in(&menu, window, |this, _, picked: &Picked, window, cx| {
            let Picked::Entry { id, .. } = picked;
            if let Some(sort) = Sort::ALL.into_iter().find(|sort| sort.id() == *id) {
                this.pick_sort(sort, cx);
            }
            this.shut_sort(window, cx);
        });
        let dismissed = cx.subscribe_in(&menu, window, |this, _, _: &gpui::DismissEvent, window, cx| this.shut_sort(window, cx));
        let keys = menu.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| window.focus(&keys, cx));
        self.menu = Some((menu, vec![picked, dismissed]));
        cx.notify();
    }

    fn shut_sort(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            window.focus(&self.sort_stop, cx);
            cx.notify();
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if crate::keymap::traverse(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        let key = event.keystroke.key.as_str();
        // The find box keeps Esc from the registry's keys: it gives the keys back to the cards and keeps the words.
        if key == "escape" && self.search.read(cx).focus_handle(cx).is_focused(window) {
            self.to_cards(window, cx);
            cx.stop_propagation();
            return;
        }
        // Enter and Space press the page's button the keys are on.
        if matches!(key, "enter" | "space") {
            if let Some((press, _)) = self.presses.iter().find(|(_, stop)| stop.is_focused(window)).map(|(press, stop)| (*press, stop.clone())) {
                self.press(press, window, cx);
                cx.stop_propagation();
            } else if let Some(at) = self.used.iter().position(|stop| stop.is_focused(window)) {
                self.open_feature(at, cx);
                cx.stop_propagation();
            } else if let Some(at) = self.file_stops.iter().position(|stop| stop.is_focused(window)) {
                self.open_file(at, cx);
                cx.stop_propagation();
            } else if let Some(at) = self.change_stops.iter().position(|stop| stop.is_focused(window)) {
                self.open_change(at, cx);
                cx.stop_propagation();
            } else if self.sort_stop.is_focused(window) {
                let at = self.sort_corner.get();
                self.open_sort(at, window, cx);
                cx.stop_propagation();
            }
        }
    }

    fn on_act(&mut self, act: &Act, window: &mut Window, cx: &mut Context<Self>) {
        match act.id {
            "design_move" if self.open.is_none() => {
                let key = ["left", "right", "up", "down"][usize::from(act.slot.min(3))];
                let from = self.card_now(window).unwrap_or(self.at);
                match moved(&self.sections(), from, key) {
                    Some(to) => {
                        self.at = to;
                        window.focus(&self.cards[to], cx);
                        cx.notify();
                    }
                    None if self.card_now(window).is_none() => self.to_cards(window, cx),
                    None => {}
                }
            }
            "design_open" if self.open.is_none() => match self.card_now(window) {
                Some(at) => self.open(at, window, cx),
                None => cx.propagate(),
            },
            "design_back" if self.open.is_some() => self.back(window, cx),
            "design_find" => self.find(window, cx),
            _ => cx.propagate(),
        }
    }

    /// Brought to the front: the keys go to the card they were last on, or the page left open.
    pub fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.front = true;
        self.read(cx);
        match self.open {
            Some(_) => window.focus(&self.page, cx),
            None => self.to_cards(window, cx),
        }
    }

    /// Another place in front.
    pub fn leave(&mut self, _cx: &mut Context<Self>) {
        self.front = false;
        self.menu = None;
    }

    /// What a specimen draws from that is held: the block pages and the live rank.
    fn page_of(&self, specimen: &Specimen) -> Option<AnyView> {
        match specimen {
            Specimen::Page(title) => self.pages.get(title).cloned(),
            Specimen::RankLive => Some(self.rank.clone().into()),
            _ => None,
        }
    }
}

impl EventEmitter<DesignEvent> for DesignScreen {}

/// Whether the app holds a Design place, so the palette can offer it.
pub fn offered(cx: &App) -> bool {
    cx.has_global::<Mounted>()
}

/// The components the feature of this slug uses, by name: none where the app holds no Design place.
pub fn components_of(slug: &str, cx: &App) -> Vec<String> {
    cx.try_global::<Mounted>().map(|mounted| used_by(&mounted.0, slug)).unwrap_or_default()
}

/// A component's page brought up by its name, from outside the place.
pub fn open_named(name: &str, window: &mut Window, cx: &mut App) {
    if let Some(opener) = cx.try_global::<Opener>().map(|opener| opener.0.clone()) {
        let name = name.to_string();
        window.defer(cx, move |window, cx| opener(&name, window, cx));
    }
}

/// Whether a mock scenario of this name opens on the Design place.
pub fn is_scenario(name: &str) -> bool {
    name == mock::SCENARIO
}
