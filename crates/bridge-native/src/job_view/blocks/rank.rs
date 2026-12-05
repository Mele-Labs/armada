//! The rank block: rows a person puts in order, each with its place, a grip and its words. A row is dragged by its grip,
//! lifted with an accent outline, a tint and a shadow while a dashed gap marks where it lands; with the keys, ⌥↑ and ⌥↓
//! move the row they are on and the keys go with it. Every place is numbered again as the rows move.
//!
//! [`Rank`] is the live block, an entity since it holds the keys. [`still`] draws the same rows in one pose and takes no
//! press, for a picture of a state. Both draw from a list handed in, so a block type can bind it to a document's rows.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{canvas, div, prelude::*, AnyElement, Bounds, Context, DragMoveEvent, Div, FocusHandle, FontWeight, Pixels, Role, SharedString, Stateful, Window};

use crate::keymap::Act;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look};
use crate::settings::view::{ring_colour, tip};
use crate::titlebar::parts::{glyph, mono};

/// One row: what it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub label: SharedString,
}

impl Item {
    pub fn new(label: &str) -> Item {
        Item { label: SharedString::from(label.to_string()) }
    }
}

/// How a still rank stands: at rest, a row lifted over the gap it would land in, or the keys on a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Rest,
    Lifted { from: usize, to: usize },
    Keys { at: usize },
}

/// The height of a row.
fn row_height(look: &Look) -> Pixels {
    look.length(token::H_ROW)
}

/// The room between rows.
fn row_gap(look: &Look) -> Pixels {
    look.length(token::SPACE_2)
}

/// A row's frame: raised, with a hairline; lifted, in the accent with its tint and a shadow.
fn frame(look: &Look, lifted: bool) -> Div {
    let base = div()
        .flex_none()
        .h(row_height(look))
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_3))
        .px(look.length(token::SPACE_3))
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH));
    if lifted {
        base.border_color(look.color(token::ACCENT)).bg(look.color(token::ACCENT_FAINT)).shadow(look.shadows(token::SHADOW_OVERLAY))
    } else {
        base.border_color(look.color(token::BORDER_SUBTLE)).bg(look.color(token::BG_RAISED))
    }
}

/// The ring the row with the keys draws.
fn ringed(look: &Look, row: Div) -> Div {
    row.border(look.length(token::FOCUS_RING_WIDTH)).border_color(ring_colour(look))
}

/// The row's place, in a column of its own so the words line up.
fn place(look: &Look, at: usize, lifted: bool) -> Div {
    let ink = if lifted { look.color(token::ACCENT) } else { look.color(token::FG_MUTED) };
    div()
        .flex_none()
        .w(look.length(token::SPACE_4))
        .text_size(look.length(token::TEXT_SM))
        .line_height(look.length(token::LEADING_SM))
        .font_family(mono(look))
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
        .text_color(ink)
        .child(SharedString::from((at + 1).to_string()))
}

fn grip(look: &Look, lifted: bool) -> gpui::Svg {
    let ink = if lifted { look.color(token::ACCENT) } else { look.color(token::FG_SUBTLE) };
    glyph("grip-vertical", look.length(token::SPACE_4), ink)
}

fn words(look: &Look, label: &SharedString) -> Div {
    div().flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT)).child(label.clone())
}

/// The dashed gap where a lifted row would land: the row carried over it says the place it would take.
fn gap(look: &Look) -> Div {
    div().flex_none().h(row_height(look)).rounded(look.length(token::RADIUS_MD)).border(look.length(token::BORDER_WIDTH)).border_dashed().border_color(look.color(token::ACCENT))
}

/// A row as drawn whole, with no press: a still pose's, and the one carried under the pointer.
fn row_face(look: &Look, at: usize, label: &SharedString, lifted: bool, keys: bool) -> Div {
    let row = frame(look, lifted).child(place(look, at, lifted)).child(div().flex_none().child(grip(look, lifted))).child(words(look, label));
    if keys {
        ringed(look, row)
    } else {
        row
    }
}

