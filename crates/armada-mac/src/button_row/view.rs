//! The row as drawn. A press is a press; a button held for the settings' `hold_ms` lifts and follows the pointer,
//! with a line where it would land, and More opens under the pointer so it can be dropped at a place in the menu.
//! A drop off the row and the menu, or Esc, puts it back. Every move is also in the button's own menu, which
//! right-click opens, or the More key on the focused button.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    actions, Action, App, Bounds, ClickEvent, Context, Entity, EventEmitter, FocusHandle, KeyBinding, KeyBindingContextPredicate, MouseDownEvent, Pixels, Point, Subscription, Task, Window,
};

use super::gesture::{marker, target, Lift, Spots};
use super::menu::moves;
use super::RowSpec;
use crate::customise::placed::Placed;
use crate::customise::fields::Values;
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

/// A control held down, not yet lifted: a release first is a press.
struct Press {
    id: &'static str,
    pointer: Point<Pixels>,
    _hold: Task<()>,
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

    fn handle(&self, id: &str) -> Option<&FocusHandle> {
        self.focus.iter().find(|(one, _)| *one == id).map(|(_, handle)| handle)
    }

    /// Keep `placed` in the layout in force, as Customise keeps any change, and so through a restart.
    fn keep(&mut self, placed: Placed, cx: &mut Context<Self>) {
        let kept = placed.kept();
        self.customise.update(cx, |this, cx| this.place_slots(kept, cx));
    }

    fn down(&mut self, id: &'static str, event: &MouseDownEvent, cx: &mut Context<Self>) {
        self.swallow = false;
        if !self.placed(cx).movable(id) {
            return;
        }
        let hold = Duration::from_millis(prefs::get().button_row.hold_ms);
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(hold).await;
            let _ = this.update(cx, |this, cx| this.lift_up(cx));
        });
        self.press = Some(Press { id, pointer: event.position, _hold: task });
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
        if let Some(press) = &mut self.press {
            press.pointer = pointer;
            return;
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
            match lift.drop(&self.placed(cx)) {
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
        if std::mem::take(&mut self.swallow) && !event.is_keyboard() {
            return;
        }
        self.moves = None;
        if id == self.spec.more {
            self.more_open = if self.more_open.is_some() { None } else { Some(0) };
            if self.more_open.is_some() {
                self.menu_focus.focus(window, cx);
            }
        } else if self.customise.read(cx).on() {
            self.edit(id, window, cx);
        } else {
            self.more_open = None;
            cx.emit(Pressed(id));
        }
        cx.notify();
    }

    /// In Customise a press opens the button's fields beside it, rather than doing what it does.
    fn edit(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(control) = self.spec.control(id) else { return };
        let at = self.spots.borrow().of(id).map(|bounds| bounds.top_right()).unwrap_or_default();
        let shipped: Values = [("label", words::get(id)), ("colour", ""), ("key", ""), ("does", words::get(control.tip))].into_iter().map(|(name, value)| (name.to_string(), Value::String(value.to_string()))).collect();
        self.more_open = None;
        self.customise.update(cx, |this, cx| this.open_fields(id, "button", shipped, at, window, cx));
    }

    fn open_moves(&mut self, id: &'static str, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if moves(&self.placed(cx), id, self.spec.slots()).is_empty() {
            return;
        }
        self.moves = Some(Moves { id, at, active: 0 });
        self.menu_focus.focus(window, cx);
        cx.notify();
    }

    /// The More key: More's menu from More, a button's moves from that button, the active item's moves in More.
    fn open_menu(&mut self, _: &OpenMenu, window: &mut Window, cx: &mut Context<Self>) {
        let below = |row: &ButtonRow, id: &str| row.spots.borrow().of(id).map(|bounds| bounds.bottom_left());
        if let (Some(active), true) = (self.more_open, self.menu_focus.is_focused(window)) {
            if let Some(id) = self.placed(cx).slot(self.spec.more).get(active).copied() {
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
            (Some(open), _) => moves(&self.placed(cx), open.id, self.spec.slots()).len(),
            (None, Some(_)) => self.placed(cx).slot(self.spec.more).len(),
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
            if let Some((_, next)) = moves(&placed, open.id, self.spec.slots()).into_iter().nth(open.active) {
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
        } else if let Some(id) = self.more_open.take().and_then(|active| placed.slot(self.spec.more).get(active).copied()) {
            if let Some(handle) = self.handle(self.spec.more) {
                handle.clone().focus(window, cx);
            }
            cx.emit(Pressed(id));
        }
        cx.notify();
    }
}
