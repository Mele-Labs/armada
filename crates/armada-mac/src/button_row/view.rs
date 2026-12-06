//! The row as drawn. A press is a press; a hold picks the button (`customise::pick`), and while it is picked or
//! Customise is on, a drag lifts it and it follows the pointer, with a line where it would land, and More opens under
//! the pointer so it can be dropped at a place in the menu. A drop off the row and the menu, or Esc, puts it back.
//! Every move is also in the button's own menu, which right-click opens, or the More key on the focused button.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{actions, Action, App, Bounds, ClickEvent, Context, Entity, EventEmitter, FocusHandle, KeyBinding, KeyBindingContextPredicate, MouseDownEvent, Pixels, Point, Subscription, Window};

use super::gesture::{marker, target, Lift, Spots};
use super::menu::moves;
use super::RowSpec;
use crate::customise::fields::values;
use crate::customise::pick::{NameIn, Part};
use crate::customise::placed::Placed;
use crate::customise::Customise;
use crate::{prefs, words};
use serde_json::Value;

mod draw;
#[cfg(test)]
mod tests;

actions!(button_row, [OpenMenu, CancelMove, MenuUp, MenuDown, MenuPick]);

const CONTEXT: &str = "ButtonRow";
const MENU_CONTEXT: &str = "ButtonRowMenu";

/// Bind the row's keys the app's settings name. Esc is bound under the row, so with nothing to put back or shut it
/// goes on to the window's own Esc.
pub fn bind(cx: &mut App) {
    let keys = &prefs::get().keys;
    let wanted: [(&str, Box<dyn Action>, &str); 5] = [
        (&keys.more, Box::new(OpenMenu), CONTEXT),
        (&keys.close, Box::new(CancelMove), CONTEXT),
        (&keys.menu_up, Box::new(MenuUp), MENU_CONTEXT),
        (&keys.menu_down, Box::new(MenuDown), MENU_CONTEXT),
        (&keys.menu_pick, Box::new(MenuPick), MENU_CONTEXT),
    ];
    let mut bound = Vec::new();
    for (keystroke, action, context) in wanted {
        let context = KeyBindingContextPredicate::parse(context).ok().map(Rc::new);
        match KeyBinding::load(keystroke, action, context, false, None, cx) {
            Ok(binding) => bound.push(binding),
            Err(why) => crate::log::warn("a key in the app's settings did not parse and is not bound", [("key", keystroke.to_string().into()), ("why", why.to_string().into())]),
        }
    }
    cx.bind_keys(bound);
}

