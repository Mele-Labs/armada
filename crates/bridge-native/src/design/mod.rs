//! The Design place: a project's components, each drawn live on fixture data. Needs your review first, the components a Job proposed
//! that wait for his Approve, then the library's blocks, cards and parts three across. A press or Enter opens a component's
//! page: its states drawn live three to a row, the features that use it, its files, tokens and last change, and Approve on a proposed one.
//! It is a tab of the Project place (`project_board/mod.rs`), which the palette's Design and `open_design` bring up, and a
//! feature's page names the components it uses. Fixtures only (`mock.rs`): the live app does not mount it until Fleet has the
//! route.

mod mock;
pub mod model;
mod view;
pub mod walk;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{prelude::*, AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Global, KeyDownEvent, ScrollHandle, Subscription, Window};
use gpui_component::input::{InputEvent, InputState};

use crate::dropdown::{Dropdown, Entry, Picked, Row};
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
pub struct Opener(pub Rc<dyn Fn(&'static str, &mut Window, &mut App)>);

impl Global for Opener {}

/// What the place asks of the one that holds it.
pub enum DesignEvent {
    /// A Used in chip pressed: the feature of this slug opens in the catalog.
    Feature(&'static str),
}

/// The page's buttons, in Tab's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Press {
    Back,
    AskForChanges,
    Approve,
}

pub struct DesignScreen {
    pub within: FocusHandle,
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
    /// Where the project's pull requests are, a number after it naming one: none until Fleet says.
    pulls: Option<String>,
    /// The folder of the repository its files are in, where Fleet has said which it is: none on the fixtures.
    root: Option<std::path::PathBuf>,
    /// The paths pressed on the fixtures, which open nothing there.
    #[allow(dead_code)] // Written by a press on the fixtures; the checks of a press read it.
    opened: Vec<String>,
    /// Each block page a card draws, by its document's title.
    pages: HashMap<&'static str, AnyView>,
    rank: Entity<Rank>,
    scroll: ScrollHandle,
    page_scroll: ScrollHandle,
    _subs: Vec<Subscription>,
}

impl DesignScreen {
    /// On the fixtures' components.
    pub fn mock(window: &mut Window, cx: &mut Context<Self>) -> Self {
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
            let title: &'static str = Box::leak(document.title.clone().into_boxed_str());
            (title, crate::job_view::miniature(&format!("design:{title}"), document, window, cx))
        });
        let pages = pages.collect();
        let components = mock::components();
        cx.set_global(Mounted(components.clone()));
        let most = components.iter().map(|component| component.used_in.len()).max().unwrap_or(0);
        let most_files = components.iter().map(|component| component.files.len()).max().unwrap_or(0);
        let rank = cx.new(|cx| Rank::new("Rank", mock::rank_items(), cx));
        DesignScreen {
            within: cx.focus_handle(),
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
            pulls: Some(mock::PULLS.to_string()),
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

    /// A Used in chip pressed: the feature's page, in the catalog.
    pub(crate) fn open_feature(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(used) = self.open.and_then(|open| self.components[open].used_in.get(at)) {
            cx.emit(DesignEvent::Feature(used.slug));
        }
    }

    /// A file pressed: the app macOS names for it opens it, from the repository's root. On the fixtures there is no root, and the
    /// path is only noted.
    pub(crate) fn open_file(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(path) = self.open.and_then(|open| self.components[open].files.get(at)).map(|file| file.path) else { return };
        let Some(root) = self.root.clone() else {
            self.opened.push(path.to_string());
            return;
        };
        let full = root.join(path);
        cx.background_executor()
            .spawn(async move {
                let _ = std::process::Command::new("open").arg(full).status();
            })
            .detach();
    }

    /// A pull request under Changes pressed: its page on the forge opens in the browser.
    pub(crate) fn open_change(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(change) = self.open.and_then(|open| self.components[open].changes.get(at)) else { return };
        if let Some(pulls) = &self.pulls {
            cx.open_url(&format!("{pulls}/{}", change.number));
        }
    }

    pub(crate) fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.take().is_some() {
            self.to_cards(window, cx);
        }
    }

    /// Approve on fixtures: the component joins the library.
    pub(crate) fn approve(&mut self, cx: &mut Context<Self>) {
        let Some(at) = self.open else { return };
        self.components[at].standing = Standing::Library;
        cx.set_global(Mounted(self.components.clone()));
        cx.notify();
    }

    /// Ask for changes on fixtures: the Job's card says so, and it waits for the Job's next take.
    pub(crate) fn ask_for_changes(&mut self, cx: &mut Context<Self>) {
        let Some(at) = self.open else { return };
        if let Standing::Proposed { changes_asked, .. } = &mut self.components[at].standing {
            *changes_asked = true;
        }
        cx.notify();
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
        match self.open {
            Some(_) => window.focus(&self.page, cx),
            None => self.to_cards(window, cx),
        }
    }

    /// Another place in front.
    pub fn leave(&mut self, _cx: &mut Context<Self>) {
        self.menu = None;
    }

    /// What a specimen draws from that is held: the block pages and the live rank.
    fn page_of(&self, specimen: Specimen) -> Option<AnyView> {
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
pub fn components_of(slug: &str, cx: &App) -> Vec<&'static str> {
    cx.try_global::<Mounted>().map(|mounted| used_by(&mounted.0, slug)).unwrap_or_default()
}

/// A component's page brought up by its name, from outside the place.
pub fn open_named(name: &'static str, window: &mut Window, cx: &mut App) {
    if let Some(opener) = cx.try_global::<Opener>().map(|opener| opener.0.clone()) {
        window.defer(cx, move |window, cx| opener(name, window, cx));
    }
}

/// Whether a mock scenario of this name opens on the Design place.
pub fn is_scenario(name: &str) -> bool {
    name == mock::SCENARIO
}
