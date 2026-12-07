//! Picking a part to change. A part held still for the settings' `hold_ms`, picked from its right-click menu,
//! ctrl-alt-cmd clicked, or picked by its key while it has focus, wears a ring and gets a toolbar over it
//! (`toolbar`). What the toolbar changes is kept as any Customise change is, in layout.json and words.toml, with
//! Customise on or off.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::panic::Location;
use std::rc::Rc;

use gpui::{actions, App, AppContext, Bounds, Context, Entity, FocusHandle, MouseDownEvent, Pixels, Point, Subscription, Task, Window};
use gpui_component::input::{InputEvent, InputState};
use serde_json::Value;

use super::fields::{text_of, Values};
use super::{colour, note, Customise};
use crate::{prefs, words};

actions!(part, [PickPart, RenamePart, ColourPart, HidePart, FieldsPart, AskPart, DonePart, CloseBar, SendNote]);

/// The key context of the toolbar, which holds focus while a part is picked.
pub const TOOLBAR: &str = "PartToolbar";
/// The key context of the bar under a part: Rename, Colour or the note.
pub const BAR: &str = "PartBar";

/// Where a part's name is kept: a field of its block, or its word in words.toml.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameIn {
    Field(&'static str),
    Word,
}

/// A part that can be picked: its block id and kind, the module or window it stands in, where its name is kept,
/// whether it takes a colour and can be hidden, what its fields ship with, and the line that drew it.
#[derive(Clone, Debug)]
pub struct Part {
    pub block: &'static str,
    pub kind: &'static str,
    pub home: &'static str,
    pub name: NameIn,
    pub colour: bool,
    pub hide: bool,
    pub shipped: Values,
    pub drawn: Option<&'static Location<'static>>,
}

impl Part {
    /// The caller is kept as where the part is drawn, in a debug build, so a note on it names the file and line.
    #[track_caller]
    pub fn new(block: &'static str, kind: &'static str, home: &'static str, name: NameIn, colour: bool, hide: bool, shipped: Values) -> Part {
        Part { block, kind, home, name, colour, hide, shipped, drawn: cfg!(debug_assertions).then(Location::caller) }
    }

    pub fn colour_key<'a>(&'a self, customise: &'a Customise) -> &'a str {
        let value = customise.part_colour(self.block);
        if value.is_empty() { self.shipped.get("colour").and_then(Value::as_str).unwrap_or("") } else { value }
    }

    /// Its name as drawn now: his where he set it.
    pub fn word(&self, customise: &Customise) -> String {
        match self.name {
            NameIn::Field(name) => customise.field(self.block, name).or(self.shipped.get(name)).map(text_of).unwrap_or_default(),
            NameIn::Word => words::find(self.block).unwrap_or(self.block).to_string(),
        }
    }
}

/// Which bar stands under a picked part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarKind {
    Rename,
    Colour,
    Note,
}

pub enum Bar {
    Rename { input: Entity<InputState>, _events: Subscription },
    Colour(colour::Mixing),
    Note(note::Noting),
}

impl Bar {
    pub fn kind(&self) -> BarKind {
        match self {
            Bar::Rename { .. } => BarKind::Rename,
            Bar::Colour(_) => BarKind::Colour,
            Bar::Note(_) => BarKind::Note,
        }
    }
}

/// The part picked, its bar, and the focus it took the toolbar from.
pub struct Picked {
    pub part: Part,
    pub bar: Option<Bar>,
    back: Option<FocusHandle>,
}

/// A part pressed and held still, not yet picked: where, and the wait.
pub struct Hold {
    pub part: Part,
    pub at: Point<Pixels>,
    pub started: std::time::Instant,
    _wait: Task<()>,
}

/// A part's right-click menu, where it was asked for.
pub struct Menu {
    pub part: Part,
    pub at: Point<Pixels>,
}

pub struct Picking {
    pub picked: Option<Picked>,
    pub hold: Option<Hold>,
    pub menu: Option<Menu>,
    /// What he typed in a bar he shut without keeping it, by bar and block, so it is there when he opens it again.
    drafts: BTreeMap<String, String>,
    /// The click that ends a hold is no press.
    swallow: bool,
    /// Where the press under way went down. A part inside another hears it first, and the outer one leaves it.
    down_at: Option<Point<Pixels>>,
    pub focus: FocusHandle,
    /// Where each pickable part was drawn last, by block id.
    pub spots: Rc<RefCell<BTreeMap<&'static str, Bounds<Pixels>>>>,
}

impl Picking {
    pub fn new(cx: &mut App) -> Picking {
        Picking { picked: None, hold: None, menu: None, drafts: BTreeMap::new(), swallow: false, down_at: None, focus: cx.focus_handle(), spots: Rc::default() }
    }
}

