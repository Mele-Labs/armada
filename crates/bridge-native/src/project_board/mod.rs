//! The Project place: a header over six tabs. Dashboard is the board of blocks (`board.rs`, `view.rs`); Ideas is the project's ideas as a table and a board (`ideas/`); Features, Since you looked
//! and Who's on what are the Features screen drawn in a mode of its own, so the three stand on the one library; Settings is the
//! sheet that edits a project's members and values, drawn as a page. On the walks' fixtures a Design tab stands after Features:
//! the project's components drawn live (`design/mod.rs`).
//!
//! The header and the tabs share one row: the tabs at the left, then the box that asks the librarian, Edit, Members, Settings,
//! the checkout and Start at the right, the same on every tab. Where the place is too narrow for both, the box and the
//! secondary buttons draw their icon alone, with the word in the tooltip, and Start keeps its word. Members and Settings open
//! the Settings tab.

mod board;
mod layout;
mod metric;
mod metric_view;
mod mock;
mod model;
mod presets;
pub mod system;
#[cfg(test)]
mod ask_tests;
#[cfg(test)]
mod tests;
mod view;
mod wire;

use gpui::{canvas, deferred, div, px, Pixels, prelude::*, AnyElement, AnyWindowHandle, Anchor, Context, DismissEvent, Entity, FocusHandle, Focusable, FontWeight, KeyDownEvent, Role, SharedString, Subscription, Toggled, Window};

use crate::dropdown::{Dropdown, Entry, Picked, Row};
use crate::features::ask_box::{self, AskBox, AskBoxEvent, AskSource};
use crate::features::{chosen, FeaturesScreen, Section};
use crate::fleet::FleetConnection;
use crate::ideas::IdeasScreen;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look};
use crate::new_project::{Edited, Left, NewProjectSheet};
use crate::reviews::ReviewsScreen;
use crate::settings::view::{bone, bounds_of, ring_colour};
use crate::titlebar::parts::{card, glyph, sans, tip, Btn, Weight};
use crate::titlebar;
use board::{Board, BoardEvent, Checkout};
use layout::BlockKind;

/// How a checkout reads: on the button, in its menu and in the button's name.
fn checkout_name(checkout: &Checkout) -> String {
    match checkout {
        Checkout::Main => "Main".to_string(),
        Checkout::Job { label, .. } => label.clone(),
    }
}

/// The five tabs, in the order they are drawn, and Design after Features where the screen holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Dashboard,
    Ideas,
    Features,
    Design,
    Since,
    Who,
    Settings,
}

impl Tab {
    const ALL: [Tab; 6] = [Tab::Dashboard, Tab::Ideas, Tab::Features, Tab::Since, Tab::Who, Tab::Settings];

    fn title(self) -> &'static str {
        match self {
            Tab::Dashboard => "Dashboard",
            Tab::Ideas => "Ideas",
            Tab::Features => "Features",
            Tab::Design => "Design",
            Tab::Since => "Since you looked",
            Tab::Who => "Who's on what",
            Tab::Settings => "Settings",
        }
    }

    fn slug(self) -> &'static str {
        match self {
            Tab::Dashboard => "dashboard",
            Tab::Ideas => "ideas",
            Tab::Features => "features",
            Tab::Design => "design",
            Tab::Since => "since",
            Tab::Who => "who",
            Tab::Settings => "settings",
        }
    }

    fn glyph(self) -> &'static str {
        match self {
            Tab::Dashboard => "layout-dashboard",
            Tab::Ideas => "lightbulb",
            Tab::Features => "library",
            Tab::Design => "swatch-book",
            Tab::Since => "eye",
            Tab::Who => "users",
            Tab::Settings => "sliders-horizontal",
        }
    }

    fn section(self) -> Option<Section> {
        match self {
            Tab::Dashboard | Tab::Design | Tab::Ideas | Tab::Settings => None,
            Tab::Features => Some(Section::Features),
            Tab::Since => Some(Section::Since),
            Tab::Who => Some(Section::Who),
        }
    }
}

/// The menu beside Start: a dropdown with a branch search over the checkouts a run can start on, in the order its rows stand.
struct CheckoutMenu {
    dropdown: Entity<Dropdown>,
    choices: Vec<Checkout>,
    _picked: Subscription,
    _dismissed: Subscription,
}

