//! The Ideas tab of the Project place: a column of the project's pages, and beside it the ideas as a table or as a board of
//! seven stages. `docs/concepts/ideas.md`.
//!
//! Fleet owns the facts (an idea's stage, who moved it, what it links to) and this screen draws them: `model.rs` orders and
//! cuts the rows, `wire.rs` makes the acts, `view.rs` draws. A card dropped on a column calls `move_idea`; the idea is drawn
//! at once where he dropped it and goes back, with a toast, if Fleet refuses. A Job's proposed stage waits as a dashed
//! ghost in its column until he confirms it.
//!
//! Keys, with the screen holding the focus: up and down move through the ideas, left and right across the columns of the
//! board, Alt with left or right moves the idea to the stage before or after, Enter confirms the stage a Job proposed, N
//! writes a new idea and Escape puts the field or the menu away.

mod mock;
mod model;
mod saved;
mod view;
mod wire;
#[cfg(test)]
mod model_tests;

use std::collections::BTreeMap;

use chrono::{DateTime, SecondsFormat, Utc};
use gpui::{prelude::*, Context, DismissEvent, Entity, FocusHandle, Focusable, KeyDownEvent, ListAlignment, ListState, Subscription, Task, Window};
use gpui_component::input::{InputEvent, InputState};
use ipc::{IdeaStage, Project, ProjectPageKind, ProjectPageRef, SubProject};

use crate::dropdown::{Dropdown, Entry, Picked};
use crate::fleet::FleetConnection;
use crate::log::Note;
use crate::settings::view::bounds_of;
use crate::titlebar;
use model::{Column, Group, Idea, Lane, Line, Mode, Pending, Query, SavedView, STAGES};

/// Where the ideas come from: Fleet, or the fixtures the walk and the tests draw.
enum Source {
    Live(Entity<FleetConnection>),
    Mock,
}

/// What the main area shows: the ideas, or one of the project's pages by its id.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Page {
    All,
    Page(String),
}

/// The field under the toolbar: an idea's title, or a name for the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StripKind {
    NewIdea,
    SaveView,
}

struct Strip {
    kind: StripKind,
    input: Entity<InputState>,
    _entered: Subscription,
}

/// The menus under the toolbar's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Menu {
    Stage,
    SubProject,
    Sort,
    Group,
}

/// What a row of a menu does.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Pick {
    Stage(IdeaStage),
    AllStages,
    NotDone,
    Sub(String),
    Column(Column),
    Group(Group),
}

struct OpenMenu {
    which: Menu,
    dropdown: Entity<Dropdown>,
    choices: Vec<(&'static str, Pick)>,
    _picked: Subscription,
    _dismissed: Subscription,
}

pub struct IdeasScreen {
    source: Source,
    /// The project the mock holds, which a move or a new idea changes as Fleet's rows would change.
    mock_project: Option<Project>,
    project: Option<String>,
    /// The ideas as the rows say, and as they are drawn once what he moved and Fleet has not answered is put on them.
    base: Vec<Idea>,
    ideas: Vec<Idea>,
    pages: Vec<ProjectPageRef>,
    subs: Vec<SubProject>,
    names: Vec<(String, String)>,
    /// The repositories the project holds, by manifest id; a new idea goes in the first.
    members: Vec<String>,
    pending: BTreeMap<String, Pending>,
    loaded: bool,
    mode: Mode,
    query: Query,
    page: Page,
    views: Vec<SavedView>,
    lines: Vec<Line>,
    lanes: Vec<Lane>,
    list: ListState,
    /// The idea the keys are on.
    selected: Option<String>,
    strip: Option<Strip>,
    menu: Option<OpenMenu>,
    keys: FocusHandle,
    entered: bool,
    /// The port and project the sub projects were last asked for.
    read_for: Option<(u16, String)>,
    work: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl Focusable for IdeasScreen {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.keys.clone()
    }
}

impl IdeasScreen {
    fn new(source: Source, cx: &mut Context<Self>) -> Self {
        IdeasScreen {
            source,
            mock_project: None,
            project: None,
            base: Vec::new(),
            ideas: Vec::new(),
            pages: Vec::new(),
            subs: Vec::new(),
            names: Vec::new(),
            members: Vec::new(),
            pending: BTreeMap::new(),
            loaded: false,
            mode: Mode::default(),
            query: Query::default(),
            page: Page::All,
            views: Vec::new(),
            lines: Vec::new(),
            lanes: Vec::new(),
            list: ListState::new(0, ListAlignment::Top, gpui::px(200.)),
            selected: None,
            strip: None,
            menu: None,
            keys: cx.focus_handle(),
            entered: false,
            read_for: None,
            work: None,
            _subs: Vec::new(),
        }
    }