fn draft_key(bar: &str, block: &str) -> String {
    format!("{bar}:{block}")
}

impl Customise {
    pub fn picking(&self) -> &Picking {
        &self.pick
    }

    pub fn picked_block(&self) -> Option<&'static str> {
        self.pick.picked.as_ref().map(|picked| picked.part.block)
    }

    pub fn picked_part(&self) -> Option<&Part> {
        self.pick.picked.as_ref().map(|picked| &picked.part)
    }

    /// Whether a part is held, so a menu it stands in stays open.
    pub fn held(&self) -> bool {
        self.pick.hold.is_some()
    }

    /// Whether the click under way ends a hold or a chord, which is no press. Asking clears it.
    pub fn take_swallow(&mut self) -> bool {
        std::mem::take(&mut self.pick.swallow)
    }

    pub fn draft(&self, bar: &str, block: &str) -> Option<&str> {
        self.pick.drafts.get(&draft_key(bar, block)).map(String::as_str)
    }

    /// A left press on `part`: ctrl-alt-cmd picks it at once, anything else starts the hold.
    pub fn press_down(&mut self, part: Part, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.pick.down_at == Some(event.position) {
            return;
        }
        self.pick.down_at = Some(event.position);
        let held = event.modifiers;
        if held.control && held.alt && held.platform {
            self.pick_now(part, window, cx);
            self.pick.swallow = true;
        } else {
            self.start_hold(part, event.position, window, cx);
        }
    }

    /// Start the wait that picks `part` if the pointer stays still until it ends.
    pub fn start_hold(&mut self, part: Part, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.pick.swallow = false;
        let timer = cx.background_executor().timer(std::time::Duration::from_millis(prefs::get().pick.hold_ms));
        let wait = cx.spawn_in(window, async move |this, cx| {
            timer.await;
            let _ = cx.update(|window, cx| this.update(cx, |this, cx| this.hold_done(window, cx)));
        });
        self.pick.hold = Some(Hold { part, at, started: std::time::Instant::now(), _wait: wait });
        cx.notify();
    }

    fn hold_done(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hold) = self.pick.hold.take() else { return };
        self.pick_now(hold.part, window, cx);
        self.pick.swallow = true;
    }

    /// The pointer moved while a part is held: past `still_px` it is a press or a drag, and the hold ends.
    pub fn hold_moved(&mut self, to: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(hold) = &self.pick.hold else { return };
        let moved = to - hold.at;
        if moved.x.as_f32().hypot(moved.y.as_f32()) > prefs::get().pick.still_px {
            self.pick.hold = None;
            cx.notify();
        }
    }

    pub fn hold_end(&mut self, cx: &mut Context<Self>) {
        self.pick.down_at = None;
        if self.pick.hold.take().is_some() {
            cx.notify();
        }
    }

    pub fn open_menu(&mut self, part: Part, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.pick.hold = None;
        self.pick.menu = Some(Menu { part, at });
        cx.notify();
    }

    pub fn shut_menu(&mut self, cx: &mut Context<Self>) {
        if self.pick.menu.take().is_some() {
            cx.notify();
        }
    }

    /// Pick `part`: its toolbar opens over it with focus, and whatever else stood open shuts.
    pub fn pick_now(&mut self, part: Part, window: &mut Window, cx: &mut Context<Self>) {
        self.pick.hold = None;
        self.pick.menu = None;
        self.shut_fields(cx);
        self.renaming = None;
        self.take_bar(cx);
        let back = match self.pick.picked.take() {
            Some(before) => before.back,
            None => window.focused(cx),
        };
        self.pick.picked = Some(Picked { part, bar: None, back });
        self.pick.focus.focus(window, cx);
        cx.notify();
    }

    /// Put the toolbar away and give focus back where it was.
    pub fn unpick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.take_bar(cx);
        self.shut_fields(cx);
        if let Some(back) = self.pick.picked.take().and_then(|picked| picked.back) {
            back.focus(window, cx);
        }
        cx.notify();
    }

    /// Shut the nearest of the menu, the bar and the toolbar. False where none was open.
    pub(super) fn shut_pick_layer(&mut self, cx: &mut Context<Self>) -> bool {
        if self.pick.menu.take().is_some() || self.take_bar(cx) || self.pick.picked.take().is_some() {
            cx.notify();
            return true;
        }
        false
    }

    /// Put the pick, its hold and its menu away, any bar's text kept as a draft. Focus stays where it is.
    pub(super) fn drop_pick(&mut self, cx: &App) {
        self.take_bar(cx);
        self.pick.picked = None;
        self.pick.hold = None;
        self.pick.menu = None;
    }

    /// Shut the bar, keeping what he typed in it as a draft. False where none was open.
    fn take_bar(&mut self, cx: &App) -> bool {
        let Some(picked) = self.pick.picked.as_mut() else { return false };
        let Some(bar) = picked.bar.take() else { return false };
        let block = picked.part.block;
        let kept = match &bar {
            Bar::Rename { input, .. } => Some(("rename", input.read(cx).value().to_string())),
            Bar::Note(noting) => Some(("ask", noting.input.read(cx).value().to_string())),
            Bar::Colour(_) => None,
        };
        if let Some((name, text)) = kept {
            self.pick.drafts.insert(draft_key(name, block), text);
        }
        true
    }

    /// Drop what he typed in `bar` for `block`, once it was kept or sent.
    pub(super) fn forget_draft(&mut self, bar: &str, block: &str) {
        self.pick.drafts.remove(&draft_key(bar, block));
    }

    /// Open the bar `kind` under the picked part, or shut it where it is open.
    pub fn open_bar(&mut self, kind: BarKind, window: &mut Window, cx: &mut Context<Self>) {
        let Some(picked) = self.pick.picked.as_ref() else { return };
        let part = picked.part.clone();
        let open = picked.bar.as_ref().map(Bar::kind);
        self.take_bar(cx);
        self.shut_fields(cx);
        if open == Some(kind) || (kind == BarKind::Colour && !part.colour) {
            self.pick.focus.focus(window, cx);
            cx.notify();
            return;
        }
        let bar = match kind {
            BarKind::Rename => {
                let seed = self.draft("rename", part.block).map(String::from).unwrap_or_else(|| part.word(self));
                let input = cx.new(|cx| InputState::new(window, cx).default_value(seed));
                let events = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
                    if let InputEvent::PressEnter { .. } = event {
                        this.commit_rename_bar(window, cx);
                    }
                });
                input.update(cx, |input, cx| input.focus(window, cx));
                Bar::Rename { input, _events: events }
            }
            BarKind::Colour => Bar::Colour(colour::Mixing::new(part.colour_key(self), window, cx)),
            BarKind::Note => Bar::Note(note::Noting::new(self.draft("ask", part.block).unwrap_or_default().to_string(), window, cx)),
        };
        if let Some(picked) = self.pick.picked.as_mut() {
            picked.bar = Some(bar);
        }
        cx.notify();
    }

    /// The bar's Esc: shut it, its draft kept, and give the toolbar focus again.
    pub fn close_bar_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.take_bar(cx);
        self.pick.focus.focus(window, cx);
        cx.notify();
    }

    /// The toolbar's Done: shut the bar where one is open, the toolbar otherwise.
    pub fn done(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.take_bar(cx) {
            self.pick.focus.focus(window, cx);
            cx.notify();
        } else {
            self.unpick(window, cx);
        }
    }

    /// Keep what the rename bar holds. An empty bar puts the name back as it ships.
    pub fn commit_rename_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(picked) = &self.pick.picked else { return };
        let Some(Bar::Rename { input, .. }) = &picked.bar else { return };
        let text = input.read(cx).value().trim().to_string();
        let part = picked.part.clone();
        match part.name {
            NameIn::Field(name) => {
                let value = if text.is_empty() { Value::Null } else { Value::String(text) };
                self.set_part_field(&part, name, value, cx);
            }
            NameIn::Word if text.is_empty() => self.reset_word(part.block, cx),
            NameIn::Word => self.rename(part.block, &text, cx),
        }
        self.pick.drafts.remove(&draft_key("rename", part.block));
        if let Some(picked) = self.pick.picked.as_mut() {
            picked.bar = None;
        }
        self.pick.focus.focus(window, cx);
        cx.notify();
    }

    /// `part`'s field `name` set to `value`. The value it ships with takes his away.
    pub fn set_part_field(&mut self, part: &Part, name: &str, value: Value, cx: &mut Context<Self>) {
        let value = if part.shipped.get(name) == Some(&value) { Value::Null } else { value };
        self.set_field(part.block, name, value, cx);
    }

    /// Hide the picked part, or show it again. Outside Customise a hidden part is not drawn, so its toolbar goes.
    pub fn hide_part(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(part) = self.picked_part().filter(|part| part.hide).cloned() else { return };
        self.toggle_button(part.home, part.block, cx);
        if !self.on && self.is_hidden(part.home, part.block) {
            self.unpick(window, cx);
        }
    }

    /// Every field of the picked part, in the panel beside it.
    pub fn fields_part(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(part) = self.picked_part().cloned() else { return };
        self.take_bar(cx);
        let at = self.pick.spots.borrow().get(part.block).map(|spot| spot.top_right()).unwrap_or_default();
        self.open_fields(part.block, part.kind, part.shipped, at, window, cx);
    }

    pub fn is_hidden(&self, home: &str, block: &str) -> bool {
        self.buttons(home).is_some_and(|buttons| buttons.hidden.iter().any(|one| one == block))
    }
}