/// The menu beside Add block: the kinds that are not on the board, and the row the keys are on.
struct AddMenu {
    choices: Vec<BlockKind>,
    at: usize,
    focus: FocusHandle,
}

pub struct ProjectScreen {
    board: Entity<Board>,
    features: Entity<FeaturesScreen>,
    /// The project's components, drawn live: on Fleet or on the walks' fixtures, where the Cockpit makes one.
    design: Option<Entity<crate::design::DesignScreen>>,
    /// The project's ideas as a table and a board, drawn as the Ideas tab's page.
    ideas: Entity<IdeasScreen>,
    /// The sheet that edits a project, drawn as the Settings tab's page.
    settings: Entity<NewProjectSheet>,
    tab: Tab,
    within: FocusHandle,
    ask_box: Entity<AskBox>,
    /// The width the place was last drawn at, which decides whether the row has room for the buttons' words.
    width: std::rc::Rc<std::cell::Cell<Pixels>>,
    menu: Option<CheckoutMenu>,
    adding: Option<AddMenu>,
    /// The watch on the title bar's project pick, made once the bar exists.
    bar: Option<Subscription>,
    window: AnyWindowHandle,
    _subs: Vec<Subscription>,
}

impl ProjectScreen {
    /// On Fleet.
    pub fn live(fleet: &Entity<FleetConnection>, reviews: Option<Entity<ReviewsScreen>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let board = cx.new(|cx| Board::live(fleet, reviews, window, cx));
        let features = cx.new(|cx| FeaturesScreen::live(fleet, None, window, cx));
        let settings = cx.new(|cx| NewProjectSheet::new(crate::new_project::wire::Wire::Live(fleet.clone()), window, cx));
        let ask_box = cx.new(|cx| AskBox::new(AskSource::Live(fleet.clone()), None, ask_box::DASHBOARD, window, cx));
        let ideas = cx.new(|cx| IdeasScreen::live(fleet, cx));
        let mut this = Self::new(board, features, ideas, settings, ask_box, window, cx);
        // The project the page edits is read from what Fleet holds, which may arrive after the tab is opened.
        let watch = cx.observe_in(fleet, window, |this, _, window, cx| this.keep_settings(window, cx));
        this._subs.push(watch);
        this
    }

    /// On the mock fixtures.
    pub fn mock(reviews: Option<Entity<ReviewsScreen>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let board = cx.new(|cx| Board::mock(reviews, window, cx));
        // The Design walk's components are used in features of their own, which its library holds.
        let features = match crate::data_source::get().scenario_is("design-place") {
            true => cx.new(|cx| FeaturesScreen::mock_holding(crate::features::mock::library_with_design(), window, cx)),
            false => cx.new(|cx| FeaturesScreen::mock(window, cx)),
        };
        let mut wire = crate::new_project::wire::Mock::new();
        wire.projects.projects.extend(mock::projects());
        let settings = cx.new(|cx| NewProjectSheet::new(crate::new_project::wire::Wire::Mock(Box::new(wire)), window, cx));
        let ask_box = cx.new(|cx| AskBox::new(AskSource::Mock(Box::default()), None, ask_box::DASHBOARD, window, cx));
        let ideas = cx.new(IdeasScreen::mock);
        Self::new(board, features, ideas, settings, ask_box, window, cx)
    }

    /// As [`Self::mock`], with the feature library the Cockpit's floor draws given.
    pub fn mock_holding(reviews: Option<Entity<ReviewsScreen>>, library: ipc::FeatureLibrary, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let board = cx.new(|cx| Board::mock(reviews, window, cx));
        let features = cx.new(|cx| FeaturesScreen::mock_holding(library, window, cx));
        let mut wire = crate::new_project::wire::Mock::new();
        wire.projects.projects.extend(mock::projects());
        let settings = cx.new(|cx| NewProjectSheet::new(crate::new_project::wire::Wire::Mock(Box::new(wire)), window, cx));
        let ask_box = cx.new(|cx| AskBox::new(AskSource::Mock(Box::default()), None, ask_box::DASHBOARD, window, cx));
        let ideas = cx.new(IdeasScreen::mock);
        Self::new(board, features, ideas, settings, ask_box, window, cx)
    }

    /// The box that asks the librarian, which another screen fills for "Fix with the librarian".
    #[allow(dead_code)] // Live metrics fills it.
    pub fn ask_box(&self) -> Entity<AskBox> {
        self.ask_box.clone()
    }

