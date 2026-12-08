//! The Settings overlay: its state, its keys and its acts. Drawn in `view.rs`.
//!
//! **His departure from Classic (10 Nov 2026)**: Settings is not a title-bar tab but an overlay over the app,
//! 90% of the window, opened from the top-right menu, the macOS menu bar and ⌘,. Its search is cleared every
//! time it opens, and Esc clears a search first, then closes, the keys going back where they were.
//! Everything else is Classic's System page (`classic-final:apps/desktop/src/renderer/src/system-surface.tsx`).

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{prelude::*, px, App, Bounds, Focusable, Context, DismissEvent, Entity, FocusHandle, Keystroke, Pixels, SharedString, Subscription, Task, Window};
use gpui_component::input::{InputEvent, InputState, TextareaState};
use ipc::{Projects, ResolvedValues, SettingKind, SettingValue, SettingsList};

use super::entries::{self, Body, Entry};
use super::project::{Column, Editing, Key};
use super::wire::{Refused, Wire};
use crate::dropdown::{Dropdown, Picked};

/// What a typed setting is edited in: one line for a figure or a word, several for a list or a prompt.
pub enum Typed {
    Line(Entity<InputState>),
    Lines(Entity<TextareaState>),
}

impl Typed {
    pub fn text(&self, cx: &App) -> String {
        match self {
            Typed::Line(state) => state.read(cx).value().to_string(),
            Typed::Lines(state) => state.read(cx).value().to_string(),
        }
    }

    pub fn focus(&self, cx: &App) -> FocusHandle {
        match self {
            Typed::Line(state) => state.read(cx).focus_handle(cx),
            Typed::Lines(state) => state.read(cx).focus_handle(cx),
        }
    }

    fn set(&self, text: &str, window: &mut Window, cx: &mut App) {
        match self {
            Typed::Line(state) => state.update(cx, |state, cx| state.set_value(text.to_string(), window, cx)),
            Typed::Lines(state) => state.update(cx, |state, cx| state.set_value(text.to_string(), window, cx)),
        }
    }
}

/// A press on a meter: where it landed, and whether it has moved far enough to be a drag.
pub struct MeterPress {
    pub key: String,
    pub from: Pixels,
    pub dragged: bool,
}

/// How far a press moves before it is a drag and not a click.
const DRAG_FROM: f32 = 3.;

/// How far Shift with ← or → steps a meter.
const NUDGE_FAR: i64 = 10;

/// The keys of one setting's controls, so Tab and the arrows reach each of them.
pub struct Stops {
    pub control: FocusHandle,
    pub slider: FocusHandle,
    /// The More press of a stepped count; its Fewer press takes `control`.
    pub more: FocusHandle,
    pub save: FocusHandle,
    pub reset: FocusHandle,
}

/// Which project's values Settings edits, picked at the top of the sidebar, and what they come to.
pub struct Scope {
    /// The project picked; `None` is Every project.
    pub project: Editing,
    /// What every project uses: `GET /projects/values` for no project. `None` until Fleet has answered.
    pub every: Option<ResolvedValues>,
    /// What the project's values come to, and from which layer. `None` until read, and while Every project is picked.
    pub values: Option<ResolvedValues>,
    /// Every project as `GET /projects` last listed them: the picker's rows, each one's own block and its share switch.
    pub projects: Option<Projects>,
    /// The one write out, by its cell.
    pub saving: Option<(Key, Column)>,
    pub refused: Option<String>,
    pub share_refused: Option<String>,
    /// Each cell's key.
    pub cells: BTreeMap<(Key, Column), FocusHandle>,
    /// The picker's key.
    pub picker: FocusHandle,
    /// A project's Delete, asked and not yet answered.
    pub deleting: Option<super::delete::Deleting>,
    /// The confirm's keys: Delete, then Cancel.
    pub delete_stop: FocusHandle,
    pub cancel_stop: FocusHandle,
    /// A merge of two same-named projects, asked and not yet answered, and its card's keys: Swap, the share switch, one
    /// per differing value, then Merge (Cancel is `cancel_stop`).
    pub merging: Option<super::merge::Merging>,
    pub merge_swap: FocusHandle,
    pub merge_share: FocusHandle,
    pub merge_values: Vec<FocusHandle>,
    pub merge_confirm: FocusHandle,
    /// The Learned chip's key: Enter and Space take the keys to the value it is about (`SettingsOverlay::go_to`).
    pub learned: FocusHandle,
    /// The page's scroll, so a row asked for is brought into view.
    pub page_scroll: gpui::ScrollHandle,
    /// The value whose row is to be scrolled into view as the page next draws it: taken by the row that draws it.
    pub reveal: Rc<Cell<Option<Key>>>,
}

impl Scope {
    fn new(cx: &mut App) -> Scope {
        let cells = super::project::KEYS.into_iter().flat_map(|key| [(key, Column::Every), (key, Column::Own)]).map(|cell| (cell, cx.focus_handle().tab_stop(true))).collect();
        Scope { project: None, every: None, values: None, projects: None, saving: None, refused: None, share_refused: None, cells, picker: cx.focus_handle().tab_stop(true), deleting: None, delete_stop: cx.focus_handle(), cancel_stop: cx.focus_handle(), merging: None, merge_swap: cx.focus_handle(), merge_share: cx.focus_handle(), merge_values: ipc::VALUE_KEYS.iter().map(|_| cx.focus_handle()).collect(), merge_confirm: cx.focus_handle(), learned: cx.focus_handle().tab_stop(true), page_scroll: gpui::ScrollHandle::new(), reveal: Rc::new(Cell::new(None)) }
    }
}

/// What a dropdown open over Settings picks for.
pub enum Picking {
    Setting(String),
    Cell(Key, Column),
    /// A run's model on Models, by its place in `RUNS`.
    Run(usize),
    /// A run's agent on Models, by its place in `RUNS`.
    RunAgent(usize),
    /// The project Judges reads its list for, by its place among the projects.
    JudgeProject,
}

pub struct SettingsOverlay {
    pub wire: Wire,
    pub open: bool,
    back_to: Option<FocusHandle>,
    /// The Job on screen behind Settings, whose project ⌘, opens on.
    pub job_shown: Option<String>,
    pub focus: FocusHandle,
    /// The sidebar's keys: ↑ and ↓ move the pick while it holds them.
    pub side: FocusHandle,
    /// The entries' scroll, which brings the group of the entry picked into view.
    pub side_scroll: gpui::ScrollHandle,
    pub query: Entity<InputState>,
    /// The entry last picked, kept across opens; a search that hides it draws the first it found.
    pub picked: &'static str,
    /// settings.json as Fleet last answered. `None` while it is read.
    pub list: Option<SettingsList>,
    pub read_failed: Option<String>,
    /// The connection could not be reached when Settings opened, or since.
    pub live: bool,
    pub typed: BTreeMap<String, Typed>,
    pub stops: BTreeMap<String, Stops>,
    /// One save in flight for the whole page, as Classic's section allows (`SchemaSection`).
    pub saving: Option<String>,
    pub refused: BTreeMap<String, String>,
    pub scope: Scope,
    /// What opening settings.json answered when it did not open.
    pub file_said: Option<String>,
    pub file_stop: FocusHandle,
    /// A choice's list, open over Settings.
    pub popup: Option<(Entity<Dropdown>, Vec<Subscription>)>,
    /// The keys of a pane's own rows: `reach:<folder>` and `connectors:<id>`.
    pub panes: BTreeMap<String, FocusHandle>,
    /// Settings → Keyboard shortcuts.
    pub keyboard: super::keyboard::Keyboard,
    /// Settings → Theme: its field, and the mod rows under it.
    pub theme: super::theme::ThemeField,
    pub mods: super::mods::ModRows,
    /// Settings → Models.
    pub models: super::models::ModelsPage,
    pub macs: super::macs::MacsPage,
    /// Settings › Account: who he is on the forge and what signing in turns on.
    pub account: super::account::AccountPage,
    /// Settings › Claims store.
    pub store: super::store::StorePage,
    /// Settings › First mate.
    pub mate: super::first_mate::MatePage,
    pub sign_in_app: super::sign_in_app::SignInApp,
    /// Settings › Layout and Settings › Time: the preferences they write.
    pub prefs: super::prefs::Prefs,
    /// Settings › Ways of working: what the helper and Whisper said, and the sample.
    pub ways: super::ways::WaysPage,
    pub lanes: super::lanes::WorkflowLanes,
    pub lifecycles: super::lifecycles::LifecyclesPage,
    /// Settings → Workflows.
    pub workflows: super::workflows::WorkflowsPage,
    /// Pull requests › the review tools a rule runs on every pull request.
    pub review_rule: super::review_rule::ReviewRule,
    pub judge_rule: super::judge_rule::JudgeRule,
    /// Settings › Judges.
    pub judges: super::judges::JudgesPage,
    /// Where each slider's track was drawn last frame, by key, so a press reads as a figure.
    pub tracks: Rc<RefCell<BTreeMap<String, Bounds<Pixels>>>>,
    /// The press on a meter that has not been let go, so a click and a drag are told apart.
    pub meter: Option<MeterPress>,
    keys: Option<Subscription>,
    _typing: Vec<Subscription>,
    _read: Option<Task<()>>,
    pub(super) _save: Option<Task<()>>,
    /// Where a save goes in place of `POST /settings/save`, for a page that holds this as its store: Vitals sends each to
    /// `change_limit`. Given the list held and the changes; answered with the list as it then stands.
    pub save_to: Option<SaveTo>,
    /// What a typed setting's draft is kept under, `settings` unless the page holding this names its own.
    pub drafts_under: &'static str,
    /// How wide the page is drawn where a pane holds it in place of the overlay: the first mate's Does on its own.
    pub pane_wide: Option<Pixels>,
}