    /// On Fleet.
    pub fn live(fleet: &Entity<FleetConnection>, cx: &mut Context<Self>) -> Self {
        saved::persist(cx);
        let mut this = Self::new(Source::Live(fleet.clone()), cx);
        let watch = cx.observe(fleet, |this, _, cx| this.moved(cx));
        this._subs.push(watch);
        this
    }

    /// On the fixtures in `mock.rs`, showing their project.
    pub fn mock(cx: &mut Context<Self>) -> Self {
        let mut this = Self::new(Source::Mock, cx);
        this.mock_project = Some(mock::project());
        this.subs = mock::sub_projects();
        this.show_project(mock::PROJECT.to_string(), cx);
        this
    }

    // ---- which project -------------------------------------------------------------------------

    /// Show a project's ideas, starting from the default view of them.
    pub fn show_project(&mut self, id: String, cx: &mut Context<Self>) {
        if self.project.as_deref() == Some(id.as_str()) {
            return;
        }
        self.views = saved::get(&id, cx);
        self.project = Some(id);
        self.base.clear();
        self.ideas.clear();
        self.pages.clear();
        self.members.clear();
        self.pending.clear();
        self.loaded = false;
        self.query = Query::default();
        self.mode = Mode::default();
        self.page = Page::All;
        self.selected = None;
        self.strip = None;
        self.menu = None;
        if let Source::Live(_) = self.source {
            self.subs.clear();
            self.read_for = None;
        }
        self.refresh(cx);
        self.read_subs(cx);
    }

    /// Whether the project on screen is the one the Project place is on, which the fixtures keep to themselves.
    pub fn follows_fleet(&self) -> bool {
        matches!(self.source, Source::Live(_))
    }

    /// The project on screen.
    pub fn project_shown(&self) -> Option<String> {
        self.project.clone()
    }

    pub fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.entered = true;
        self.refresh(cx);
        self.read_subs(cx);
        window.focus(&self.keys, cx);
    }

    pub fn leave(&mut self, cx: &mut Context<Self>) {
        self.entered = false;
        self.menu = None;
        self.strip = None;
        cx.notify();
    }

    /// Fleet said something: what the project holds may have changed, and so may the connection.
    fn moved(&mut self, cx: &mut Context<Self>) {
        self.refresh(cx);
        if self.entered {
            self.read_subs(cx);
        }
    }

    fn now(&self) -> DateTime<Utc> {
        match self.source {
            Source::Live(_) => Utc::now(),
            Source::Mock => mock::now(),
        }
    }

    // ---- reading -------------------------------------------------------------------------------