/// The rows in one pose, drawn as the live block draws them and taking no press. `name` is what the picture is called.
pub fn still(look: &Look, id: impl Into<SharedString>, name: impl Into<SharedString>, items: &[Item], pose: Pose) -> AnyElement {
    let gap_at = match pose {
        Pose::Lifted { to, .. } => Some(to),
        _ => None,
    };
    let lifted = match pose {
        Pose::Lifted { from, .. } => items.get(from),
        _ => None,
    };
    let order: Vec<(usize, &Item)> = items.iter().enumerate().filter(|(at, _)| !matches!(pose, Pose::Lifted { from, .. } if from == *at)).collect();
    let mut rows: Vec<AnyElement> = Vec::new();
    let mut at = 0;
    for (one, (held_at, item)) in order.iter().enumerate() {
        if gap_at == Some(one) {
            rows.push(gap(look).into_any_element());
            at += 1;
        }
        let keys = matches!(pose, Pose::Keys { at: on } if on == *held_at);
        rows.push(row_face(look, at, &item.label, false, keys).into_any_element());
        at += 1;
    }
    if gap_at.is_some_and(|to| to >= order.len()) {
        rows.push(gap(look).into_any_element());
    }
    // The lifted row stands over its gap, carried a little down and across as the pointer holds it.
    let carried = lifted.zip(gap_at).map(|(item, to)| {
        let pitch = row_height(look) + row_gap(look);
        div().absolute().top(pitch * to as f32 + row_height(look) * 0.4).left(look.length(token::SPACE_3)).right(-look.length(token::SPACE_2)).child(row_face(look, to, &item.label, true, false))
    });
    let id: SharedString = id.into();
    labelled(div().id(id).relative().flex().flex_col().gap(row_gap(look)).children(rows).children(carried), Role::Image, name).into_any_element()
}

/// What a drag carries: the row lifted, its words, the place it would take now and how wide the rows are.
#[derive(Clone)]
pub struct Carried {
    from: usize,
    label: SharedString,
    to: Rc<Cell<usize>>,
    width: Pixels,
}

impl Render for Carried {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look().clone();
        div().w(self.width).child(row_face(&look, self.to.get(), &self.label, true, false))
    }
}

/// The live block: rows dragged by their grips and moved from the keys.
pub struct Rank {
    /// What the list is called, as VoiceOver reads it.
    name: SharedString,
    items: Vec<Item>,
    /// A stop a row, kept with its row as it moves, so the keys go where the row goes.
    stops: Vec<FocusHandle>,
    /// The row lifted and the place it would land, while a drag is under way.
    lifted: Option<(usize, usize)>,
    /// Where the rows were laid out, for the width of the row carried.
    frame: Rc<Cell<Bounds<Pixels>>>,
}

impl Rank {
    pub fn new(name: impl Into<SharedString>, items: Vec<Item>, cx: &mut Context<Self>) -> Self {
        let stops = items.iter().map(|_| cx.focus_handle().tab_stop(true)).collect();
        Rank { name: name.into(), items, stops, lifted: None, frame: Rc::default() }
    }

    /// The rows in their order now.
    #[allow(dead_code)]
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    fn at_keys(&self, window: &Window) -> Option<usize> {
        self.stops.iter().position(|stop| stop.is_focused(window))
    }

    /// The row with the keys one place up or down, the keys going with it.
    fn shift(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.at_keys(window) else { return cx.propagate() };
        let to = at as isize + by;
        if to < 0 || to as usize >= self.items.len() {
            return;
        }
        self.items.swap(at, to as usize);
        self.stops.swap(at, to as usize);
        cx.notify();
    }