    /// The feature whose page is open under the Features tab, while that tab is the one drawn.
    pub fn open_feature(&self, cx: &gpui::App) -> Option<crate::features::of_path::Mapped> {
        (self.tab == Tab::Features).then(|| self.features.read(cx).feature_open()).flatten()
    }

    /// The feature library's screen under the Features tab, which the Cockpit's floor plan reads as well.
    pub fn library_screen(&self) -> Entity<FeaturesScreen> {
        self.features.clone()
    }

    /// Where a walk's keys go on the Ideas tab: the ideas themselves, and the Project place around them.
    pub fn ideas_focus(&self, cx: &gpui::App) -> (FocusHandle, FocusHandle) {
        (self.ideas.focus_handle(cx), self.within.clone())
    }

    /// The Ideas tab in front, with the keys on its table.
    pub fn open_ideas(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show(Tab::Ideas, window, cx);
    }

    fn new(board: Entity<Board>, features: Entity<FeaturesScreen>, ideas: Entity<IdeasScreen>, settings: Entity<NewProjectSheet>, ask_box: Entity<AskBox>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // What an ask did to the board or to the issues, the board draws at once.
        let mut subs = vec![cx.subscribe(&ask_box, |this, _, event: &AskBoxEvent, cx| {
            let board = this.board.clone();
            match event {
                AskBoxEvent::Board(layout) => board.update(cx, |board, cx| board.take_from_fleet(layout.clone(), cx)),
                AskBoxEvent::BoardAgain => board.update(cx, |board, cx| board.reread_layout(cx)),
                AskBoxEvent::IssuesAgain => board.update(cx, |board, cx| board.reread_issues(cx)),
                // The dashboard's box drafts no feature.
                AskBoxEvent::FeaturesAgain => {}
            }
        })];
        // A save through the page tells the title bar, as the sheet over the window does; leaving it shows the project again.
        subs.push(cx.subscribe(&settings, |_, _, edited: &Edited, cx| {
            if let Some(bar) = titlebar::live(cx) {
                bar.update(cx, |bar, cx| bar.set_projects(&edited.served, &edited.projects, cx));
            }
        }));
        subs.push(cx.subscribe_in(&settings, window, |this, _, _: &Left, window, cx| this.keep_settings(window, cx)));
        subs.push(cx.observe(&settings, |_, _, cx| cx.notify()));
        subs.push(cx.subscribe_in(&board, window, |this, _, event: &BoardEvent, window, cx| match event {
            BoardEvent::Feature(slug) => {
                this.show(Tab::Features, window, cx);
                this.features.update(cx, |features, cx| features.open_feature(slug.clone(), window, cx));
            }
            BoardEvent::FixMetric { id, title } => this.fix_with_librarian(title, id, window, cx),
        }));
        // The header and the tabs draw from what the board and the library hold, and an ask goes with the board on screen.
        subs.push(cx.observe(&board, |this, _, cx| {
            this.keep_ask(cx);
            cx.notify();
        }));
        let this = ProjectScreen { board, features, design: None, ideas, settings, tab: Tab::Dashboard, within: cx.focus_handle(), ask_box, width: Default::default(), menu: None, adding: None, bar: None, window: window.window_handle(), _subs: subs };
        this.features.update(cx, |features, cx| features.set_section(Section::Features, window, cx));
        this
    }

    /// The Design tab, on the place's components: a Used in chip opens its feature here, and a feature's page brings a
    /// component's page up on the tab.
    pub fn with_design(&mut self, design: Entity<crate::design::DesignScreen>, window: &mut Window, cx: &mut Context<Self>) {
        let opened = cx.subscribe_in(&design, window, |this, _, event: &crate::design::DesignEvent, window, cx| {
            let crate::design::DesignEvent::Feature(slug) = event;
            this.show_feature(slug, window, cx);
        });
        self._subs.push(opened);
        let me = cx.entity().downgrade();
        cx.set_global(crate::design::Opener(std::rc::Rc::new(move |name, window, cx| {
            if let Some(me) = me.upgrade() {
                me.update(cx, |this, cx| this.show_component(name, window, cx));
            }
        })));
        self.design = Some(design);
    }

    /// The Design tab in front, where the screen holds one.
    pub fn show_design(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.design.is_none() {
            return false;
        }
        self.show(Tab::Design, window, cx);
        true
    }