/// A save sent somewhere other than `POST /settings/save` (`SettingsOverlay::save_to`).
pub type SaveTo = Rc<dyn Fn(Option<&SettingsList>, BTreeMap<String, Option<SettingValue>>, &App) -> Task<Result<SettingsList, Refused>>>;

/// The ids a choice's entries carry in the dropdown: its place among the options.
pub const AT: [&str; 24] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20", "21", "22", "23"];

/// What a typed setting's field holds before anything is typed: a list one entry a line.
pub fn held_text(value: &SettingValue) -> String {
    match value {
        SettingValue::Text(text) => text.clone(),
        SettingValue::Integer(n) => n.to_string(),
        SettingValue::Float(n) => n.to_string(),
        SettingValue::List(items) => items.iter().filter_map(|item| if let SettingValue::Text(text) = item { Some(text.as_str()) } else { None }).collect::<Vec<_>>().join("\n"),
        SettingValue::Bool(on) => on.to_string(),
        SettingValue::Null | SettingValue::Map(_) => String::new(),
    }
}

/// The value a typed field would save, or `None` where it is not one the kind takes yet: a figure out of
/// range, or not whole.
pub fn typed_value(kind: &SettingKind, text: &str) -> Option<SettingValue> {
    match kind {
        SettingKind::Integer { min, max, .. } | SettingKind::Seconds { min, max } => {
            text.trim().parse::<i64>().ok().filter(|n| (min..=max).contains(&n)).map(SettingValue::Integer)
        }
        SettingKind::TextList => Some(SettingValue::List(text.lines().map(str::trim).filter(|line| !line.is_empty()).map(|line| SettingValue::Text(line.to_string())).collect())),
        SettingKind::Text | SettingKind::Prompt => Some(SettingValue::Text(text.to_string())),
        SettingKind::Boolean | SettingKind::Choice { .. } | SettingKind::Json => None,
    }
}

/// The first page a project sets, which Settings opens on from the project switcher.
pub const FIRST_VALUES: &str = "values:pull-requests";

/// The draft a typed setting keeps across a close and a restart (`drafts.rs`), under the page that holds it.
fn keep_key(under: &str, key: &str) -> String {
    format!("{under}:{key}")
}