/// A control was pressed, by its id: from the row, from More, or by a key.
pub struct Pressed(pub &'static str);

/// A control held down where it can be carried, not yet lifted: a release first is a press, and a drag lifts it.
struct Press {
    id: &'static str,
    pointer: Point<Pixels>,
}

/// A control's own menu of moves, open where it was asked for.
struct Moves {
    id: &'static str,
    at: Point<Pixels>,
    active: usize,
}

pub struct ButtonRow {
    spec: &'static RowSpec,
    /// The module it stands in, whose look it draws with.
    module: &'static str,
    customise: Entity<Customise>,
    focus: Vec<(&'static str, FocusHandle)>,
    menu_focus: FocusHandle,
    /// More, open, with the item the arrow keys are on.
    more_open: Option<usize>,
    moves: Option<Moves>,
    press: Option<Press>,
    lift: Option<Lift>,
    line: Option<Bounds<Pixels>>,
    /// The click that ends a carry is no press.
    swallow: bool,
    spots: Rc<RefCell<Spots>>,
    slack: Rc<Cell<Pixels>>,
    _watch: Subscription,
}

impl EventEmitter<Pressed> for ButtonRow {}

impl ButtonRow {
    pub fn new(spec: &'static RowSpec, module: &'static str, customise: Entity<Customise>, cx: &mut Context<Self>) -> ButtonRow {
        let watch = cx.observe(&customise, |_, _, cx| cx.notify());
        let focus = spec.row.iter().chain(spec.menu).map(|control| (control.id, cx.focus_handle().tab_index(0).tab_stop(true))).collect();
        let menu_focus = cx.focus_handle();
        ButtonRow { spec, module, customise, focus, menu_focus, more_open: None, moves: None, press: None, lift: None, line: None, swallow: false, spots: Rc::default(), slack: Rc::default(), _watch: watch }
    }

    fn placed(&self, cx: &App) -> Placed {
        Placed::of(&self.spec.shipped(), Some(self.spec.more), self.customise.read(cx).slots())
    }

    /// The controls drawn in `slot`: a hidden one only in Customise, where it shows faint so he can show it again.
    fn shown(&self, placed: &Placed, slot: &str, cx: &App) -> Vec<&'static str> {
        let customise = self.customise.read(cx);
        placed.slot(slot).iter().copied().filter(|id| customise.on() || !customise.is_hidden(self.spec.home, id)).collect()
    }

    fn handle(&self, id: &str) -> Option<&FocusHandle> {
        self.focus.iter().find(|(one, _)| *one == id).map(|(_, handle)| handle)
    }

    /// Keep `placed` in the layout in force, as Customise keeps any change, and so through a restart.
    fn keep(&mut self, placed: Placed, cx: &mut Context<Self>) {
        let kept = placed.kept();
        self.customise.update(cx, |this, cx| this.place_slots(kept, cx));
    }

    /// The part a control is to Customise: its label and colour are his to set, and any but More can be hidden.
    fn part(&self, id: &'static str) -> Part {
        let does = self.spec.control(id).map_or("", |control| words::get(control.tip));
        let colour = match self.spec.control(id).map(|control| control.kind) {
            Some(super::Kind::Approve) => "status-completed-success",
            _ => "bg-overlay",
        };
        let shipped = values([("label", Value::from(words::get(id))), ("colour", Value::from(colour)), ("key", Value::from("")), ("does", Value::from(does))]);
        Part::new(id, "button", self.spec.home, NameIn::Field("label"), true, id != self.spec.more, shipped)
    }

    /// A press starts a hold that picks the control; where it is picked or Customise is on, a drag carries it.
    fn down(&mut self, id: &'static str, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.swallow = false;
        let part = self.part(id);
        self.customise.update(cx, |this, cx| this.press_down(part, event, window, cx));
        let customise = self.customise.read(cx);
        let carries = customise.on() || customise.picked_block() == Some(id);
        if !carries || !self.placed(cx).movable(id) {
            return;
        }
        self.press = Some(Press { id, pointer: event.position });
        cx.notify();
    }

    fn lift_up(&mut self, cx: &mut Context<Self>) {
        let Some(press) = self.press.take() else { return };
        let origin = self.spots.borrow().of(press.id).map_or(press.pointer, |bounds| bounds.origin);
        self.lift = Some(Lift { id: press.id, grip: press.pointer - origin, pointer: press.pointer, target: None, menu_was_open: self.more_open.is_some() });
        self.moves = None;
        self.swallow = true;
        self.retarget(cx);
        cx.notify();
    }

    fn moved_to(&mut self, pointer: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(press) = &self.press {
            // The press keeps where it went down, so the carried control keeps the grip it was taken by.
            let moved = pointer - press.pointer;
            if moved.x.abs().max(moved.y.abs()) <= gpui::px(prefs::get().pick.still_px) {
                return;
            }
            self.lift_up(cx);
        }
        if let Some(lift) = &mut self.lift {
            lift.pointer = pointer;
            self.retarget(cx);
            cx.notify();
        }
    }

    /// Where the carried control lands from here, and its line: none over a slot that does not take it. Over More,
    /// More opens.
    fn retarget(&mut self, cx: &App) {
        let placed = self.placed(cx);
        let slots = self.spec.slots();
        let Some(lift) = &mut self.lift else { return };
        let spots = self.spots.borrow();
        let id = lift.id;
        lift.target = target(lift.pointer, id, &spots, self.slack.get(), slots, |slot| placed.fits(id, slot));
        if self.more_open.is_none() && spots.more.is_some_and(|more| more.contains(&lift.pointer)) {
            self.more_open = Some(0);
        }
        let thick = self.slack.get() * 0.25;
        self.line = lift.target.and_then(|to| marker(to, lift.id, &spots, thick, slots));
    }

    fn let_go(&mut self, cx: &mut Context<Self>) {
        self.press = None;
        self.line = None;
        if let Some(lift) = self.lift.take() {
            let placed = self.placed(cx);
            let drawn = lift.target.map(|to| self.shown(&placed, to.slot, cx)).unwrap_or_default();
            match lift.drop(&placed, &drawn) {
                Some(placed) => {
                    self.more_open = None;
                    self.keep(placed, cx);
                }
                None if !lift.menu_was_open => self.more_open = None,
                None => {}
            }
        }
        cx.notify();
    }

    fn clicked(&mut self, id: &'static str, event: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let picked = self.customise.update(cx, |this, _| this.take_swallow());
        if (std::mem::take(&mut self.swallow) || picked) && !event.is_keyboard() {
            return;
        }
        self.moves = None;
        if id == self.spec.more {
            self.more_open = if self.more_open.is_some() { None } else { Some(0) };
            if self.more_open.is_some() {
                self.menu_focus.focus(window, cx);
            }
        } else if self.customise.read(cx).on() {
            // In Customise a press picks the button, rather than doing what it does. More stays open under a pick in it.
            let part = self.part(id);
            self.customise.update(cx, |this, cx| this.pick_now(part, window, cx));
        } else {
            self.more_open = None;
            cx.emit(Pressed(id));
        }
        cx.notify();
    }

    /// What the control's own menu holds before its moves: Customise this, and Hide or Show where it can be hidden.
    fn heads(&self, id: &'static str, cx: &App) -> Vec<&'static str> {
        let mut heads = vec!["pick.customise_this"];
        if id != self.spec.more {
            heads.push(if self.customise.read(cx).is_hidden(self.spec.home, id) { "pick.show" } else { "pick.hide" });
        }
        heads
    }

    /// The control's own menu: Customise this and Hide first, then its moves.
    fn open_moves(&mut self, id: &'static str, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.moves = Some(Moves { id, at, active: 0 });
        self.menu_focus.focus(window, cx);
        cx.notify();
    }

    /// The More key: More's menu from More, a button's moves from that button, the active item's moves in More.
    fn open_menu(&mut self, _: &OpenMenu, window: &mut Window, cx: &mut Context<Self>) {
        let below = |row: &ButtonRow, id: &str| row.spots.borrow().of(id).map(|bounds| bounds.bottom_left());
        if let (Some(active), true) = (self.more_open, self.menu_focus.is_focused(window)) {
            if let Some(id) = self.shown(&self.placed(cx), self.spec.more, cx).get(active).copied() {
                let at = below(self, id).unwrap_or_default();
                return self.open_moves(id, at, window, cx);
            }
        }
        match self.focus.iter().find(|(_, handle)| handle.is_focused(window)).map(|(id, _)| *id) {
            Some(id) if id == self.spec.more => {
                self.more_open = Some(0);
                self.menu_focus.focus(window, cx);
                cx.notify();
            }
            Some(id) => {
                let at = below(self, id).unwrap_or_default();
                self.open_moves(id, at, window, cx);
            }
            None => cx.propagate(),
        }
    }

    fn cancel(&mut self, _: &CancelMove, window: &mut Window, cx: &mut Context<Self>) {
        if self.press.is_some() || self.lift.is_some() {
            self.press = None;
            self.line = None;
            if self.lift.take().is_some_and(|lift| !lift.menu_was_open) {
                self.more_open = None;
            }
        } else if let Some(moves) = self.moves.take() {
            match (self.more_open, self.handle(moves.id)) {
                (Some(_), _) => self.menu_focus.focus(window, cx),
                (None, Some(handle)) => handle.clone().focus(window, cx),
                (None, None) => {}
            }
        } else if self.more_open.take().is_some() {
            if let Some(handle) = self.handle(self.spec.more) {
                handle.clone().focus(window, cx);
            }
        } else {
            return cx.propagate();
        }
        cx.notify();
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let count = match (&self.moves, self.more_open) {
            (Some(open), _) => self.heads(open.id, cx).len() + moves(&self.placed(cx), open.id, self.spec.slots()).len(),
            (None, Some(_)) => self.shown(&self.placed(cx), self.spec.more, cx).len(),
            (None, None) => return,
        };
        let active = match (&mut self.moves, &mut self.more_open) {
            (Some(open), _) => &mut open.active,
            (None, Some(active)) => active,
            (None, None) => return,
        };
        if count > 0 {
            *active = (*active as isize + by).rem_euclid(count as isize) as usize;
        }
        cx.notify();
    }

    fn pick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let placed = self.placed(cx);
        if let Some(open) = self.moves.take() {
            let heads = self.heads(open.id, cx).len();
            if open.active < heads {
                return self.head(open.id, open.active, window, cx);
            }
            if let Some((_, next)) = moves(&placed, open.id, self.spec.slots()).into_iter().nth(open.active - heads) {
                let landed = next.spot(open.id);
                self.keep(next, cx);
                match landed {
                    Some(spot) if spot.slot == self.spec.more => {
                        self.more_open = self.more_open.map(|_| spot.at);
                        if self.more_open.is_some() {
                            self.menu_focus.focus(window, cx);
                        } else if let Some(handle) = self.handle(self.spec.more) {
                            handle.clone().focus(window, cx);
                        }
                    }
                    _ => {
                        self.more_open = None;
                        if let Some(handle) = self.handle(open.id) {
                            handle.clone().focus(window, cx);
                        }
                    }
                }
            }
        } else if let Some(id) = self.more_open.take().and_then(|active| self.shown(&placed, self.spec.more, cx).get(active).copied()) {
            if let Some(handle) = self.handle(self.spec.more) {
                handle.clone().focus(window, cx);
            }
            cx.emit(Pressed(id));
        }
        cx.notify();
    }

    /// The head of a control's own menu at `at`: pick it, or hide it or show it again.
    fn head(&mut self, id: &'static str, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let part = self.part(id);
        let home = self.spec.home;
        self.customise.update(cx, |this, cx| match at {
            0 => this.pick_now(part, window, cx),
            _ => this.toggle_button(home, id, cx),
        });
        cx.notify();
    }
}