    /// A component's page on the Design tab, from a feature's page.
    fn show_component(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(design) = self.design.clone() else { return };
        self.show(Tab::Design, window, cx);
        design.update(cx, |design, cx| design.open_named(name, window, cx));
    }

    /// A component's page on the Design tab, from its Needs you row: read for first where the tab does not hold it yet.
    pub fn open_component(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(design) = self.design.clone() else { return };
        self.show(Tab::Design, window, cx);
        self.keep_design(cx);
        design.update(cx, |design, cx| design.open_asked(name, window, cx));
    }

    // ---- entering ------------------------------------------------------------------------------

    /// Brought to the front: the tab on screen follows Fleet, and the keys go to it.
    pub fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.bar.is_none() {
            if let Some(bar) = titlebar::live(cx) {
                self.bar = Some(cx.observe_in(&bar, window, |this, _, window, cx| this.follow_bar(window, cx)));
            }
        }
        self.follow_bar(window, cx);
        self.board.update(cx, |board, cx| board.enter(cx));
        self.keep_ask(cx);
        // The library is read for the Features tabs from the first, so a feature the board is asked to open is there to open.
        self.features.update(cx, |features, cx| features.enter(window, cx));
        if self.tab == Tab::Dashboard {
            window.focus(&self.board.read(cx).root.clone(), cx);
        }
        if let Some(design) = self.design.clone().filter(|_| self.tab == Tab::Design) {
            self.keep_design(cx);
            design.update(cx, |design, cx| design.enter(window, cx));
        }
        if self.tab == Tab::Ideas {
            self.ideas.update(cx, |ideas, cx| ideas.enter(window, cx));
        }
        self.keep_settings(window, cx);
    }

    pub fn leave(&mut self, cx: &mut Context<Self>) {
        self.menu = None;
        self.adding = None;
        self.board.update(cx, |board, _| board.leave());
        self.features.update(cx, |features, cx| features.leave(cx));
        if let Some(design) = &self.design {
            design.update(cx, |design, cx| design.leave(cx));
        }
        self.ideas.update(cx, |ideas, cx| ideas.leave(cx));
    }

    /// Whether the Features screen under the tabs is in front, following Fleet.
    #[cfg(test)]
    pub fn entered(&self, cx: &gpui::App) -> bool {
        self.features.read(cx).entered()
    }

    /// The component whose page the Design tab has open.
    #[cfg(test)]
    pub fn component_open(&self, cx: &gpui::App) -> Option<String> {
        self.design.as_ref().and_then(|design| design.read(cx).opened().map(str::to_string))
    }

    /// Why the library was not read, where it was not.
    #[cfg(test)]
    pub fn not_read(&self, cx: &gpui::App) -> Option<String> {
        self.features.read(cx).not_read().map(str::to_string)
    }

    // ---- which project and which tab -------------------------------------------------------------

    /// The title bar's pick is the project on screen: it is kept for All to come back to, and the board, the Features tabs and
    /// the Settings page follow it.
    fn follow_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = titlebar::live(cx).and_then(|bar| bar.read(cx).face.scoped_project().map(str::to_string)) {
            if chosen::get(cx).as_deref() != Some(id.as_str()) {
                chosen::set(&id, cx);
            }
        }
        self.board.update(cx, |board, cx| board.follow(cx));
        self.sync_project(cx);
        self.keep_settings(window, cx);
    }

    /// Both halves show the project the board is on.
    fn sync_project(&mut self, cx: &mut Context<Self>) {
        self.keep_design(cx);
        if let Some(project) = self.board.read(cx).project(cx) {
            self.features.update(cx, |features, cx| {
                if features.project_shown(cx).as_deref() != Some(project.id.as_str()) {
                    features.show_project(project.id.clone(), cx);
                }
            });
            self.ideas.update(cx, |ideas, cx| {
                if ideas.follows_fleet() && ideas.project_shown().as_deref() != Some(project.id.as_str()) {
                    ideas.show_project(project.id.clone(), cx);
                }
            });
        }
    }

    /// The Design tab shows the library of the project on screen, which Fleet knows by its id.
    fn keep_design(&mut self, cx: &mut Context<Self>) {
        let Some(design) = self.design.clone() else { return };
        let project = self.board.read(cx).project(cx).map(|project| project.id);
        design.update(cx, |design, cx| design.set_project(project, cx));
    }

    /// A feature pressed outside the board, such as in the Cockpit's home: the Features tab opens it.
    pub fn show_feature(&mut self, slug: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.show(Tab::Features, window, cx);
        self.features.update(cx, |features, cx| features.open_feature(slug.to_string(), window, cx));
    }

    fn show(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        self.adding = None;
        if self.tab == tab {
            return;
        }
        if self.tab == Tab::Ideas {
            self.ideas.update(cx, |ideas, cx| ideas.leave(cx));
        }
        self.tab = tab;
        // The metrics are asked for only while the Dashboard is the tab in front.
        self.board.update(cx, |board, cx| board.set_front(tab == Tab::Dashboard, cx));
        match tab {
            Tab::Settings => self.keep_settings(window, cx),
            Tab::Dashboard => window.focus(&self.board.read(cx).root.clone(), cx),
            Tab::Design => {
                self.keep_design(cx);
                if let Some(design) = &self.design {
                    design.update(cx, |design, cx| design.enter(window, cx));
                }
            }
            Tab::Ideas => self.ideas.update(cx, |ideas, cx| ideas.enter(window, cx)),
            _ => {}
        }
        if let Some(section) = tab.section() {
            self.features.update(cx, |features, cx| {
                features.set_section(section, window, cx);
                features.enter(window, cx);
            });
        }
        cx.notify();
    }

    /// The header's Members and Settings: the Settings tab opens, and Members has the keys in the list of members.
    fn open_settings(&mut self, members: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.show(Tab::Settings, window, cx);
        if let Some(list) = members.then(|| self.settings.read(cx).members_handle()).flatten() {
            window.focus(&list, cx);
        }
    }

    /// While the Settings tab is in front the sheet is open on the project on screen, read from what Fleet holds: it is opened
    /// again when the project changes, or when the project was not yet held, and left alone while it is being edited.
    fn keep_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tab != Tab::Settings {
            return;
        }
        let Some(project) = self.board.read(cx).project(cx) else { return };
        if self.settings.read(cx).inline_on() != Some(project.id.as_str()) {
            self.settings.update(cx, |sheet, cx| sheet.show_inline(&project.id, window, cx));
        }
    }

    // ---- the librarian box ---------------------------------------------------------------------

    /// The box asks about the project on screen, with its board as drawn.
    fn keep_ask(&mut self, cx: &mut Context<Self>) {
        let project = self.board.read(cx).project(cx).map(|project| project.id);
        let board = project.as_ref().map(|id| self.board.update(cx, |board, _| board.asked_board(id)));
        self.ask_box.update(cx, |ask, cx| {
            ask.set_project(project, cx);
            ask.set_board(board);
        });
    }

    // ---- the Start menu ------------------------------------------------------------------------

    /// The checkouts under a search field, hung from the button's bottom right edge: Main first, then each Job's branch, the
    /// one Start runs on ticked. Enter takes the first match.
    fn open_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.is_some() {
            return;
        }
        let Some(project) = self.board.read(cx).project(cx) else { return };
        let choices = self.board.read(cx).checkouts(&project, cx);
        let now = self.board.read(cx).checkout.clone();
        let name = checkout_name(&now);
        let at = bounds_of(window, cx, Role::Button, &format!("Checkout, {name}")).map(|bounds| bounds.bottom_right()).unwrap_or_default();
        let entries = std::iter::once(Entry::Search { label: "Find a branch", to_rule: false })
            .chain(choices.iter().enumerate().map(|(at, choice)| {
                let icon = if matches!(choice, Checkout::Main) { "house" } else { "git-branch" };
                Entry::Row(Row::new(titlebar::id_of(format!("checkout-{at}")), checkout_name(choice)).icon(icon).ticked(*choice == now))
            }))
            .collect();
        let dropdown = cx.new(|cx| Dropdown::new("Checkouts", entries, at, Anchor::TopRight, false, cx).wide());
        let picked = cx.subscribe_in(&dropdown, window, |this, _, picked: &Picked, _, cx| {
            let Picked::Entry { id, .. } = picked;
            let choice = this.menu.as_ref().and_then(|menu| menu.choices.iter().enumerate().find(|(at, _)| titlebar::id_of(format!("checkout-{at}")) == *id).map(|(_, choice)| choice.clone()));
            if let Some(choice) = choice {
                this.board.update(cx, |board, cx| board.use_checkout(choice, cx));
            }
        });
        let dismissed = cx.subscribe_in(&dropdown, window, |this, _, _: &DismissEvent, window, cx| {
            this.menu = None;
            if this.tab == Tab::Dashboard {
                window.focus(&this.board.read(cx).root.clone(), cx);
            }
            cx.notify();
        });
        let keys = dropdown.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| window.focus(&keys, cx));
        self.menu = Some(CheckoutMenu { dropdown, choices, _picked: picked, _dismissed: dismissed });
        cx.notify();
    }

    // ---- the Add block menu --------------------------------------------------------------------

    fn open_add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.board.read(cx).project(cx) else { return };
        let choices = self.board.update(cx, |board, _| board.addable(&project.id));
        if choices.is_empty() {
            return;
        }
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.adding = Some(AddMenu { choices, at: 0, focus });
        cx.notify();
    }

    fn close_add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.adding.take().is_some() {
            if self.tab == Tab::Dashboard {
                window.focus(&self.board.read(cx).root.clone(), cx);
            }
            cx.notify();
        }
    }

    /// The block goes on the board in the first free cells, and the keys are on the board.
    fn pick_block(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(kind) = self.adding.as_ref().and_then(|menu| menu.choices.get(at).copied()) else { return };
        self.close_add(window, cx);
        self.board.update(cx, |board, cx| board.add_block(kind, cx));
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(menu) = self.adding.as_mut() {
            match event.keystroke.key.as_str() {
                "escape" => self.close_add(window, cx),
                "down" => menu.at = (menu.at + 1).min(menu.choices.len().saturating_sub(1)),
                "up" => menu.at = menu.at.saturating_sub(1),
                "enter" => {
                    let at = menu.at;
                    self.pick_block(at, window, cx);
                }
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if crate::keymap::traverse(event, window, cx) {
            cx.stop_propagation();
        }
    }

    // ---- drawing -------------------------------------------------------------------------------

    /// The place's width below which the box and the secondary buttons draw their icon alone: what the tabs and every word of the
    /// buttons ask of one row, with the room Add block takes while the board is edited.
    fn narrow_below(look: &Look) -> Pixels {
        look.length(token::SPACE_12) * 32.
    }

    /// Whether the place is too narrow for the tabs and the buttons with their words, by the width it was last drawn at.
    fn is_narrow(&self, look: &Look, window: &Window) -> bool {
        let drawn = self.width.get();
        let room = if drawn > px(0.) { drawn } else { window.viewport_size().width };
        room < Self::narrow_below(look)
    }

    /// The buttons at the right of the row.
    fn header(&self, look: &Look, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let editing = self.board.read(cx).edit;
        let on_board = self.tab == Tab::Dashboard;
        let started = self.board.read(cx).starting();
        let free = self.board.update(cx, |board, cx| board.project(cx).map_or(0, |project| board.addable(&project.id).len()));
        // Without its word a button says it in its tooltip, ahead of what it does.
        let said_with = move |text: &str, said: &str| if narrow { format!("{text}: {said}") } else { said.to_string() };
        let button = |id: &'static str, text: &'static str, mark: &'static str, weight: Weight, said: &'static str| {
            Btn::new(id, text, weight).icon(mark).icon_only(narrow).draw(look, cx).tooltip(tip(said_with(text, said)))
        };
        let edit = labelled(
            button("project-edit", if editing { "Done" } else { "Edit" }, if editing { "check" } else { "pencil" }, Weight::Secondary, if editing { "Stop moving and resizing blocks" } else { "Move and resize the blocks of the board" })
                .on_click(cx.listener(|this, _, _, cx| this.board.update(cx, |board, cx| board.toggle_edit(cx)))),
            Role::Button,
            if editing { "Done" } else { "Edit" },
        );
        let add = labelled(
            Btn::new("project-add-block", "Add block", Weight::Secondary)
                .icon("plus")
                .icon_only(narrow)
                .disabled(free == 0)
                .draw(look, cx)
                .tooltip(tip(said_with("Add block", "Put a block that is not on the board back on it")))
                .when(free > 0, |button| button.on_click(cx.listener(|this, _, window, cx| this.open_add(window, cx)))),
            Role::Button,
            "Add block",
        );
        let members = labelled(
            button("project-members", "Members", "users", Weight::Secondary, "Change which repositories belong to the project").on_click(cx.listener(|this, _, window, cx| this.open_settings(true, window, cx))),
            Role::Button,
            "Members",
        );
        let settings = labelled(
            button("project-settings", "Settings", "sliders-horizontal", Weight::Secondary, "Open the settings of the project").on_click(cx.listener(|this, _, window, cx| this.open_settings(false, window, cx))),
            Role::Button,
            "Settings",
        );
        let start = labelled(
            Btn::new("project-start", "Start", Weight::Primary)
                .icon("play")
                .pending(started)
                .draw(look, cx)
                .tooltip(tip("Start the run on the checkout beside it"))
                .when(!started, |button| button.on_click(cx.listener(|this, _, _, cx| this.board.update(cx, |board, cx| board.start(cx))))),
            Role::Button,
            "Start",
        );
        let checkout = self.board.read(cx).checkout.clone();
        let named = checkout_name(&checkout);
        let menu_button = labelled(
            Btn::new("project-checkout", named.clone(), Weight::Secondary)
                .icon("git-branch")
                .icon_only(narrow)
                .draw(look, cx)
                .tooltip(tip(said_with(&named, "Choose the checkout Start runs on")))
                .on_click(cx.listener(|this, _, window, cx| this.open_menu(window, cx))),
            Role::Button,
            format!("Checkout, {named}"),
        );
        div()
            .id("project-header")
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_3))
            .child(self.ask_box.clone())
            .when(on_board && editing, |row| row.child(add))
            .when(on_board, |row| row.child(edit))
            .child(members)
            .child(settings)
            .child(menu_button)
            .child(start)
            .into_any_element()
    }

    /// The tabs: each a filled pill when it is the one on screen, with no line under it. They give way to the buttons where the
    /// row is short.
    fn tabs(&self, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let ring = ring_colour(look);
        let mut row = div().id("project-tabs").flex_1().min_w_0().overflow_x_hidden().flex().items_center().gap(look.length(token::SPACE_1));
        let held = self.design.is_some();
        let tabs = Tab::ALL.into_iter().flat_map(|tab| if tab == Tab::Features && held { vec![tab, Tab::Design] } else { vec![tab] });
        for tab in tabs {
            let on = tab == self.tab;
            let pill = div()
                .id(SharedString::from(format!("project-tab-{}", tab.slug())))
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .h(look.length(token::H_CONTROL))
                .px(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(gpui::transparent_black())
                .text_size(look.length(token::TEXT_SM))
                .whitespace_nowrap()
                .when(on, |pill| pill.bg(look.color(token::BG_RAISED)).shadow(look.shadows(token::SHADOW_CARD)).text_color(look.color(token::FG_DEFAULT)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))))
                .when(!on, |pill| pill.text_color(look.color(token::FG_MUTED)).cursor_pointer().hover(|style| style.bg(look.color(token::BG_HOVER))))
                .focusable()
                .tab_stop(true)
                .focus_visible(move |style| style.border_color(ring))
                .aria_toggled(if on { Toggled::True } else { Toggled::False })
                .on_click(cx.listener(move |this, _, window, cx| this.show(tab, window, cx)))
                .child(glyph(tab.glyph(), look.length(token::SPACE_4), if on { look.color(token::ACCENT) } else { look.color(token::FG_SUBTLE) }))
                .child(tab.title());
            row = row.child(labelled(pill, Role::Tab, tab.title()));
        }
        labelled(row, Role::TabList, "Project").into_any_element()
    }
}

