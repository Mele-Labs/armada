//! The Vitals page: this Mac's load, memory, Checks, compiler, Drones and disk over the last day, each tile with its graph against
//! the settings that limit it, and those settings in the tile's foot. Under them, the machine by Job: its CPU stacked by Job over
//! the span, and a row a Job with Fleet and other apps closing the list. A setting changed there moves its dashed line at once, in the
//! accent while it is only typed, and is sent to Fleet's `change_limit`: the foot's controls are Settings › Limits' own, drawn by a
//! Settings overlay this page holds as its store, whose saves go to that route here. Every change lands in the Limit changes tile
//! with an Undo.
//!
//! It reads `get_vitals` for the span the switch names (`wire.rs`) when it is entered and when the span changes, and adds each
//! `vitals.changed` reading the connection folds; a gap in the stream reads it again. The mock scenarios answer the same calls from
//! the fixtures (`mock.rs`), so mock and live share one path. Like Usage it is a place of the Cockpit's screen
//! (`cockpit.rs`), reached by name from the palette or by `open_vitals`.

mod mock;
pub mod model;
#[cfg(test)]
mod tests;
mod view;
pub mod walk;
mod wire;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use gpui::{prelude::*, App, Context, Entity, FocusHandle, Global, KeyDownEvent, ScrollHandle, Subscription, Task, Window};
use gpui_component::input::InputEvent;
use ipc::{ChangeLimit, DiskCleanup, LimitChange, LimitChanged, SettingKind, SettingValue, SettingsList, Vitals};

use crate::fleet::{FleetConnection, VitalsMoved};
use crate::keymap::Act;
use crate::settings::mock::MockFleet;
use crate::settings::overlay::{typed_value, SaveTo, SettingsOverlay, Typed};
use crate::settings::wire::{Refused, Wire};
use model::{Change, Cleanup, Control, Face, Limit, Limits, Span, Tile, WINDOWS};

/// Set once a Vitals page exists in the app, so the palette offers the row that brings it up.
pub struct Mounted;

impl Global for Mounted {}