    /// Take the project's rows, pages and repositories from what Fleet holds, and draw again only where they moved.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let derived = {
            let project: Option<&Project> = match &self.source {
                Source::Live(fleet) => fleet.read(cx).held().projects.as_ref().and_then(|read| read.projects.iter().find(|one| Some(&one.id) == self.project.as_ref())),
                Source::Mock => self.mock_project.as_ref(),
            };
            project.map(|project| {
                let members: Vec<String> = project.members.iter().map(|member| member.manifest_id.as_str().to_string()).collect();
                (model::ideas_of(&project.rows, &self.subs), project.pages.clone(), members)
            })
        };
        let Some((base, pages, members)) = derived else {
            if self.loaded {
                self.loaded = false;
                cx.notify();
            }
            return;
        };
        let waiting = self.pending.len();
        model::settle(&mut self.pending, &base);
        if self.loaded && waiting == self.pending.len() && base == self.base && pages == self.pages && members == self.members {
            return;
        }
        self.base = base;
        self.pages = pages;
        self.members = members;
        self.loaded = true;
        self.rebuild(cx);
    }

    /// The sub projects, asked for once for each connection and project.
    fn read_subs(&mut self, cx: &mut Context<Self>) {
        let (Source::Live(fleet), Some(project)) = (&self.source, self.project.clone()) else { return };
        let Some(port) = fleet.read(cx).held().port() else { return };
        let key = (port, project.clone());
        if self.read_for.as_ref() == Some(&key) {
            return;
        }
        self.read_for = Some(key);
        let ask = wire::sub_projects(port, &project, cx);
        self.work = Some(cx.spawn(async move |this, cx| {
            let answer = ask.await;
            let _ = this.update(cx, |this, cx| match answer {
                Ok(read) => {
                    this.subs = read.sub_projects;
                    this.rebuild(cx);
                }
                Err(why) => {
                    this.read_for = None;
                    Note::warn("the sub projects of the Ideas tab were not read").field("why", why.said).emit();
                }
            });
        }));
    }

    /// The ideas as they are drawn: the rows with his unanswered moves on them, in the shapes the table and the board take.
    fn rebuild(&mut self, cx: &mut Context<Self>) {
        let mut ideas = self.base.clone();
        let now = self.now().to_rfc3339_opts(SecondsFormat::Secs, true);
        model::apply(&mut ideas, &self.pending, &now);
        self.ideas = ideas;
        self.names = self.subs.iter().map(|sub| (sub.id.clone(), sub.name.clone())).collect();
        self.relay(cx);
    }

    /// The table's lines and the board's lanes again, after the ideas or the query moved.
    fn relay(&mut self, cx: &mut Context<Self>) {
        self.lines = model::lines(&self.ideas, &self.query, &self.names);
        self.lanes = model::lanes(&self.ideas, &self.query, &self.names);
        if self.list.item_count() != self.lines.len() {
            self.list.reset(self.lines.len());
        } else {
            self.list.remeasure();
        }
        cx.notify();
    }

    // ---- what he chose -------------------------------------------------------------------------

    fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        if self.mode != mode {
            self.mode = mode;
            cx.notify();
        }
    }

    fn go(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.page = page;
        self.menu = None;
        self.strip = None;
        window.focus(&self.keys, cx);
        cx.notify();
    }

    fn use_view(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.views.get(at).cloned() else { return };
        self.mode = view.mode;
        self.query = view.query;
        self.go(Page::All, window, cx);
        self.relay(cx);
    }

    fn remove_view(&mut self, at: usize, cx: &mut Context<Self>) {
        let (Some(project), Some(view)) = (self.project.clone(), self.views.get(at).cloned()) else { return };
        saved::remove(&project, &view.name, cx);
        self.views = saved::get(&project, cx);
        cx.notify();
    }

    fn sort_by(&mut self, column: Column, cx: &mut Context<Self>) {
        self.query.sorted_by(column);
        self.relay(cx);
    }

    // ---- the menus -----------------------------------------------------------------------------

    /// The rows of a menu and what each does, from the query as it stands.
    fn menu_rows(&self, which: Menu) -> (Vec<Entry>, Vec<(&'static str, Pick)>) {
        let mut entries = Vec::new();
        let mut choices = Vec::new();
        match which {
            Menu::Stage => {
                for stage in STAGES {
                    let id = titlebar::id_of(format!("ideas-stage-{}", model::slug(stage)));
                    entries.push(Entry::Toggle { id, label: model::title(stage).into(), on: self.query.stages.is_empty() || self.query.stages.contains(&stage) });
                    choices.push((id, Pick::Stage(stage)));
                }
                entries.push(Entry::Rule);
                entries.push(Entry::Act { id: "ideas-stage-not-done", label: "Not done".into(), icon: None, danger: false });
                choices.push(("ideas-stage-not-done", Pick::NotDone));
                entries.push(Entry::Act { id: "ideas-stage-all", label: "All stages".into(), icon: None, danger: false });
                choices.push(("ideas-stage-all", Pick::AllStages));
            }
            Menu::SubProject => {
                let every: Vec<String> = self.names.iter().map(|(id, _)| id.clone()).chain(std::iter::once(model::NO_SUB_PROJECT.to_string())).collect();
                for id in &every {
                    let label = if id.is_empty() { "No sub project".to_string() } else { self.names.iter().find(|(one, _)| one == id).map(|(_, name)| name.clone()).unwrap_or_default() };
                    let key = titlebar::id_of(format!("ideas-sub-{id}"));
                    entries.push(Entry::Toggle { id: key, label: label.into(), on: self.query.sub_projects.is_empty() || self.query.sub_projects.contains(id) });
                    choices.push((key, Pick::Sub(id.clone())));
                }
            }
            Menu::Sort => {
                for column in Column::ALL {
                    let id = titlebar::id_of(format!("ideas-sort-{}", column.slug()));
                    entries.push(Entry::Choice { id, label: column.title().into(), on: self.query.sort == column });
                    choices.push((id, Pick::Column(column)));
                }
            }
            Menu::Group => {
                for group in Group::ALL {
                    let id = titlebar::id_of(format!("ideas-group-{}", group.slug()));
                    entries.push(Entry::Choice { id, label: group.word().into(), on: self.query.group == group });
                    choices.push((id, Pick::Group(group)));
                }
            }
        }
        (entries, choices)
    }

    /// The name of the button a menu hangs from, which is also where the menu is put.
    fn button_name(&self, which: Menu) -> String {
        match which {
            Menu::Stage => format!("Stage, {}", self.query.stage_word()),
            Menu::SubProject => format!("Sub project, {}", self.query.sub_project_word(&self.names)),
            Menu::Sort => self.query.sort_word(),
            Menu::Group => self.query.group_word(),
        }
    }

    fn open_menu(&mut self, which: Menu, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.as_ref().is_some_and(|open| open.which == which) {
            self.menu = None;
            cx.notify();
            return;
        }
        let at = bounds_of(window, cx, gpui::Role::Button, &self.button_name(which)).map(|bounds| bounds.bottom_left()).unwrap_or_default();
        let (entries, choices) = self.menu_rows(which);
        let dropdown = cx.new(|cx| Dropdown::new("Ideas menu", entries, at, gpui::Anchor::TopLeft, false, cx));
        let picked = cx.subscribe_in(&dropdown, window, |this, _, picked: &Picked, _, cx| {
            let Picked::Entry { id, keep } = picked;
            let pick = this.menu.as_ref().and_then(|open| open.choices.iter().find(|(one, _)| one == id).map(|(_, pick)| pick.clone()));
            if let Some(pick) = pick {
                this.take(pick, cx);
            }
            if *keep {
                this.refill_menu(cx);
            }
        });
        let dismissed = cx.subscribe_in(&dropdown, window, |this, _, _: &DismissEvent, window, cx| {
            this.menu = None;
            window.focus(&this.keys, cx);
            cx.notify();
        });
        let keys = dropdown.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| window.focus(&keys, cx));
        self.menu = Some(OpenMenu { which, dropdown, choices, _picked: picked, _dismissed: dismissed });
        cx.notify();
    }

    /// A menu left open after a toggle shows the filter as it now stands, which is not always what the row flipped to.
    fn refill_menu(&mut self, cx: &mut Context<Self>) {
        let Some(which) = self.menu.as_ref().map(|open| open.which) else { return };
        let (entries, choices) = self.menu_rows(which);
        if let Some(open) = self.menu.as_mut() {
            open.choices = choices;
            open.dropdown.update(cx, |dropdown, cx| {
                dropdown.entries = entries;
                cx.notify();
            });
        }
    }

    fn take(&mut self, pick: Pick, cx: &mut Context<Self>) {
        match pick {
            Pick::Stage(stage) => self.query.toggle_stage(stage),
            Pick::AllStages => self.query.stages.clear(),
            Pick::NotDone => self.query.stages = model::not_done(),
            Pick::Sub(id) => {
                let every: Vec<String> = self.names.iter().map(|(id, _)| id.clone()).chain(std::iter::once(model::NO_SUB_PROJECT.to_string())).collect();
                self.query.toggle_sub_project(&id, &every);
            }
            Pick::Column(column) => self.query.sorted_by(column),
            Pick::Group(group) => self.query.group = group,
        }
        self.relay(cx);
    }

    // ---- the field under the toolbar -------------------------------------------------------------

    fn open_strip(&mut self, kind: StripKind, window: &mut Window, cx: &mut Context<Self>) {
        if self.page != Page::All || self.project.is_none() {
            return;
        }
        self.menu = None;
        let placeholder = match kind {
            StripKind::NewIdea => "What is the idea",
            StripKind::SaveView => "Name of the view",
        };
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let entered = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.submit_strip(window, cx);
            }
        });
        let field = input.clone();
        window.defer(cx, move |window, cx| field.update(cx, |input, cx| input.focus(window, cx)));
        self.strip = Some(Strip { kind, input, _entered: entered });
        cx.notify();
    }

    fn close_strip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.strip.take().is_some() {
            window.focus(&self.keys, cx);
            cx.notify();
        }
    }

    fn submit_strip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(strip) = self.strip.as_ref() else { return };
        let (kind, text) = (strip.kind, strip.input.read(cx).value().trim().to_string());
        if text.is_empty() {
            return;
        }
        match kind {
            StripKind::NewIdea => self.add_idea(&text, cx),
            StripKind::SaveView => self.save_view(text, cx),
        }
        self.close_strip(window, cx);
    }

    fn save_view(&mut self, name: String, cx: &mut Context<Self>) {
        let Some(project) = self.project.clone() else { return };
        saved::save(&project, SavedView { name, mode: self.mode, query: self.query.clone() }, cx);
        self.views = saved::get(&project, cx);
        cx.notify();
    }

    // ---- acts on Fleet -------------------------------------------------------------------------

    fn port(&self, cx: &gpui::App) -> Option<u16> {
        match &self.source {
            Source::Live(fleet) => fleet.read(cx).held().port(),
            Source::Mock => None,
        }
    }

    fn add_idea(&mut self, title: &str, cx: &mut Context<Self>) {
        let Some(project) = self.project.clone() else { return };
        if let Source::Mock = self.source {
            if let Some(held) = self.mock_project.as_mut() {
                mock::add_row(held, title);
            }
            self.refresh(cx);
            return;
        }
        let (Some(port), Some(manifest)) = (self.port(cx), self.members.first().cloned()) else {
            crate::toasts::tell("The idea was not added: the project holds no repository or Fleet is not connected", cx);
            return;
        };
        let ask = wire::add(port, &manifest, &project, title, cx);
        cx.spawn(async move |_, cx| {
            if let Err(why) = ask.await {
                let _ = cx.update(|cx| why.tell("The idea was not added", cx));
            }
        })
        .detach();
    }

    /// A card let go over a column, or the key that moves an idea a stage over: the idea is drawn at the stage at once, and
    /// goes back where Fleet refuses.
    fn move_to(&mut self, id: &str, stage: IdeaStage, cx: &mut Context<Self>) {
        let Some(idea) = self.ideas.iter().find(|one| one.id == id) else { return };
        if model::drop_target(idea.stage, stage).is_none() {
            return;
        }
        if let Source::Mock = self.source {
            if let Some(held) = self.mock_project.as_mut() {
                mock::move_row(held, id, stage);
            }
            self.refresh(cx);
            return;
        }
        let Some(port) = self.port(cx) else {
            crate::toasts::tell("The idea was not moved: Fleet is not connected", cx);
            return;
        };
        let ask = wire::move_idea(port, id, stage, cx);
        self.ask_move(id, stage, ask, cx);
    }

    /// The stage a Job proposed, taken.
    fn confirm(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(stage) = self.ideas.iter().find(|one| one.id == id).and_then(|one| one.proposed.as_ref().map(|(stage, _)| *stage)) else { return };
        if let Source::Mock = self.source {
            if let Some(held) = self.mock_project.as_mut() {
                mock::move_row(held, id, stage);
            }
            self.refresh(cx);
            return;
        }
        let Some(port) = self.port(cx) else {
            crate::toasts::tell("The stage was not confirmed: Fleet is not connected", cx);
            return;
        };
        let ask = wire::confirm(port, id, cx);
        self.ask_move(id, stage, ask, cx);
    }

    fn ask_move(&mut self, id: &str, stage: IdeaStage, ask: Task<Result<ipc::Projects, crate::settings::wire::Refused>>, cx: &mut Context<Self>) {
        let was = self.base.iter().find(|one| one.id == id).and_then(|one| one.moved.as_ref().map(|moved| moved.id.clone()));
        self.pending.insert(id.to_string(), Pending { stage, was });
        self.rebuild(cx);
        let id = id.to_string();
        cx.spawn(async move |this, cx| {
            if let Err(why) = ask.await {
                let _ = this.update(cx, |this, cx| {
                    this.pending.remove(&id);
                    this.rebuild(cx);
                    why.tell("The idea was not moved", cx);
                });
            }
        })
        .detach();
    }

    // ---- keys ----------------------------------------------------------------------------------

    /// The ideas in the order the keys walk them: the table's rows top to bottom, or the board's cards column by column.
    fn walk_order(&self) -> Vec<usize> {
        match self.mode {
            Mode::Table => self.lines.iter().filter_map(|line| if let Line::Row { at, .. } = line { Some(*at) } else { None }).collect(),
            Mode::Board => self.lanes.iter().flat_map(|lane| lane.cards.iter().filter(|card| !card.ghost).map(|card| card.at)).collect(),
        }
    }

    fn selected_at(&self) -> Option<usize> {
        let id = self.selected.as_ref()?;
        self.ideas.iter().position(|idea| &idea.id == id)
    }

    /// Up and down through the ideas, and on the board left and right through the columns.
    fn step(&mut self, across: i32, down: i32, cx: &mut Context<Self>) {
        let order = self.walk_order();
        if order.is_empty() {
            return;
        }
        let here = self.selected_at();
        let next = match (self.mode, here) {
            (_, None) => order.first().copied(),
            (Mode::Table, Some(at)) => {
                let place = order.iter().position(|one| *one == at).unwrap_or(0) as i32;
                order.get((place + down).clamp(0, order.len() as i32 - 1) as usize).copied()
            }
            (Mode::Board, Some(at)) if across == 0 => {
                let lane = self.lanes.iter().find(|lane| lane.cards.iter().any(|card| !card.ghost && card.at == at));
                let cards: Vec<usize> = lane.map(|lane| lane.cards.iter().filter(|card| !card.ghost).map(|card| card.at).collect()).unwrap_or_default();
                let place = cards.iter().position(|one| *one == at).unwrap_or(0) as i32;
                cards.get((place + down).clamp(0, cards.len().max(1) as i32 - 1) as usize).copied()
            }
            (Mode::Board, Some(at)) => {
                let from = model::rank(self.ideas[at].stage) as i32;
                let mut to = from + across;
                let mut found = None;
                while (0..STAGES.len() as i32).contains(&to) {
                    if let Some(card) = self.lanes[to as usize].cards.iter().find(|card| !card.ghost) {
                        found = Some(card.at);
                        break;
                    }
                    to += across;
                }
                found.or(Some(at))
            }
        };
        if let Some(at) = next {
            self.selected = Some(self.ideas[at].id.clone());
            if self.mode == Mode::Table {
                if let Some(line) = self.lines.iter().position(|line| matches!(line, Line::Row { at: one, .. } if *one == at)) {
                    self.list.scroll_to_reveal_item(line);
                }
            }
            cx.notify();
        }
    }

    fn shift_stage(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(at) = self.selected_at() else { return };
        let Some(stage) = model::neighbour(self.ideas[at].stage, forward) else { return };
        let id = self.ideas[at].id.clone();
        self.move_to(&id, stage, cx);
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let modifiers = &event.keystroke.modifiers;
        if self.strip.is_some() {
            if key == "escape" {
                self.close_strip(window, cx);
                cx.stop_propagation();
            }
            return;
        }
        // An open menu keeps its own keys.
        if self.menu.is_some() {
            return;
        }
        if self.page == Page::All && !modifiers.platform && !modifiers.control {
            let handled = match (key, modifiers.alt) {
                ("n", false) if !modifiers.shift => {
                    self.open_strip(StripKind::NewIdea, window, cx);
                    true
                }
                ("up", false) => {
                    self.step(0, -1, cx);
                    true
                }
                ("down", false) => {
                    self.step(0, 1, cx);
                    true
                }
                ("left", false) if self.mode == Mode::Board => {
                    self.step(-1, 0, cx);
                    true
                }
                ("right", false) if self.mode == Mode::Board => {
                    self.step(1, 0, cx);
                    true
                }
                ("left", true) => {
                    self.shift_stage(false, cx);
                    true
                }
                ("right", true) => {
                    self.shift_stage(true, cx);
                    true
                }
                ("enter", false) => {
                    if let Some(id) = self.selected.clone() {
                        self.confirm(&id, cx);
                    }
                    true
                }
                ("escape", false) if self.selected.is_some() => {
                    self.selected = None;
                    cx.notify();
                    true
                }
                _ => false,
            };
            if handled {
                cx.stop_propagation();
                return;
            }
        }
        if crate::keymap::traverse(event, window, cx) {
            cx.stop_propagation();
        }
    }

    // ---- the pages in the left column ----------------------------------------------------------

    /// The notes of the project, then its sub projects, each a page, in the order Fleet lists them.
    fn pages_of(&self, kind: ProjectPageKind) -> Vec<&ProjectPageRef> {
        self.pages.iter().filter(|page| page.kind == kind).collect()
    }
}

impl Render for IdeasScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.draw(window, cx)
    }
}