impl ProjectScreen {
    /// The menu of kinds not on the board, hung under the Add block button.
    fn add_menu(&self, look: &Look, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.adding.as_ref()?;
        let ring = ring_colour(look);
        let from = bounds_of(window, cx, Role::Button, "Add block").map(|bounds| bounds.bottom_left()).unwrap_or_default();
        let titles: Vec<String> = menu.choices.iter().map(|kind| self.board.read(cx).title_of(*kind)).collect();
        let rows = menu.choices.iter().zip(titles).enumerate().map(|(at, (kind, title))| {
            let on = at == menu.at;
            labelled(
                div()
                    .id(SharedString::from(format!("project-add-{}", kind.slug())))
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .h(look.length(token::H_ROW_ACTION))
                    .px(look.length(token::SPACE_3))
                    .rounded(look.length(token::RADIUS_MD))
                    .text_size(look.length(token::TEXT_XS))
                    .when(on, |row| row.bg(look.color(token::BG_HOVER)))
                    .cursor_pointer()
                    .hover(|style| style.bg(look.color(token::BG_HOVER)))
                    .focus_visible(move |style| style.border_color(ring))
                    .on_click(cx.listener(move |this, _, window, cx| this.pick_block(at, window, cx)))
                    .child(glyph(view::mark_of(*kind), look.length(token::SPACE_4), look.color(token::FG_MUTED)))
                    .child(div().min_w_0().truncate().child(SharedString::from(title.clone()))),
                Role::MenuItem,
                title,
            )
        });
        Some(
            deferred(
                gpui::anchored().position(from).anchor(gpui::Anchor::TopLeft).child(
                    labelled(
                        card(look).id("project-add-menu").track_focus(&menu.focus).mt(look.length(token::SPACE_1)).w(look.length(token::SPACE_12) * 4.0).p(look.length(token::SPACE_1)).children(rows),
                        Role::Menu,
                        "Blocks to add",
                    ),
                ),
            )
            .with_priority(3)
            .into_any_element(),
        )
    }