/// Where the reading comes from.
#[derive(Clone)]
enum Source {
    Live(Entity<FleetConnection>),
    /// The mock scenario, and the fixtures' Fleet that answers it.
    Mock(&'static str, Rc<RefCell<mock::MockVitals>>),
}

/// `change_limit`, to Fleet or to the fixtures' stand-in for it.
fn send(source: &Source, ask: &ChangeLimit, cx: &App) -> Task<Result<LimitChanged, Refused>> {
    match source {
        Source::Live(fleet) => match fleet.read(cx).held().port() {
            Some(port) => wire::change(port, ask, cx),
            None => crate::settings::wire::unreachable(),
        },
        Source::Mock(_, fleet) => Task::ready(fleet.borrow_mut().change(ask)),
    }
}

/// `clean_disk`, to Fleet or to the fixtures' stand-in for it, which takes a moment to answer so the page shows it working.
fn clean_disk(source: &Source, cx: &App) -> Task<Result<DiskCleanup, Refused>> {
    match source {
        Source::Live(fleet) => match fleet.read(cx).held().port() {
            Some(port) => wire::cleanup(port, cx),
            None => crate::settings::wire::unreachable(),
        },
        Source::Mock(_, fleet) => {
            let (fleet, wait) = (fleet.clone(), cx.background_executor().timer(MOCK_CLEANUP));
            cx.foreground_executor().spawn(async move {
                wait.await;
                fleet.borrow_mut().clean()
            })
        }
    }
}

/// How long the fixtures' Fleet takes to clean the disk.
const MOCK_CLEANUP: std::time::Duration = std::time::Duration::from_millis(1_800);

/// The limits' saves sent as `change_limit`: a Reset is a change to what ships. While one is out, the value it sends is held in
/// `pending`, so the line moves before Fleet answers; the change Fleet logged is left in `logged` for the page's log.
fn save_to(source: Source, pending: Rc<RefCell<BTreeMap<String, SettingValue>>>, logged: Rc<RefCell<Vec<LimitChange>>>) -> SaveTo {
    Rc::new(move |list: Option<&SettingsList>, changes: BTreeMap<String, Option<SettingValue>>, cx: &App| {
        let Some((key, value)) = changes.into_iter().next() else { return Task::ready(Err(Refused::said("Nothing was changed"))) };
        let shipped = list.and_then(|list| list.settings.iter().find(|one| one.key == key)).map(|one| one.default.clone());
        let Some(value) = value.or(shipped) else { return Task::ready(Err(Refused::said(format!("`{key}` is not a limit the Vitals page draws")))) };
        let path = list.map(|list| list.path.clone()).unwrap_or_default();
        pending.borrow_mut().insert(key.clone(), value.clone());
        let sent = send(&source, &ChangeLimit { key: Some(key.clone()), value: Some(value), undo: None }, cx);
        let (pending, logged) = (pending.clone(), logged.clone());
        cx.foreground_executor().spawn(async move {
            let answer = sent.await;
            pending.borrow_mut().remove(&key);
            answer.map(|changed| {
                logged.borrow_mut().push(changed.change);
                SettingsList { path, refused: None, settings: changed.limits }
            })
        })
    })
}

/// A change Fleet logged put in the log held, newest first, and the change it undid marked so.
fn merge(log: &mut Vec<LimitChange>, change: LimitChange) {
    if let Some(undone) = change.undoes.and_then(|undone| log.iter_mut().find(|one| one.id == undone)) {
        undone.undone_by = Some(change.id);
    }
    if !log.iter().any(|one| one.id == change.id) {
        log.insert(0, change);
    }
}

pub struct VitalsScreen {
    pub within: FocusHandle,
    /// A stop a tile, in `Tile::ALL`'s order: the arrows move between them and Tab goes on into the tile's settings.
    tiles: Vec<FocusHandle>,
    /// The Disk tile's Cleanup button.
    cleanup_stop: FocusHandle,
    /// Where the last press of it stands.
    cleanup: Cleanup,
    cleaning: Option<Task<()>>,
    /// The Undo of each row of the change log, by the change's id.
    undo_stops: BTreeMap<u64, FocusHandle>,
    source: Source,
    span: Span,
    /// Fleet's answer for a span, with each reading `vitals.changed` has added since.
    vitals: Option<Vitals>,
    /// The read Fleet refused or could not make, where nothing is held for the span shown.
    failed: Option<String>,
    /// The change log's rows, newest first.
    changes: Vec<Change>,
    faces: Vec<Face>,
    /// Each Job's colour, given the first time the page sees it and kept while the page is open.
    hues: model::Hues,
    by_job: model::ByJob,
    /// The settings and their controls: Settings › Limits' own, saving through `change_limit`.
    limits: Entity<SettingsOverlay>,
    /// The value each change on its way to Fleet sends, by key.
    pending: Rc<RefCell<BTreeMap<String, SettingValue>>>,
    /// The changes Fleet answered a save with, for the log.
    logged: Rc<RefCell<Vec<LimitChange>>>,
    /// The typed figures whose Enter saves them.
    entering: BTreeSet<String>,
    /// The tile the keys were last on.
    at: usize,
    scroll: ScrollHandle,
    entered: bool,
    /// The port the last read was made on, so a Fleet that came back is read again.
    read_port: Option<u16>,
    /// A gap in the stream may have lost a reading: the page reads again when it is next entered.
    lost: bool,
    work: Option<Task<()>>,
    undoing: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl VitalsScreen {
    /// On Fleet: `get_vitals` when entered, and `vitals.changed` as the connection folds it.
    pub fn live(fleet: &Entity<FleetConnection>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self::new(Source::Live(fleet.clone()), window, cx);
        this._subs.push(cx.subscribe_in(fleet, window, |this, _, moved: &VitalsMoved, window, cx| this.moved(moved, window, cx)));
        this._subs.push(cx.observe_in(fleet, window, |this, fleet, window, cx| {
            if this.entered && fleet.read(cx).held().port() != this.read_port {
                this.read(window, cx);
            }
        }));
        this
    }

    /// On the mock reading of the scenario last named, tonight's stall unless it names another.
    pub fn mock(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let scenario = if crate::data_source::get().scenario_is(mock::LOADING) { mock::LOADING } else { mock::STALL };
        let mut this = Self::new(Source::Mock(scenario, Rc::new(RefCell::new(mock::MockVitals::new()))), window, cx);
        this.read(window, cx);
        this
    }

    fn new(source: Source, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.set_global(Mounted);
        let pending: Rc<RefCell<BTreeMap<String, SettingValue>>> = Rc::default();
        let logged: Rc<RefCell<Vec<LimitChange>>> = Rc::default();
        let to = save_to(source.clone(), pending.clone(), logged.clone());
        let limits = cx.new(|cx| {
            let mut limits = SettingsOverlay::new(Wire::Mock(Box::new(MockFleet::new())), window, cx);
            limits.save_to = Some(to);
            limits.drafts_under = "vitals";
            limits.live = true;
            limits
        });
        let subs = vec![cx.observe(&limits, |this, _, cx| this.limits_moved(cx))];
        VitalsScreen {
            within: cx.focus_handle(),
            tiles: Tile::ALL.iter().map(|_| cx.focus_handle().tab_stop(true)).collect(),
            cleanup_stop: cx.focus_handle().tab_stop(true),
            cleanup: Cleanup::Idle,
            cleaning: None,
            undo_stops: BTreeMap::new(),
            source,
            span: Span::Hour,
            vitals: None,
            failed: None,
            changes: Vec::new(),
            faces: Vec::new(),
            hues: model::Hues::new(),
            by_job: model::ByJob::default(),
            limits,
            pending,
            logged,
            entering: BTreeSet::new(),
            at: 0,
            scroll: ScrollHandle::new(),
            entered: false,
            read_port: None,
            lost: false,
            work: None,
            undoing: None,
            _subs: subs,
        }
    }

    // ---- reading -----------------------------------------------------------------------------

    /// Ask for the span the switch names. What is drawn stays until the answer comes.
    fn read(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let span = self.span;
        self.lost = false;
        match &self.source {
            Source::Mock(mock::LOADING, _) => {}
            Source::Mock(_, fleet) => {
                let answer = fleet.borrow().vitals(span);
                self.arrived(span, Ok(answer), window, cx);
            }
            Source::Live(fleet) => {
                let Some(port) = fleet.read(cx).held().port() else {
                    self.read_port = None;
                    self.work = None;
                    self.arrived(span, Err("Fleet is not connected".into()), window, cx);
                    return;
                };
                self.read_port = Some(port);
                let ask = wire::vitals(port, span, cx);
                self.work = Some(cx.spawn_in(window, async move |this, cx| {
                    let answer = ask.await.map_err(|why| why.said);
                    let _ = this.update_in(cx, |this, window, cx| this.arrived(span, answer, window, cx));
                }));
            }
        }
    }

    /// Fleet's answer for `span`. An answer for a span the switch has left is dropped; a failed read keeps what is drawn for the
    /// span shown, and says why where nothing is.
    fn arrived(&mut self, span: Span, answer: Result<Vitals, String>, window: &mut Window, cx: &mut Context<Self>) {
        if span != self.span {
            return;
        }
        match answer {
            Ok(vitals) => {
                self.failed = None;
                let path = self.limits.read(cx).list.as_ref().map(|list| list.path.clone()).unwrap_or_default();
                let list = SettingsList { path, refused: None, settings: vitals.limits.clone() };
                self.limits.update(cx, |limits, cx| limits.set_list(list, window, cx));
                self.vitals = Some(vitals);
                self.watch_typed(window, cx);
            }
            Err(why) => {
                if self.vitals.as_ref().map(|held| held.span) != Some(span.wire()) {
                    self.failed = Some(why);
                }
            }
        }
        self.settle(cx);
    }

    /// Enter in a typed figure saves it, as Save beside it does. A field is made the first time its setting is listed.
    fn watch_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let lines: Vec<(String, Entity<gpui_component::input::InputState>)> =
            self.limits.read(cx).typed.iter().filter(|(key, _)| !self.entering.contains(*key)).filter_map(|(key, typed)| if let Typed::Line(state) = typed { Some((key.clone(), state.clone())) } else { None }).collect();
        for (key, state) in lines {
            self.entering.insert(key.clone());
            self._subs.push(cx.subscribe_in(&state, window, move |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.limits.update(cx, |limits, cx| limits.save_typed(&key, window, cx));
                }
            }));
        }
    }

    /// `vitals.changed`, a batch at a time: each reading is added to the span held and the gate follows the last; a change to a
    /// limit brings the log whole. A gap in the stream reads the page again.
    fn moved(&mut self, moved: &VitalsMoved, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(vitals) = self.vitals.as_mut() {
            let span = Span::of(vitals.span);
            for changed in &moved.changed {
                if let Some(reading) = &changed.reading {
                    model::append(&mut vitals.readings, reading.clone(), span);
                }
                vitals.gate = changed.gate;
                if !changed.changes.is_empty() {
                    vitals.changes = changed.changes.clone();
                }
            }
        }
        if moved.lost {
            self.lost = true;
        }
        if !self.entered {
            return;
        }
        if self.lost {
            self.read(window, cx);
        }
        self.settle(cx);
    }

    /// The limits as the page stands on them: a change on its way to Fleet counts at the value it sends, and a figure typed and
    /// not saved counts, marked as such.
    fn limits_now(&self, cx: &App) -> Limits {
        let store = self.limits.read(cx);
        let Some(list) = store.list.as_ref() else { return Limits::new() };
        let pending = self.pending.borrow();
        list.settings
            .iter()
            .filter_map(|one| {
                let held = match pending.get(&one.key).unwrap_or(crate::settings::limits::current(one)) {
                    SettingValue::Integer(n) => *n as f64,
                    _ => return None,
                };
                let typed = store.dirty(&one.key, cx).then(|| store.typed.get(&one.key).map(|typed| typed.text(cx))).flatten().and_then(|text| typed_value(&one.kind, &text));
                Some((one.key.clone(), match typed {
                    Some(SettingValue::Integer(n)) if !pending.contains_key(&one.key) => Limit { at: n as f64, unsaved: true },
                    _ => Limit { at: held, unsaved: false },
                }))
            })
            .collect()
    }

    /// The store moved: what was typed, a save sent, or a save answered, whose change joins the log.
    fn limits_moved(&mut self, cx: &mut Context<Self>) {
        let logged: Vec<LimitChange> = self.logged.borrow_mut().drain(..).collect();
        if let Some(vitals) = self.vitals.as_mut() {
            for change in logged {
                merge(&mut vitals.changes, change);
            }
        }
        self.settle(cx);
    }

    fn settle(&mut self, cx: &mut Context<Self>) {
        let limits = self.limits_now(cx);
        if let Some(vitals) = &self.vitals {
            self.faces = model::faces(vitals, &limits);
            self.changes = model::log(&vitals.changes);
            model::hued(&vitals.readings, &mut self.hues);
            self.by_job = model::by_job(vitals, &self.hues);
        }
        for change in &self.changes {
            if !self.undo_stops.contains_key(&change.id) {
                self.undo_stops.insert(change.id, cx.focus_handle().tab_stop(true));
            }
        }
        let ids: Vec<u64> = self.changes.iter().map(|change| change.id).collect();
        self.undo_stops.retain(|id, _| ids.contains(id));
        cx.notify();
    }

    // ---- what the keys do ------------------------------------------------------------------

    /// The tile the keys are in, or on.
    fn tile_now(&self, window: &Window, cx: &App) -> usize {
        self.tiles.iter().position(|tile| tile.contains_focused(window, cx)).unwrap_or(self.at)
    }

    fn focus_tile(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tile) = self.tiles.get(at) else { return };
        if at != self.at {
            crate::ui_sounds::moved();
        }
        self.at = at;
        window.focus(tile, cx);
        self.scroll.scroll_to_item(at / 2);
        cx.notify();
    }

    /// The setting the keys are on: one of the tile's controls, or the tile itself, which stands for its first setting.
    fn key_now(&self, window: &Window, cx: &App) -> Option<String> {
        let tile = Tile::ALL[self.tile_now(window, cx)];
        let store = self.limits.read(cx);
        let on = tile.keys().iter().find(|key| {
            let stops = store.stops.get(**key);
            let typed = store.typed.get(**key).is_some_and(|typed| typed.focus(cx).is_focused(window));
            typed || stops.is_some_and(|stops| [&stops.control, &stops.more, &stops.save, &stops.reset].iter().any(|stop| stop.is_focused(window)))
        });
        let resting = self.tiles.iter().any(|stop| stop.is_focused(window));
        on.or_else(|| resting.then(|| tile.keys().first()).flatten()).map(|key| key.to_string())
    }

    /// Whether the keys are on the window switch of the load tile, where the side arrows move the pick.
    fn on_windows(&self, window: &Window, cx: &App) -> bool {
        self.limits.read(cx).stops.get("limits.loadWindow").is_some_and(|stops| stops.control.is_focused(window))
    }

    /// Save a setting, as its own control would.
    pub(crate) fn save(&mut self, key: &str, value: Option<SettingValue>, window: &mut Window, cx: &mut Context<Self>) {
        let key = key.to_string();
        self.limits.update(cx, |limits, cx| limits.save(key, value, window, cx));
    }

    /// + and −: the setting a step up or down, kept inside its range, and saved. A window moves to the next or the previous.
    fn step(&mut self, by: i64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(key) = self.key_now(window, cx) else { return };
        let Some(one) = self.limits.read(cx).setting(&key).cloned() else { return };
        let SettingValue::Integer(now) = *crate::settings::limits::current(&one) else { return };
        let to = match (model::control_of(&key), &one.kind) {
            (Control::Windows, _) => {
                let at = WINDOWS.iter().position(|one| *one == now).unwrap_or(0) as i64;
                WINDOWS[(at + by).clamp(0, WINDOWS.len() as i64 - 1) as usize]
            }
            (_, SettingKind::Integer { min, max, .. }) => crate::settings::limits::stepped(now, by, *min, *max),
            (_, SettingKind::Seconds { min, max }) => crate::settings::limits::stepped(now, by * if *max > 600 { 60 } else { 5 }, *min, *max),
            _ => return,
        };
        if to != now {
            self.save(&key, Some(SettingValue::Integer(to)), window, cx);
        }
    }

    /// r: the setting back to what ships.
    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(key) = self.key_now(window, cx) else { return };
        if self.limits.read(cx).setting(&key).is_some_and(|one| *crate::settings::limits::current(one) != one.default) {
            self.save(&key, None, window, cx);
        }
    }

    /// u, or Undo on a row: `change_limit` puts the limit back to what it was before that change, and the row leaves the log once
    /// Fleet has. The line moves at once.
    pub(crate) fn undo(&mut self, id: Option<u64>, window: &mut Window, cx: &mut Context<Self>) {
        let id = id.or_else(|| self.undo_stops.iter().find(|(_, stop)| stop.is_focused(window)).map(|(id, _)| *id)).or_else(|| {
            let on_log = self.tiles.get(Tile::ALL.iter().position(|tile| *tile == Tile::Changes).unwrap_or(0)).is_some_and(|stop| stop.is_focused(window));
            on_log.then(|| self.changes.first().map(|change| change.id)).flatten()
        });
        let Some(change) = id.and_then(|id| self.changes.iter().find(|change| change.id == id)).cloned() else { return };
        if self.undoing.is_some() || self.limits.read(cx).saving.is_some() {
            return;
        }
        let key = change.key.clone();
        self.pending.borrow_mut().insert(key.clone(), change.from.clone());
        let sent = send(&self.source, &ChangeLimit { undo: Some(change.id), ..ChangeLimit::default() }, cx);
        self.undoing = Some(cx.spawn_in(window, async move |this, cx| {
            let answer = sent.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.pending.borrow_mut().remove(&key);
                this.undoing = None;
                match answer {
                    Ok(changed) => {
                        if let Some(vitals) = this.vitals.as_mut() {
                            merge(&mut vitals.changes, changed.change);
                        }
                        let path = this.limits.read(cx).list.as_ref().map(|list| list.path.clone()).unwrap_or_default();
                        let list = SettingsList { path, refused: None, settings: changed.limits };
                        this.limits.update(cx, |limits, cx| limits.set_list(list, window, cx));
                    }
                    Err(refused) => {
                        let told = refused.clone();
                        this.limits.update(cx, |limits, cx| {
                            limits.refused.insert(key.clone(), refused.said);
                            cx.notify();
                        });
                        cx.defer(move |cx| told.tell("The change was not undone", cx));
                    }
                }
                this.settle(cx);
            });
        }));
        self.settle(cx);
    }

    /// Cleanup on the Disk tile: Fleet frees disk space now, one press at a time. The button works while it is out, and the tile
    /// says what was freed once Fleet answers.
    pub(crate) fn clean(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.cleanup == Cleanup::Running {
            return;
        }
        self.cleanup = Cleanup::Running;
        let sent = clean_disk(&self.source, cx);
        self.cleaning = Some(cx.spawn_in(window, async move |this, cx| {
            let answer = sent.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.cleaning = None;
                this.cleanup = match answer {
                    Ok(done) => Cleanup::Done(done),
                    Err(refused) => Cleanup::Refused(refused.said),
                };
                // The fixtures' Fleet sends no `vitals.changed`, so the page reads the disk it left.
                if matches!(this.source, Source::Mock(..)) {
                    this.read(window, cx);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// A span picked: the switch moves now, the graphs stay until Fleet answers for it. A press on the span shown after a failed
    /// read asks again.
    pub(crate) fn pick(&mut self, span: Span, window: &mut Window, cx: &mut Context<Self>) {
        if span != self.span || self.failed.is_some() {
            self.span = span;
            self.failed = None;
            self.read(window, cx);
            self.settle(cx);
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if crate::keymap::traverse(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        // Esc in a tile's settings brings the keys back to the tile.
        if event.keystroke.key == "escape" {
            let at = self.tile_now(window, cx);
            if !self.tiles[at].is_focused(window) && self.tiles[at].contains_focused(window, cx) {
                self.focus_tile(at, window, cx);
                cx.stop_propagation();
            }
        }
    }

    fn on_act(&mut self, act: &Act, window: &mut Window, cx: &mut Context<Self>) {
        match act.id {
            "vitals_move" => {
                let key = ["left", "right", "up", "down"][usize::from(act.slot.min(3))];
                if matches!(key, "left" | "right") && self.on_windows(window, cx) {
                    self.step(if key == "left" { -1 } else { 1 }, window, cx);
                    return;
                }
                let at = self.tile_now(window, cx);
                if let Some(to) = Tile::moved(at, key) {
                    self.focus_tile(to, window, cx);
                }
            }
            "vitals_step" => self.step(if act.slot < 2 { 1 } else { -1 }, window, cx),
            "vitals_reset" => self.reset(window, cx),
            "vitals_undo" => self.undo(None, window, cx),
            "vitals_span" => match Span::at(act.slot) {
                Some(span) => self.pick(span, window, cx),
                None => cx.propagate(),
            },
            _ => cx.propagate(),
        }
    }

    // ---- entering ----------------------------------------------------------------------------

    /// Brought to the front: the keys go to the tile they were last on, and Fleet is read where nothing is held for the span or a
    /// gap in the stream may have lost a reading. What was added while the page was behind is drawn.
    pub fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.entered = true;
        if self.vitals.as_ref().map(|held| held.span) != Some(self.span.wire()) || self.lost {
            self.read(window, cx);
        }
        self.settle(cx);
        let at = self.at;
        self.focus_tile(at, window, cx);
    }

    /// Another place in front.
    pub fn leave(&mut self, _cx: &mut Context<Self>) {
        self.entered = false;
        self.work = None;
    }
}

/// Whether the app holds a Vitals page, so the palette can offer it.
pub fn offered(cx: &App) -> bool {
    cx.has_global::<Mounted>()
}

/// Whether a mock scenario of this name opens on the Vitals page.
pub fn is_scenario(name: &str) -> bool {
    mock::is_vitals(name)
}