    /// A drag let go over the rows: the row lands where its gap stood.
    fn dropped(&mut self, from: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, to)) = self.lifted.take() else { return };
        if from >= self.items.len() {
            return;
        }
        let item = self.items.remove(from);
        let stop = self.stops.remove(from);
        let to = to.min(self.items.len());
        self.items.insert(to, item);
        self.stops.insert(to, stop.clone());
        window.focus(&stop, cx);
        cx.notify();
    }

    fn row(&self, at: usize, shown_at: usize, look: &Look, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let item = &self.items[at];
        let carried = Carried { from: at, label: item.label.clone(), to: Rc::new(Cell::new(shown_at)), width: self.frame.get().size.width };
        let handle: Stateful<Div> = div()
            .id(SharedString::from(format!("rank-grip-{at}")))
            .flex_none()
            .cursor_grab()
            .tooltip(tip("Drag to move it"))
            .on_drag(carried, |carried, _, _, cx| cx.new(|_| carried.clone()))
            .child(grip(look, false));
        let row = frame(look, false).child(place(look, shown_at, false)).child(labelled(handle, Role::Button, format!("Drag {}", item.label))).child(words(look, &item.label));
        let row = if self.stops[at].is_focused(window) { ringed(look, row) } else { row };
        let stop = self.stops[at].clone();
        labelled(
            row.id(SharedString::from(format!("rank-row-{at}"))).track_focus(&self.stops[at]).on_click(cx.listener(move |_, _, window, cx| window.focus(&stop, cx))),
            Role::ListItem,
            format!("{} {}", shown_at + 1, item.label),
        )
        .into_any_element()
    }
}

impl Render for Rank {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look().clone();
        // A drag let go away from the rows ends with no drop: nothing is lifted once none is under way.
        let lifted = self.lifted.filter(|_| cx.has_active_drag());
        let order: Vec<usize> = (0..self.items.len()).filter(|at| lifted.map(|(from, _)| from) != Some(*at)).collect();
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut shown = 0;
        for (one, at) in order.iter().enumerate() {
            if lifted.is_some_and(|(_, to)| to == one) {
                rows.push(gap(&look).into_any_element());
                shown += 1;
            }
            rows.push(self.row(*at, shown, &look, window, cx));
            shown += 1;
        }
        if lifted.is_some_and(|(_, to)| to >= order.len()) {
            rows.push(gap(&look).into_any_element());
        }
        // The lifted row keeps its stop in the window while it is carried, so the keys it holds still reach the screen.
        let held = lifted.map(|(from, _)| div().id("rank-carried").absolute().size_0().track_focus(&self.stops[from]));
        let pitch = row_height(&look) + row_gap(&look);
        let count = self.items.len();
        let frame = self.frame.clone();
        let probe = canvas(move |bounds, _, _| frame.set(bounds), |_, _, _, _| {}).absolute().top_0().left_0().size_full();
        let list = div()
            .id(SharedString::from(format!("rank:{}", self.name)))
            .relative()
            .flex()
            .flex_col()
            .gap(row_gap(&look))
            .on_action(cx.listener(|this, act: &Act, window, cx| match act.id {
                "rank_move" => this.shift(if act.slot == 0 { -1 } else { 1 }, window, cx),
                _ => cx.propagate(),
            }))
            .on_drag_move(cx.listener(move |this, event: &DragMoveEvent<Carried>, _, cx| {
                if !event.bounds.contains(&event.event.position) {
                    return;
                }
                let down = f32::from(event.event.position.y - event.bounds.top());
                let to = ((down / f32::from(pitch)).floor().max(0.) as usize).min(count.saturating_sub(1));
                let carried = event.drag(cx);
                carried.to.set(to);
                let now = Some((carried.from, to));
                if this.lifted != now {
                    this.lifted = now;
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(|this, carried: &Carried, window, cx| this.dropped(carried.from, window, cx)))
            .child(probe)
            .children(held)
            .children(rows);
        labelled(list, Role::List, self.name.clone())
    }
}