    /// The Settings tab: the board's options over the sheet that edits the project, and bones while Fleet has not said which.
    fn settings_page(&self, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let project = self.board.read(cx).project(cx);
        let shown = project.as_ref().is_some_and(|project| self.settings.read(cx).inline_on() == Some(project.id.as_str()));
        let reset = labelled(
            Btn::new("project-reset-board", "Reset board", Weight::Secondary)
                .icon("rotate-ccw")
                .draw(look, cx)
                .tooltip(tip("Put the blocks back where the preset for this project has them"))
                .on_click(cx.listener(|this, _, _, cx| this.board.update(cx, |board, cx| board.reset_layout(cx)))),
            Role::Button,
            "Reset board",
        );
        let options = div()
            .id("project-board-options")
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .child(glyph("layout-dashboard", look.length(token::SPACE_4), look.color(token::FG_MUTED)))
            .child(div().flex_1().text_size(look.length(token::TEXT_SM)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child("Board"))
            .child(reset);
        let page: AnyElement = if shown {
            self.settings.clone().into_any_element()
        } else {
            let bones = (0..4).map(|at| bone(look, look.length(token::SPACE_12) * (5.0 - at as f32), look.length(token::SPACE_3)));
            labelled(div().id("project-settings-loading").flex().flex_col().gap(look.length(token::SPACE_2)).children(bones), Role::Image, "Loading").into_any_element()
        };
        div()
            .id("project-settings-page")
            .size_full()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_3))
            .pb(look.length(token::SPACE_3))
            .child(options)
            .child(div().flex_1().min_h_0().child(page))
            .into_any_element()
    }
}