impl SettingsOverlay {
    pub fn new(wire: Wire, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        let theme = super::theme::ThemeField::new(cx);
        let lanes = super::lanes::WorkflowLanes::new(cx);
        let lifecycles = super::lifecycles::LifecyclesPage::new(cx);
        let mut typing = vec![
            cx.subscribe_in(&query, window, |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.query_changed(cx);
                }
            }),
            // The theme's list opens when the keys reach its field, and shuts when they leave.
            cx.on_focus(&theme.focus, window, |this, _, cx| this.theme_focused(cx)),
            cx.on_blur(&theme.focus, window, |this, _, cx| this.theme_shut(cx)),
        ];
        // A first mate's contract kept from another place it is drawn is drawn here too (`first_mate.rs`).
        typing.push(cx.observe_global_in::<crate::jobs::first_mate::MateContracts>(window, |this, window, cx| this.mate_kept_elsewhere(window, cx)));
        // Settings Fleet publishes while this is open (the sign-in app's client id, written from the browser) are read again.
        if let Wire::Live(fleet) = &wire {
            let mut seen = fleet.read(cx).held().settings_stamp;
            let mut kit_seen = fleet.read(cx).held().kit_moved;
            typing.push(cx.observe_in(fleet, window, move |this, fleet, window, cx| {
                // `kit.changed`, folded: the Account page's Kit row reads the link again while it is open.
                let kit_now = fleet.read(cx).held().kit_moved;
                if kit_now != kit_seen {
                    kit_seen = kit_now;
                    if this.account_shown(cx) {
                        this.read_kit(cx);
                    }
                }
                let now = fleet.read(cx).held().settings_stamp;
                if now != seen {
                    seen = now;
                    if this.open {
                        this.read(window, cx);
                    }
                }
            }));
        }
        SettingsOverlay {
            wire,
            open: false,
            back_to: None,
            job_shown: None,
            focus: cx.focus_handle(),
            side: cx.focus_handle().tab_stop(true),
            side_scroll: gpui::ScrollHandle::new(),
            query,
            picked: entries::FIRST,
            list: None,
            read_failed: None,
            live: false,
            typed: BTreeMap::new(),
            stops: BTreeMap::new(),
            saving: None,
            refused: BTreeMap::new(),
            scope: Scope::new(cx),
            file_said: None,
            file_stop: cx.focus_handle().tab_stop(true),
            popup: None,
            panes: BTreeMap::new(),
            keyboard: super::keyboard::Keyboard::new(cx),
            theme,
            mods: super::mods::ModRows::default(),
            models: super::models::ModelsPage::new(window, cx),
            macs: super::macs::MacsPage::new(window, cx),
            account: super::account::AccountPage::new(),
            store: super::store::StorePage::new(window, cx),
            mate: super::first_mate::MatePage::new(window, cx),
            sign_in_app: super::sign_in_app::SignInApp::new(cx),
            prefs: super::prefs::Prefs::new(),
            ways: super::ways::WaysPage::new(cx),
            lanes,
            lifecycles,
            workflows: super::workflows::WorkflowsPage::new(window, cx),
            judges: super::judges::JudgesPage::new(window, cx),
            review_rule: super::review_rule::ReviewRule::new(window, cx),
            judge_rule: Default::default(),
            tracks: Rc::default(),
            meter: None,
            keys: None,
            _typing: typing,
            _read: None,
            _save: None,
            save_to: None,
            drafts_under: "settings",
            pane_wide: None,
        }
    }

    /// Open over whatever has the keys, editing `project`, by its id and name, or every project. With `values` it
    /// shows the first page a project sets, as the project switcher's Settings does; else the page it was on. The
    /// search is cleared every time, and settings.json is read again.
    pub fn show(&mut self, project: Editing, values: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            self.back_to = window.focused(cx);
        }
        self.open = true;
        self.query.update(cx, |query, cx| query.set_value("", window, cx));
        if values {
            self.picked = FIRST_VALUES;
        } else if entries::entry(self.picked).is_none() {
            self.picked = entries::FIRST;
        }
        self.edit(project, window, cx);
        self.read(window, cx);
        self.keyboard.listening = None;
        let bindings = self.wire.key_bindings(cx);
        self.keyboard.set(super::keyboard::Bindings::read(&bindings));
        self.theme.refused = None;
        self.mods.refused.clear();
        self.models.reopen();
        self.macs.reopen();
        self.store.reopen();
        self.mate.reopen();
        self.prefs.reopen();
        self.ways.reopen();
        self.lanes.reopen(cx);
        self.lifecycles.reopen(cx);
        self.mod_keys(cx);
        window.focus(&self.side, cx);
        let (me, here) = (cx.entity().downgrade(), window.window_handle().window_id());
        self.keys = Some(cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle().window_id() != here {
                return;
            }
            let Some(me) = me.upgrade() else { return };
            if me.update(cx, |this, cx| this.on_keystroke(&event.keystroke, window, cx)) {
                cx.stop_propagation();
            }
        }));
        cx.notify();
    }

    /// Shut it and give the keys back to whoever had them.
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.open = false;
        self.keys = None;
        self.popup = None;
        self.scope.deleting = None;
        self.scope.merging = None;
        self.mods.panel = None;
        match self.back_to.take() {
            Some(handle) => window.focus(&handle, cx),
            None => window.blur(cx),
        }
        cx.notify();
    }

    pub(super) fn read(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.live = self.wire.live(cx);
        let read = self.wire.settings(cx);
        self._read = Some(cx.spawn_in(window, async move |this, cx| {
            let answer = read.await;
            let _ = this.update_in(cx, |this, window, cx| match answer {
                Ok(list) => this.set_list(list, window, cx),
                Err(why) => {
                    this.read_failed = Some(why.said);
                    this.live = false;
                    cx.notify();
                }
            });
        }));
    }

    /// Fleet's settings.json, as a read or a save answered it. A field is made for each typed setting the first
    /// time it is seen; a value republished replaces what was typed, as Classic's field does, unless the person
    /// kept a draft of it.
    pub fn set_list(&mut self, list: SettingsList, window: &mut Window, cx: &mut Context<Self>) {
        let was = self.list.take();
        // A walk's switches are Settings' own list; over a live Fleet the connection has read the same list already.
        crate::switches::set_features(&list);
        // Every diff draws by Settings › Code, so a save there redraws them all.
        crate::diff::set_code(&list);
        cx.refresh_windows();
        for one in &list.settings {
            if !entries::drawn(one) && !super::limits::holds(one) {
                continue;
            }
            self.stops.entry(one.key.clone()).or_insert_with(|| Stops {
                control: cx.focus_handle().tab_stop(true),
                slider: cx.focus_handle().tab_stop(true),
                more: cx.focus_handle().tab_stop(true),
                save: cx.focus_handle().tab_stop(true),
                reset: cx.focus_handle().tab_stop(true),
            });
            let lines = match one.kind {
                SettingKind::Integer { .. } | SettingKind::Seconds { .. } | SettingKind::Text => Some(false),
                SettingKind::TextList | SettingKind::Prompt => Some(true),
                _ => None,
            };
            let Some(lines) = lines else { continue };
            let held = held_text(super::limits::current(one));
            if !self.typed.contains_key(&one.key) {
                let typed = if lines {
                    let rows = if matches!(one.kind, SettingKind::Prompt) { (8, 24) } else { (4, 4) };
                    Typed::Lines(cx.new(|cx| TextareaState::new(window, cx).auto_grow(rows.0, rows.1)))
                } else {
                    Typed::Line(cx.new(|cx| InputState::new(window, cx)))
                };
                let draft = crate::drafts::kept(&keep_key(self.drafts_under, &one.key), cx);
                typed.set(draft.as_deref().unwrap_or(&held), window, cx);
                let key = one.key.clone();
                let sub = match &typed {
                    Typed::Line(state) => cx.subscribe_in(state, window, move |this, _, event: &InputEvent, _, cx| this.typed_changed(&key, event, cx)),
                    Typed::Lines(state) => cx.subscribe_in(state, window, move |this, _, event: &InputEvent, _, cx| this.typed_changed(&key, event, cx)),
                };
                self._typing.push(sub);
                self.typed.insert(one.key.clone(), typed);
                continue;
            }
            // A republished value is the answer to a save: what was typed has gone, and the field reads it.
            let before = was.as_ref().and_then(|was| was.settings.iter().find(|row| row.key == one.key)).map(|row| held_text(super::limits::current(row)));
            if before.as_deref() != Some(held.as_str()) {
                if let Some(typed) = self.typed.get(&one.key) {
                    typed.set(&held, window, cx);
                }
                crate::drafts::clear(&keep_key(self.drafts_under, &one.key), cx);
            }
        }
        let reach = list.settings.iter().find(|one| one.key == super::view::REACH_FOLDERS).map(|one| super::view::reach_folders(Some(&one.value)));
        let mut rows: Vec<String> = reach.map(|(allow, block)| block.into_iter().chain(allow).map(|folder| format!("reach:{folder}")).collect()).unwrap_or_default();
        if list.settings.iter().any(|one| one.key == super::view::CONNECTORS_OFF) {
            rows.extend(self.wire.repositories(cx).unwrap_or_default().into_iter().map(|(id, _, _)| format!("connectors:{id}")));
        }
        self.panes.retain(|key, _| rows.contains(key));
        for row in rows {
            self.panes.entry(row).or_insert_with(|| cx.focus_handle().tab_stop(true));
        }
        self.read_failed = None;
        self.list = Some(list);
        cx.notify();
    }

    /// Take one folder off the list a Job's card always allows or blocks, the rest kept.
    pub fn remove_folder(&mut self, folder: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(one) = self.setting(super::view::REACH_FOLDERS) else { return };
        let (allow, block) = super::view::reach_folders(Some(&one.value));
        let kept = |list: Vec<String>| SettingValue::List(list.into_iter().filter(|one| one != folder).map(SettingValue::Text).collect());
        let value = SettingValue::Map([("allow".to_string(), kept(allow)), ("block".to_string(), kept(block))].into_iter().collect());
        self.save(super::view::REACH_FOLDERS.to_string(), Some(value), window, cx);
    }

    /// Turn one repository's connectors on or off. A switch put back where its armada.yml has it is unset, so
    /// it follows the file again; nothing set at all removes the key.
    pub fn switch_connectors(&mut self, id: &str, yml_off: bool, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        let mut set = super::view::connectors_set(self.setting(super::view::CONNECTORS_OFF).map(|one| &one.value));
        if on == !yml_off {
            set.remove(id);
        } else {
            set.insert(id.to_string(), !on);
        }
        let value = (!set.is_empty()).then(|| SettingValue::Map(set.into_iter().map(|(id, off)| (id, SettingValue::Bool(off))).collect()));
        self.save(super::view::CONNECTORS_OFF.to_string(), value, window, cx);
    }

    fn typed_changed(&mut self, key: &str, event: &InputEvent, cx: &mut Context<Self>) {
        if !matches!(event, InputEvent::Change) {
            return;
        }
        let Some(text) = self.typed.get(key).map(|typed| typed.text(cx)) else { return };
        let held = self.setting(key).map(|one| held_text(super::limits::current(one)));
        if held.as_deref() == Some(text.as_str()) {
            crate::drafts::clear(&keep_key(self.drafts_under, key), cx);
        } else {
            crate::drafts::keep(&keep_key(self.drafts_under, key), &text, cx);
        }
        cx.notify();
    }

    fn query_changed(&mut self, cx: &mut Context<Self>) {
        cx.notify();
    }

    pub fn setting(&self, key: &str) -> Option<&ipc::Setting> {
        self.list.as_ref()?.settings.iter().find(|one| one.key == key)
    }

    pub fn query_text(&self, cx: &App) -> String {
        self.query.read(cx).value().to_string()
    }

    /// The entries the sidebar lists now, in the order it draws them. Repository is listed once Fleet serves the
    /// switches it holds, as Classic lists it while `tokens.connectorsOff` is in the list.
    pub fn visible(&self, cx: &App) -> Vec<&'static Entry> {
        let query = self.query_text(cx);
        let found: Vec<&'static Entry> = entries::visible(&query, self.list.as_ref())
            .into_iter()
            .filter(|one| one.body != Body::Repository || self.setting(super::view::CONNECTORS_OFF).is_some())
            // Tracker and Fleet are listed once a mod of their kind is, as Classic's `made` lists them.
            .filter(|one| match one.body {
                Body::Mods(Some(kind)) => self.wire.mods(cx).iter().any(|row| row.kind == Some(kind)),
                _ => true,
            })
            // A section this Fleet's settings.json does not hold is left out once it has answered, not drawn blank.
            .filter(|one| match (one.body, &self.list) {
                (Body::Schema(ids), Some(list)) => ids.iter().any(|id| !entries::settings_in(list, id).is_empty()),
                (Body::Tuning, Some(list)) => super::tuning::any(list),
                _ => true,
            })
            .collect();
        entries::drawn_order(&found)
    }

    pub fn shown(&self, cx: &App) -> Option<&'static Entry> {
        entries::shown(self.picked, &self.visible(cx))
    }

    pub fn pick(&mut self, id: &'static str, cx: &mut Context<Self>) {
        self.picked = id;
        cx.notify();
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let visible = self.visible(cx);
        let Some(now) = self.shown(cx) else { return };
        let at = visible.iter().position(|one| one.id == now.id).unwrap_or(0) as isize;
        let next = (at + by).clamp(0, visible.len() as isize - 1) as usize;
        if self.picked != visible[next].id {
            crate::ui_sounds::moved();
        }
        self.picked = visible[next].id;
        // The entries scroll by part, as they are drawn: the picked one's part comes into view.
        let parts = super::view::side_parts(&visible);
        if let Some(at) = parts.iter().position(|(_, rows)| rows.iter().any(|one| one.id == self.picked)) {
            self.side_scroll.scroll_to_item(at);
        }
        cx.notify();
    }

    // ---- saving -------------------------------------------------------------------------------

    /// Send one change, or a reset where `value` is `None`. One save is out at a time; a refusal is drawn against
    /// the key Fleet names where this page holds it, else the key sent.
    pub fn save(&mut self, key: String, value: Option<SettingValue>, window: &mut Window, cx: &mut Context<Self>) {
        self.save_changes(key.clone(), [(key, value)].into_iter().collect(), window, cx);
    }

    /// Several changes sent as one save, held and refused against `key`: a model switched off moves every setting
    /// that names it in the same save, since Fleet refuses one that leaves any naming it.
    pub fn save_changes(&mut self, key: String, changes: BTreeMap<String, Option<SettingValue>>, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving.is_some() || !self.live {
            return;
        }
        self.saving = Some(key.clone());
        self.refused.remove(&key);
        let sent = match &self.save_to {
            Some(to) => to(self.list.as_ref(), changes, cx),
            None => self.wire.save(changes, cx),
        };
        self._save = Some(cx.spawn_in(window, async move |this, cx| {
            let answer = sent.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.saving = None;
                // Save and Reset go once the value is in force: the keys go to the setting's own control.
                let gone = this.stops.get(&key).is_some_and(|stops| stops.save.is_focused(window) || stops.reset.is_focused(window));
                if gone {
                    // A stepped count has a field made for it that is never drawn: its keys go to the press, not to that.
                    let typed = this.setting(&key).filter(|one| !super::limits::is_stepped(one)).and_then(|_| this.typed.get(&key));
                    let meter = this.setting(&key).is_some_and(super::view::slides);
                    let to = match (meter, typed) {
                        (true, _) => this.stops.get(&key).map(|stops| stops.slider.clone()),
                        (false, typed) => typed.map(|typed| typed.focus(cx)).or_else(|| this.stops.get(&key).map(|stops| stops.control.clone())),
                    };
                    if let Some(to) = to {
                        window.focus(&to, cx);
                    }
                }
                let taken = answer.is_ok();
                match answer {
                    Ok(list) => this.set_list(list, window, cx),
                    Err(refused) => this.refuse(&key, refused, cx),
                }
                this.models_saved(taken, window, cx);
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn refuse(&mut self, sent: &str, refused: Refused, cx: &mut Context<Self>) {
        // Taken from outside the overlay, the refusal is said where he is, and held for the page as well.
        if !self.open {
            let told = refused.clone();
            cx.defer(move |cx| told.tell("The setting was not saved", cx));
        }
        let at = refused.key.filter(|key| self.setting(key).is_some()).unwrap_or_else(|| sent.to_string());
        self.refused.insert(at, refused.said);
        cx.notify();
    }

    /// Save what is typed into a figure, a line, a list or a prompt.
    pub fn save_typed(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(one) = self.setting(key) else { return };
        let Some(text) = self.typed.get(key).map(|typed| typed.text(cx)) else { return };
        if text == held_text(super::limits::current(one)) {
            return;
        }
        let Some(value) = typed_value(&one.kind, &text) else { return };
        self.save(key.to_string(), Some(value), window, cx);
    }

    /// The slider moves what is typed; Save sends it.
    pub fn slide(&mut self, key: &str, to: i64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(typed) = self.typed.get(key) else { return };
        typed.set(&to.to_string(), window, cx);
        cx.notify();
    }

    /// A press on a meter: nothing moves until the pointer does, so a click can mean typing.
    pub fn meter_down(&mut self, key: &str, x: Pixels, window: &mut Window, cx: &mut Context<Self>) {
        self.meter = Some(MeterPress { key: key.to_string(), from: x, dragged: false });
        if let Some(stops) = self.stops.get(key) {
            window.focus(&stops.slider, cx);
        }
        cx.notify();
    }

    /// The pointer moves with the press held: past a few points it is a drag, and sets the value by its share.
    pub fn meter_moved(&mut self, key: &str, x: Pixels, to: Option<i64>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(press) = self.meter.as_mut().filter(|press| press.key == key) else { return };
        if !press.dragged && (x - press.from).abs() < px(DRAG_FROM) {
            return;
        }
        press.dragged = true;
        if let Some(to) = to {
            self.slide(key, to, window, cx);
        }
    }

    /// The press let go: a drag has set its value already, and a click without one is typing.
    pub fn meter_up(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(press) = self.meter.take() else { return };
        if press.key == key && !press.dragged {
            self.start_typing(key, window, cx);
        }
        cx.notify();
    }

    /// The meter's figure becomes the typed field, the keys in it.
    pub fn start_typing(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(typed) = self.typed.get(key) else { return };
        window.focus(&typed.focus(cx), cx);
        cx.notify();
    }

    /// Typing ends and the keys stay on the meter, which steps with the arrows again.
    pub fn leave_typing(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(stops) = self.stops.get(key) {
            window.focus(&stops.slider, cx);
        }
        cx.notify();
    }

    /// The meter whose figure holds the keys.
    fn typing_key(&self, window: &Window, cx: &App) -> Option<String> {
        self.stops.keys().find(|key| self.setting(key).is_some_and(super::view::slides) && self.typed.get(*key).is_some_and(|typed| typed.focus(cx).is_focused(window))).cloned()
    }

    /// The setting whose meter this stop is, where it is one.
    fn meter_of(&self, stop: &FocusHandle) -> Option<String> {
        self.stops.iter().find(|(key, stops)| stops.slider == *stop && self.setting(key).is_some_and(super::view::slides)).map(|(key, _)| key.clone())
    }

    pub fn open_file(&mut self, cx: &mut Context<Self>) {
        let Some(list) = self.list.clone() else {
            self.file_said = Some("Fleet has not said where settings.json is yet. It does once it answers.".into());
            cx.notify();
            return;
        };
        let opened = self.wire.open_file(&list, cx);
        cx.spawn(async move |this, cx| {
            let answer = opened.await;
            let _ = this.update(cx, |this, cx| {
                this.file_said = answer.err().map(|why| format!("This machine did not open it: {why}"));
                cx.notify();
            });
        })
        .detach();
    }

    // ---- choices ------------------------------------------------------------------------------

    /// Open a choice's list under its control. Picking an option saves it at once, as Classic's select does.
    pub fn open_choice(&mut self, picking: Picking, name: SharedString, options: Vec<(SharedString, bool)>, at: gpui::Point<gpui::Pixels>, from_keys: bool, window: &mut Window, cx: &mut Context<Self>) {
        let entries = options.into_iter().enumerate().take(AT.len()).map(|(n, (label, on))| crate::dropdown::Entry::Choice { id: AT[n], label, on }).collect();
        self.open_menu(picking, name, entries, Vec::new(), at, from_keys, window, cx);
    }

    /// The same, with rows of its own: each entry's id is `AT`'s at its place, and `tips` are said by those ids.
    #[allow(clippy::too_many_arguments)]
    pub fn open_menu(
        &mut self,
        picking: Picking,
        name: SharedString,
        entries: Vec<crate::dropdown::Entry>,
        tips: Vec<(&'static str, SharedString)>,
        at: gpui::Point<gpui::Pixels>,
        from_keys: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let back = window.focused(cx);
        let menu = cx.new(|cx| Dropdown::new(name, entries, at, gpui::Anchor::TopLeft, from_keys, cx).tips(tips));
        let picked = cx.subscribe_in(&menu, window, move |this, _, picked: &Picked, window, cx| {
            let Picked::Entry { id, .. } = picked;
            let Some(n) = AT.iter().position(|one| one == id) else { return };
            this.chose(&picking, n, window, cx);
        });
        let dismissed = cx.subscribe_in(&menu, window, move |this, _, _: &DismissEvent, window, cx| {
            this.popup = None;
            if let Some(back) = &back {
                window.focus(back, cx);
            }
            cx.notify();
        });
        let keys = menu.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| window.focus(&keys, cx));
        self.popup = Some((menu, vec![picked, dismissed]));
        cx.notify();
    }

    fn chose(&mut self, picking: &Picking, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        match picking {
            Picking::Setting(key) => {
                let Some(SettingKind::Choice { options }) = self.setting(key).map(|one| one.kind.clone()) else { return };
                let Some(word) = options.get(n) else { return };
                if self.setting(key).is_some_and(|one| *super::limits::current(one) == SettingValue::Text(word.clone())) {
                    return;
                }
                self.save(key.clone(), Some(SettingValue::Text(word.clone())), window, cx);
            }
            Picking::Cell(key, column) => self.chose_cell((*key, *column), n, window, cx),
            Picking::Run(at) => self.chose_run(*at, n, window, cx),
            Picking::RunAgent(at) => self.chose_run_agent(*at, n, window, cx),
            Picking::JudgeProject => self.chose_judge_project(n, window, cx),
        }
    }

    // ---- the values a project, or every project, sets ----------------------------------------------

    /// Edit `project`'s values, or every project's, and read what they come to.
    pub fn edit(&mut self, project: Editing, window: &mut Window, cx: &mut Context<Self>) {
        let scope = &mut self.scope;
        if scope.project != project {
            scope.values = None;
        }
        scope.project = project;
        scope.refused = None;
        scope.share_refused = None;
        self.read_scope(window, cx);
        cx.notify();
    }

    /// Read the projects, what every project uses and what the project picked comes to, each off the main
    /// thread. The review model's choices are the models the harness offers, read as Models reads them.
    pub(super) fn read_scope(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.read_models(cx);
        let picked = self.scope.project.clone();
        let (projects, every) = (self.wire.projects_now(cx), self.wire.every_values(cx));
        let values = picked.as_ref().map(|(id, _)| self.wire.values(id, cx));
        cx.spawn_in(window, async move |this, cx| {
            let projects = projects.await;
            let every = every.await;
            let values = match values {
                Some(read) => Some(read.await),
                None => None,
            };
            let _ = this.update_in(cx, |this, window, cx| {
                if let Ok(projects) = projects {
                    this.scope.projects = Some(projects);
                    this.read_review_rule(window, cx);
                    this.read_judge_rule(window, cx);
                }
                let scope = &mut this.scope;
                match every {
                    Ok(every) => scope.every = Some(every),
                    Err(why) => scope.refused = Some(why.said),
                }
                // An answer for a project no longer picked is let go.
                if scope.project == picked {
                    match values {
                        Some(Ok(values)) => scope.values = Some(values),
                        Some(Err(why)) => scope.refused = Some(why.said),
                        None => {}
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Open the picker's menu under it.
    pub fn open_picker(&mut self, from_keys: bool, window: &mut Window, cx: &mut Context<Self>) {
        let rows = super::project::picker_rows(&self.scope.project, self.scope.projects.as_ref(), crate::pairing::macs(cx));
        let name = self.scope.project.as_ref().map_or("Every project".to_string(), |(_, name)| name.clone());
        let at = super::view::bounds_of(window, cx, gpui::Role::ComboBox, &format!("Editing {name}")).map(|bounds| bounds.bottom_left()).unwrap_or_default();
        let back = window.focused(cx);
        // A project picked changes the page under the keys: the row that had them may be gone, so they go to the picker.
        let moved = Rc::new(std::cell::Cell::new(false));
        let was_moved = moved.clone();
        let menu = cx.new(|cx| Dropdown::new("Editing", rows, at, gpui::Anchor::TopLeft, from_keys, cx));
        let picked = cx.subscribe_in(&menu, window, move |this, _, picked: &Picked, window, cx| {
            let Picked::Entry { id, .. } = picked;
            let project = match *id {
                "every" => None,
                // His sheet for a new one opens over the app, where Settings was.
                "new-project" => {
                    this.close(window, cx);
                    crate::screens::open_new_project(cx);
                    return;
                }
                id if super::project::row_act(id).is_some() => {
                    let Some((act, n)) = super::project::row_act(id) else { return };
                    let Some(project) = this.scope.projects.as_ref().and_then(|all| all.projects.get(n)).map(|one| one.id.clone()) else { return };
                    match act {
                        super::project::RowAct::Delete => this.ask_delete(&project, window, cx),
                        super::project::RowAct::Merge => this.ask_merge(&project, window, cx),
                    }
                    return;
                }
                id => {
                    let Some(n) = AT.iter().position(|one| *one == id) else { return };
                    let Some(one) = this.scope.projects.as_ref().and_then(|all| all.projects.get(n)) else { return };
                    Some((one.id.clone(), one.name.clone()))
                }
            };
            was_moved.set(this.scope.project != project);
            this.edit(project, window, cx);
        });
        let dismissed = cx.subscribe_in(&menu, window, move |this, _, _: &DismissEvent, window, cx| {
            this.popup = None;
            // A sheet or a confirm the pick opened has the keys now.
            if this.open && this.scope.deleting.is_none() && this.scope.merging.is_none() {
                match &back {
                    _ if moved.get() => window.focus(&this.scope.picker, cx),
                    Some(back) => window.focus(back, cx),
                    None => {}
                }
            }
            cx.notify();
        });
        let keys = menu.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| window.focus(&keys, cx));
        self.popup = Some((menu, vec![picked, dismissed]));
        cx.notify();
    }

    /// Turn sharing with his other Macs on or off: `edit_project` with that field alone, and the switch takes what
    /// Fleet answers.
    pub fn flip_shared(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, _)) = self.scope.project.clone() else { return };
        let Some(on) = self.scope.projects.as_ref().and_then(|projects| super::project::shared_of(projects, &id)) else { return };
        if self.scope.saving.is_some() || !self.live {
            return;
        }
        self.scope.saving = Some((Key::Shared, Column::Own));
        self.scope.share_refused = None;
        let sent = self.wire.share_with_macs(&id, !on, cx);
        cx.spawn_in(window, async move |this, cx| {
            let answer = sent.await;
            let _ = this.update_in(cx, |this, _, cx| {
                this.scope.saving = None;
                match answer {
                    Ok(projects) => this.scope.projects = Some(projects),
                    Err(why) => this.scope.share_refused = Some(why.said),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Write one cell: the project's own block, or Kit's, read fresh, the one key set or taken out, and the block
    /// sent whole, so nothing else it sets is taken back. Then what they come to is read again.
    pub fn write_cell(&mut self, (key, column): (Key, Column), word: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        if self.scope.saving.is_some() || !self.live {
            return;
        }
        let project = self.scope.project.clone();
        if column == Column::Own && project.is_none() {
            return;
        }
        self.scope.saving = Some((key, column));
        self.scope.refused = None;
        let fresh_projects = self.wire.projects_now(cx);
        let fresh_every = self.wire.every_values(cx);
        cx.spawn_in(window, async move |this, cx| {
            let sent = match column {
                Column::Own => {
                    let projects = fresh_projects.await;
                    this.update_in(cx, |this, _, cx| {
                        let id = project.map(|(id, _)| id).unwrap_or_default();
                        let projects = projects?;
                        let own = projects.projects.iter().find(|one| one.id == id).ok_or_else(|| Refused::said(format!("there is no project {id}")))?.values.clone();
                        let values = super::project::with(own.as_ref(), key, word.as_deref());
                        let sent = this.wire.set_values(&id, values, cx);
                        Ok::<_, Refused>(cx.background_spawn(async move { sent.await.map(|_| ()) }))
                    })
                }
                Column::Every => {
                    let every = fresh_every.await;
                    this.update_in(cx, |this, _, cx| {
                        let kit = super::project::kit_own(&every?);
                        let values = super::project::with(Some(&kit), key, word.as_deref());
                        let sent = this.wire.save_kit_values(values, cx);
                        Ok::<_, Refused>(cx.background_spawn(async move { sent.await.map(|_| ()) }))
                    })
                }
            };
            let answer = match sent {
                Ok(Ok(task)) => task.await,
                Ok(Err(why)) => Err(why),
                Err(_) => return,
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.scope.saving = None;
                if let Err(why) = answer {
                    this.scope.refused = Some(why.said);
                }
                this.read_scope(window, cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    // ---- keys ---------------------------------------------------------------------------------

    /// The keys every stop in the detail takes, in the order Tab reaches them: the settings.json press, then
    /// each setting's control, its slider, Save and Reset where drawn.
    pub fn detail_stops(&self, window: &Window, cx: &App) -> Vec<FocusHandle> {
        let Some(shown) = self.shown(cx) else { return Vec::new() };
        let mut stops = Vec::new();
        if let Body::Values(_) = shown.body {
            return self.grid_stops(cx);
        }
        if let Body::Keyboard = shown.body {
            return self.keyboard.stops(&self.query_text(cx));
        }
        if let Body::Models = shown.body {
            return self.model_stops(cx);
        }
        if let Body::Lifecycles = shown.body {
            return self.lifecycles_stops(cx);
        }
        if let Body::Workflows = shown.body {
            return self.workflow_stops(window, cx);
        }
        if let Body::Store = shown.body {
            return self.store_stops(cx);
        }
        if let Body::FirstMate = shown.body {
            return self.mate_stops(cx);
        }
        if let Body::Shared = shown.body {
            return self.grid_stops(cx);
        }
        if let Body::Account = shown.body {
            return self.account_stops(cx);
        }
        if let Body::Layout = shown.body {
            return self.layout_stops(cx);
        }
        if let Body::Hidden = shown.body {
            return self.hidden_stops(cx);
        }
        if let Body::Time = shown.body {
            return self.time_stops(cx);
        }
        if let Body::Motion = shown.body {
            return self.motion_stops(cx);
        }
        if let Body::Ways = shown.body {
            return self.ways_stops(cx);
        }
        if let Body::Judges = shown.body {
            return self.judges_stops(cx);
        }
        if let Body::Theme = shown.body {
            let mut stops = vec![self.theme.focus.clone()];
            stops.extend(self.mod_stops(super::mods::Page::Theme, cx));
            return stops;
        }
        if let Some(page) = super::mods::page_of(shown.body) {
            return self.mod_stops(page, cx);
        }
        if let (Body::Schema(["limits"]), Some(list)) = (shown.body, &self.list) {
            return super::limits::stops(self, list, cx);
        }
        if let (Body::Tuning, Some(list)) = (shown.body, &self.list) {
            return super::tuning::stops(self, list, cx);
        }
        stops.push(self.file_stop.clone());
        let sections: Vec<&str> = match shown.body {
            Body::Schema(ids) => ids.to_vec(),
            Body::Features => vec!["features"],
            _ => Vec::new(),
        };
        for id in sections {
            stops.extend(self.section_stops(id, cx));
        }
        if let Body::Repository | Body::Features = shown.body {
            stops.extend(super::view::pane_stops(self, shown, cx));
        }
        let _ = window;
        stops
    }

    /// The stops of one settings.json section's rows: each control, its slider, Save and Reset where drawn.
    pub(super) fn section_stops(&self, id: &str, cx: &App) -> Vec<FocusHandle> {
        let mut stops = Vec::new();
        let Some(list) = &self.list else { return stops };
        for one in entries::settings_in(list, id) {
            let Some(held) = self.stops.get(&one.key) else { continue };
            match self.typed.get(&one.key) {
                _ if super::view::slides(one) => stops.push(held.slider.clone()),
                Some(typed) => stops.push(typed.focus(cx)),
                None => stops.push(held.control.clone()),
            }
            if self.dirty(&one.key, cx) || self.saving.as_deref() == Some(one.key.as_str()) {
                stops.push(held.save.clone());
            }
            if super::limits::changed(one) {
                stops.push(held.reset.clone());
            }
        }
        stops
    }

    /// Whether what is typed into a setting differs from the value in force.
    pub fn dirty(&self, key: &str, cx: &App) -> bool {
        let (Some(one), Some(typed)) = (self.setting(key), self.typed.get(key)) else { return false };
        typed.text(cx) != held_text(super::limits::current(one))
    }

    fn all_stops(&self, window: &Window, cx: &App) -> Vec<FocusHandle> {
        let mut stops = vec![self.scope.picker.clone(), self.query.read(cx).focus_handle(cx), self.side.clone()];
        stops.extend(self.detail_stops(window, cx));
        stops
    }

    /// Whether the keys are in a text input, asked of the focus path and nowhere else. gpui-component's input
    /// carries the `Input` key context on the element that holds its focus, so a field made tomorrow is in this
    /// answer without being listed; the theme field, which is not one, takes the same context where it is drawn.
    pub(super) fn in_text(&self, window: &Window) -> bool {
        window.context_stack().iter().any(|context| context.contains(crate::keymap::TEXT_BOX))
    }

    /// A key a text input takes as typing: a letter, figure or mark with no ⌘, ⌥ or ⌃, Space, and the keys that move
    /// or cut inside what it holds. Ahead of any pane, such a key is the input's.
    fn is_typing(key: &Keystroke) -> bool {
        let held = &key.modifiers;
        if held.platform || held.control || held.alt {
            return false;
        }
        key.key.chars().count() == 1 || matches!(key.key.as_str(), "space" | "left" | "right" | "home" | "end" | "backspace" | "delete")
    }

    fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.query.update(cx, |query, cx| query.focus(window, cx));
    }

    /// Tab and Shift+Tab, kept inside the overlay: past its last stop is its first.
    fn tab(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let stops = self.all_stops(window, cx);
        if stops.is_empty() {
            return;
        }
        // A meter is one stop, whether its figure is typed into or the keys are on the bar.
        let at = stops.iter().position(|one| one.is_focused(window) || self.meter_of(one).is_some_and(|key| self.typed.get(&key).is_some_and(|typed| typed.focus(cx).is_focused(window))));
        let next = match (at, back) {
            (None, false) => 0,
            (None, true) => stops.len() - 1,
            (Some(at), false) => (at + 1) % stops.len(),
            (Some(at), true) => (at + stops.len() - 1) % stops.len(),
        };
        match self.meter_of(&stops[next]) {
            Some(key) => self.start_typing(&key, window, cx),
            None => window.focus(&stops[next], cx),
        }
        cx.notify();
    }

    /// The overlay's own keys, ahead of the app's while it is open. `true` where one was taken.
    fn on_keystroke(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // The command palette over Settings takes every key, Esc included, until it closes.
        if crate::palette::is_up(cx) {
            return false;
        }
        // So does the file finder, and the file opened over Settings.
        if crate::file_view::is_up(cx) {
            return false;
        }
        // A project's Delete, asked, takes every key until it is answered.
        if self.delete_key(key, window, cx) {
            return true;
        }
        // A merge's card, asked, takes every key until it is answered.
        if self.merge_key(key, window, cx) {
            return true;
        }
        // A choice's list open over Settings takes its own keys.
        if self.popup.is_some() || self.review_rule_tune_open() {
            return false;
        }
        // The lanes take their own keys while they hold them; an Esc they leave comes back to `render_lanes`.
        let canvas = matches!(key.key.as_str(), "escape" | "enter" | "space" | "]" | "[" | "up" | "down" | "left" | "right");
        if canvas && !key.modifiers.platform && !key.modifiers.control && !key.modifiers.alt && (self.canvas_keyed(window, cx) || self.lifecycles_canvas_keyed(window, cx)) {
            return false;
        }
        // A mod's panel beside the page takes its own keys; Esc outside it puts it away.
        if let Some(opened) = &self.mods.panel {
            if key.key == "escape" && !opened.focus.contains_focused(window, cx) {
                self.close_panel(window, cx);
                return true;
            }
            return false;
        }
        // A key waiting for its binding takes the next key, whatever it is.
        if self.keyboard_key(key, window, cx) {
            return true;
        }
        // ⌘P opens the picker from anywhere in Settings, a page's own fields and the lanes' included.
        let held = &key.modifiers;
        if key.key == "p" && held.platform && !held.control && !held.alt && !held.shift {
            self.open_picker(true, window, cx);
            return true;
        }
        // The theme field types, and its list takes the arrows, Enter and Esc while it is open.
        if self.theme_key(key, window, cx) {
            return true;
        }
        // Whatever else is typed goes to the input that has the keys, and no page below takes it from there.
        if Self::is_typing(key) && self.in_text(window) {
            return false;
        }
        // A meter's figure takes Enter as its end, and the keys stay on the meter.
        if key.key == "enter" && !key.modifiers.platform && !key.modifiers.control && !key.modifiers.alt {
            if let Some(meter) = self.typing_key(window, cx) {
                self.leave_typing(&meter, window, cx);
                return true;
            }
            if let Some(meter) = self.stops.iter().find(|(_, stops)| stops.slider.is_focused(window)).map(|(key, _)| key.clone()) {
                self.start_typing(&meter, window, cx);
                return true;
            }
        }
        // A figure on a focused meter starts the typing, with that figure first.
        if key.key.len() == 1 && key.key.chars().all(|digit| digit.is_ascii_digit()) && !key.modifiers.platform && !key.modifiers.control && !key.modifiers.alt && !key.modifiers.shift {
            if let Some(meter) = self.stops.iter().find(|(_, stops)| stops.slider.is_focused(window)).map(|(key, _)| key.clone()) {
                if let Some(typed) = self.typed.get(&meter) {
                    typed.set(&key.key, window, cx);
                }
                self.start_typing(&meter, window, cx);
                return true;
            }
        }
        // Models' own keys: its filter, its rows, its switches, selects and efforts.
        if self.shown(cx).is_some_and(|shown| shown.body == Body::Models) && self.models_key(key, window, cx) {
            return true;
        }
        if self.shown(cx).is_some_and(|shown| shown.body == Body::Lifecycles) && self.lifecycles_key(key, window, cx) {
            return true;
        }
        if self.shown(cx).is_some_and(|shown| shown.body == Body::Workflows) && self.workflows_key(key, window, cx) {
            return true;
        }
        if self.shown(cx).is_some_and(|shown| shown.body == Body::Account) && (self.account_key(key, window, cx) || self.macs_key(key, window, cx)) {
            return true;
        }
        if self.shown(cx).is_some_and(|shown| shown.body == Body::Store) && self.store_key(key, window, cx) {
            return true;
        }
        if self.shown(cx).is_some_and(|shown| shown.body == Body::FirstMate) && self.mate_key(key, window, cx) {
            return true;
        }
        if self.shown(cx).is_some_and(|shown| shown.body == Body::Ways) && self.ways_key(key, window, cx) {
            return true;
        }
        if self.shown(cx).is_some_and(|shown| shown.body == Body::Judges) && self.judges_key(key, window, cx) {
            return true;
        }
        // A mod row's arrows: open and shut what it holds, and move between rows.
        if let Some(page) = self.shown(cx).and_then(|shown| super::mods::page_of(shown.body)) {
            if self.mods_key(page, key, window, cx) {
                return true;
            }
        }
        let mods = &key.modifiers;
        let bare = !mods.platform && !mods.control && !mods.alt;
        // Enter and Space open the picker where it holds the keys.
        if bare && matches!(key.key.as_str(), "enter" | "space" | "down") && self.scope.picker.is_focused(window) {
            self.open_picker(true, window, cx);
            return true;
        }
        if bare && matches!(key.key.as_str(), "enter" | "space") && self.scope.learned.is_focused(window) {
            self.go_to_learned(window, cx);
            return true;
        }
        if bare && self.grid_key(&key.key, window, cx) {
            return true;
        }
        if bare && matches!(key.key.as_str(), "left" | "right") && self.segment_key(&key.key, window, cx) {
            return true;
        }
        match key.key.as_str() {
            "escape" if bare => {
                if !self.query_text(cx).is_empty() {
                    self.query.update(cx, |query, cx| query.set_value("", window, cx));
                    // The page may change under the keys: unless they are in the search, they go to the entries.
                    if !self.query.read(cx).focus_handle(cx).is_focused(window) {
                        window.focus(&self.side, cx);
                    }
                    cx.notify();
                } else {
                    self.close(window, cx);
                }
                true
            }
            "f" if mods.platform && !mods.control && !mods.alt => {
                self.focus_search(window, cx);
                true
            }
            "/" if bare && !self.in_text(window) => {
                self.focus_search(window, cx);
                true
            }
            "tab" if !mods.platform && !mods.control && !mods.alt => {
                self.tab(mods.shift, window, cx);
                true
            }
            // ↓ from the search goes to the entries, as a list under a field does.
            "down" if bare && self.query.read(cx).focus_handle(cx).is_focused(window) => {
                window.focus(&self.side, cx);
                true
            }
            "up" | "down" if bare && self.side.is_focused(window) => {
                self.step(if key.key == "up" { -1 } else { 1 }, cx);
                true
            }
            "right" | "enter" if bare && self.side.is_focused(window) => {
                let first = self.detail_stops(window, cx).into_iter().next();
                if let Some(first) = first {
                    window.focus(&first, cx);
                }
                true
            }
            "left" if bare && !self.in_text(window) && !self.side.is_focused(window) && !self.on_slider(window) && !self.on_motion(window) => {
                window.focus(&self.side, cx);
                cx.notify();
                true
            }
            "left" | "right" if bare && self.on_slider(window) => {
                let by = if key.modifiers.shift { NUDGE_FAR } else { 1 };
                self.nudge(if key.key == "left" { -by } else { by }, window, cx);
                true
            }
            _ => false,
        }
    }

    /// A grid cell's keys: Enter and Space open its choices, or flip the share switch; Backspace and Delete clear a
    /// value the project sets; the arrows move between cells. ← from the first column is the sidebar's.
    fn grid_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if key == "escape" && self.review_rule_escape(window, cx) {
            return true;
        }
        if matches!(key, "enter" | "space" | "up" | "down") && (self.review_rule_key(key, window, cx) || self.judge_rule_key(key, window, cx)) {
            return true;
        }
        let Some(cell) = self.cell_focused(window) else { return false };
        match key {
            "enter" | "space" if cell.0 == Key::Shared => self.flip_shared(window, cx),
            "enter" | "space" => self.open_cell(cell, true, window, cx),
            "backspace" | "delete" if cell.1 == Column::Own => self.clear_cell(cell.0, window, cx),
            "left" | "right" | "up" | "down" => {
                let Some(to) = super::project::moved(&self.grid_of(cx), cell, key) else { return key != "left" };
                if let Some(handle) = self.scope.cells.get(&to) {
                    window.focus(handle, cx);
                }
                crate::ui_sounds::moved();
                cx.notify();
            }
            _ => return false,
        }
        true
    }

    /// ← and → on a choice drawn as segments move the pick to the next word and save it. ← from the first word is
    /// the sidebar's, as it is from a grid's first column.
    fn segment_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((name, options)) = self.stops.iter().find(|(_, stops)| stops.control.is_focused(window)).and_then(|(name, _)| match self.setting(name).map(|one| (&one.kind, held_text(super::limits::current(one)))) {
            Some((SettingKind::Choice { options }, now)) if options.len() <= super::rows::SEGMENTS_MAX => Some((name.clone(), (options.clone(), now))),
            _ => None,
        }) else {
            return false;
        };
        let (options, now) = options;
        let at = options.iter().position(|word| *word == now).unwrap_or(0);
        let to = if key == "left" { at.checked_sub(1) } else { Some(at + 1).filter(|to| *to < options.len()) };
        match to {
            Some(to) => {
                crate::ui_sounds::moved();
                self.chose(&Picking::Setting(name), to, window, cx);
                true
            }
            None => key == "right",
        }
    }

    fn on_slider(&self, window: &Window) -> bool {
        self.stops.values().any(|stops| stops.slider.is_focused(window))
    }

    /// ← and → on a meter move what is typed a step, and Shift with them ten.
    fn nudge(&mut self, by: i64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(key) = self.stops.iter().find(|(_, stops)| stops.slider.is_focused(window)).map(|(key, _)| key.clone()) else { return };
        let Some(one) = self.setting(&key) else { return };
        let (SettingKind::Integer { min, max, .. } | SettingKind::Seconds { min, max }) = one.kind else { return };
        let now = self.typed.get(&key).and_then(|typed| typed.text(cx).trim().parse::<i64>().ok()).unwrap_or(match *super::limits::current(one) {
            SettingValue::Integer(n) => n,
            _ => min,
        });
        self.slide(&key, (now + by).clamp(min, max), window, cx);
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, Modifiers, MouseButton, Role, TestAppContext, VisualTestContext};

    use super::super::mock::MockFleet;
    use super::super::wire::Wire;
    use super::*;

    const KEY: &str = "plan.downshiftAt";
    const METER: &str = "Offer a lower default at slider";

    /// Settings open on Plan, drawn, with the mock Fleet's 80 percent in its meter.
    fn opened(cx: &mut TestAppContext) -> (Entity<SettingsOverlay>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
            crate::keymap::install(&crate::keymap::Rebinding::default(), cx);
        });
        let (overlay, cx) = cx.add_window_view(|window, cx| SettingsOverlay::new(Wire::Mock(Box::new(MockFleet::new())), window, cx));
        cx.update(|window, cx| {
            overlay.update(cx, |this, cx| {
                this.show(None, false, window, cx);
                this.pick("fleet:plan", cx);
            })
        });
        cx.run_until_parked();
        draw(cx);
        (overlay, cx)
    }

    fn draw(cx: &mut VisualTestContext) {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    fn meter(cx: &mut VisualTestContext) -> gpui::Bounds<Pixels> {
        cx.update(|window, cx| cx.try_global::<crate::labels::LabelBook>().and_then(|book| book.find(window.window_handle().window_id(), Role::Slider, METER).map(|drawn| drawn.bounds)).expect("the meter is drawn"))
    }

    fn typed(overlay: &Entity<SettingsOverlay>, cx: &mut VisualTestContext) -> String {
        overlay.read_with(cx, |this, cx| this.typed.get(KEY).map(|typed| typed.text(cx)).expect("the figure is typed"))
    }

    fn typing(overlay: &Entity<SettingsOverlay>, cx: &mut VisualTestContext) -> bool {
        cx.update(|window, cx| overlay.read(cx).typed.get(KEY).is_some_and(|typed| typed.focus(cx).is_focused(window)))
    }

    /// A page of two cards is two columns where its room holds two of at least `view::COLUMN_MIN`, and one under that.
    #[gpui::test]
    fn two_cards_stand_side_by_side_where_the_page_is_wide_and_stacked_where_it_is_not(cx: &mut TestAppContext) {
        for (width, wide) in [(1400., true), (820., false)] {
            let (overlay, cx) = opened(cx);
            cx.update(|_, cx| overlay.update(cx, |this, cx| this.pick("bridge:ways", cx)));
            cx.simulate_resize(gpui::size(px(width), px(900.)));
            for _ in 0..3 {
                cx.update(|_, cx| overlay.update(cx, |_, cx| cx.notify()));
                draw(cx);
            }
            cx.update(|window, cx| {
                let card = |name: &str| super::super::view::bounds_of(window, cx, Role::Region, name).unwrap_or_else(|| panic!("{name} is drawn at {width}"));
                let (take, answer) = (card("Take Jobs in"), card("Answer Jobs"));
                if wide {
                    assert_eq!(take.top(), answer.top(), "at {width} the cards share a top");
                    assert!(take.right() <= answer.left(), "at {width} Answer Jobs is right of Take Jobs in");
                    assert!((take.size.width - answer.size.width).abs() < px(1.), "at {width} the columns are equal");
                    assert!(take.size.width >= px(420.), "at {width} a column is at least 420 wide, got {:?}", take.size.width);
                } else {
                    assert!(answer.top() >= take.bottom(), "at {width} Answer Jobs is under Take Jobs in");
                    assert_eq!(take.left(), answer.left(), "at {width} one column");
                }
            });
        }
    }

    #[gpui::test]
    fn a_drag_across_the_meter_sets_the_value_by_its_share(cx: &mut TestAppContext) {
        let (overlay, cx) = opened(cx);
        assert_eq!(typed(&overlay, cx), "80");
        let bounds = meter(cx);
        let y = bounds.center().y;
        cx.simulate_mouse_down(point(bounds.left() + bounds.size.width * 0.9, y), MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(point(bounds.left() + bounds.size.width * 0.5, y), MouseButton::Left, Modifiers::none());
        draw(cx);
        let half: i64 = typed(&overlay, cx).parse().expect("a figure");
        assert!((48..=53).contains(&half), "half across is about half of 1 to 100, got {half}");
        cx.simulate_mouse_move(point(bounds.left() + bounds.size.width * 0.25, y), MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(point(bounds.left() + bounds.size.width * 0.25, y), MouseButton::Left, Modifiers::none());
        draw(cx);
        let quarter: i64 = typed(&overlay, cx).parse().expect("a figure");
        assert!((24..=28).contains(&quarter), "a quarter across is about a quarter, got {quarter}");
        assert!(!typing(&overlay, cx), "a drag is not typing");
        assert!(overlay.read_with(cx, |this, _| this.meter.is_none()), "the press is over");
    }

    #[gpui::test]
    fn a_click_without_a_drag_types_and_enter_keeps_what_was_typed(cx: &mut TestAppContext) {
        let (overlay, cx) = opened(cx);
        let at = meter(cx).center();
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        draw(cx);
        assert_eq!(typed(&overlay, cx), "80", "a click moves nothing");
        assert!(typing(&overlay, cx), "the figure is the field now");
        cx.update(|window, cx| overlay.update(cx, |this, cx| this.typed.get(KEY).expect("typed").set("65", window, cx)));
        draw(cx);
        cx.simulate_keystrokes("enter");
        draw(cx);
        assert!(!typing(&overlay, cx), "Enter ends the typing");
        assert!(cx.update(|window, cx| overlay.read(cx).stops[KEY].slider.is_focused(window)), "the keys stay on the meter");
        assert_eq!(typed(&overlay, cx), "65");
        assert!(overlay.read_with(cx, |this, cx| this.dirty(KEY, cx)), "what was typed waits for Save");
    }

    #[gpui::test]
    fn arrows_step_by_one_and_shift_by_ten_within_the_range(cx: &mut TestAppContext) {
        let (overlay, cx) = opened(cx);
        cx.update(|window, cx| {
            let slider = overlay.read(cx).stops[KEY].slider.clone();
            window.focus(&slider, cx);
        });
        draw(cx);
        cx.simulate_keystrokes("right");
        assert_eq!(typed(&overlay, cx), "81");
        cx.simulate_keystrokes("left left");
        assert_eq!(typed(&overlay, cx), "79");
        cx.simulate_keystrokes("shift-left");
        assert_eq!(typed(&overlay, cx), "69");
        cx.simulate_keystrokes("shift-right shift-right shift-right");
        assert_eq!(typed(&overlay, cx), "99");
        cx.simulate_keystrokes("shift-right");
        assert_eq!(typed(&overlay, cx), "100", "the most stops it");
        cx.simulate_keystrokes("shift-left");
        assert_eq!(typed(&overlay, cx), "90");
        cx.simulate_keystrokes("4");
        draw(cx);
        assert!(typing(&overlay, cx), "a figure starts the typing");
        assert_eq!(typed(&overlay, cx), "4", "with that figure first");
    }
}