impl Render for ProjectScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look().clone();
        let body: AnyElement = match self.tab {
            Tab::Dashboard => self.board.clone().into_any_element(),
            Tab::Ideas => self.ideas.clone().into_any_element(),
            Tab::Settings => self.settings_page(&look, cx),
            Tab::Design => self.design.clone().map_or_else(|| div().into_any_element(), |design| design.into_any_element()),
            _ => self.features.clone().into_any_element(),
        };
        let _ = self.window;
        let narrow = self.is_narrow(&look, window);
        self.ask_box.update(cx, |ask, cx| ask.set_compact(narrow, cx));
        let (drawn, limit, this) = (self.width.clone(), Self::narrow_below(&look), cx.entity_id());
        let width_probe = canvas(
            move |bounds, window, cx| {
                let was = drawn.replace(bounds.size.width);
                let before = if was > px(0.) { was } else { window.viewport_size().width };
                if (before < limit) != (bounds.size.width < limit) {
                    cx.notify(this);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        div()
            .id("project")
            .track_focus(&self.within)
            .on_key_down(cx.listener(Self::on_key))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(look.color(token::BG_BASE))
            .font_family(sans(&look))
            .text_color(look.color(token::FG_DEFAULT))
            .child(width_probe)
            .child(div().flex_none().flex().items_center().gap(look.length(token::SPACE_3)).px(look.length(token::SPACE_3)).pt(look.length(token::SPACE_3)).child(self.tabs(&look, cx)).child(self.header(&look, narrow, cx)))
            .child(div().flex_1().min_h_0().pt(look.length(token::SPACE_3)).child(body))
            .children(self.menu.as_ref().map(|menu| menu.dropdown.clone()))
            .children(self.add_menu(&look, window, cx))
    }
}
