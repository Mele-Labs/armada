//! How the row draws: its controls as Classic's answers, More's menu and a control's moves under them, and while one
//! is carried, the control under the pointer and the line where it would land.

use gpui::{anchored, canvas, deferred, div, prelude::*, AnyElement, App, Context, DispatchPhase, Div, FontWeight, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Role, SharedString, Window};

use super::super::gesture::Lift;
use super::super::menu::{item, menu_box, moves};
use super::super::{Control, Kind};
use super::{ButtonRow, MenuDown, MenuPick, MenuUp, Moves, CONTEXT, MENU_CONTEXT};
use crate::customise::kit::{icon, tip};
use crate::customise::pick::PickPart;
use crate::customise::pickable::adorn;
use crate::customise::placed::Placed;
use crate::customise::tokens::look_for;
use crate::labels::labelled;
use crate::look::{token, Look};
use crate::{prefs, words};

/// A control's face, as Classic draws an answer: the word, with More's glyph after it and any other glyph before.
/// `own` is the label and colour he set on it, which draw over its word and its kind's ground.
fn face(control: &Control, more: bool, own: &Own, look: &Look) -> Div {
    let base = div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .gap(look.length(token::SPACE_1) + look.length(token::BORDER_WIDTH) * 2.)
        .h(look.length(token::H_CONTROL))
        .px(look.length(token::SPACE_2))
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH))
        .text_size(look.length(token::TEXT_XS))
        .line_height(look.length(token::LEADING_XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)));
    let (ground, edge, ink) = match control.kind {
        Kind::Approve => (token::STATUS_COMPLETED_SUCCESS, token::STATUS_COMPLETED_SUCCESS, token::FG_INVERSE),
        Kind::Secondary => (token::BG_OVERLAY, token::BORDER_STRONG, token::FG_DEFAULT),
    };
    let ink = if own.ground.is_some() { token::FG_INVERSE } else { ink };
    let glyph = control.icon.map(|name| icon(look, name, look.color(if more { token::FG_MUTED } else { ink })));
    let (ground, edge) = own.ground.map_or((look.color(ground), look.color(edge)), |own| (own, own));
    let base = base.bg(ground).border_color(edge).text_color(look.color(ink));
    if more {
        base.child(own.label.clone()).children(glyph)
    } else {
        base.children(glyph).child(own.label.clone())
    }
}

/// What he set on a control's fields: its label, and its colour where he chose one.
pub(super) struct Own {
    label: SharedString,
    ground: Option<Hsla>,
}

impl ButtonRow {
    fn own(&self, id: &'static str, look: &Look, cx: &App) -> Own {
        let customise = self.customise.read(cx);
        let label = SharedString::from(customise.text_field(id, "label", words::get(id)).to_string());
        let ground = look.colour_of(customise.part_colour(id));
        Own { label, ground }
    }
}

impl Render for ButtonRow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = look_for(self.module, cx);
        let placed = self.placed(cx);
        self.spots.borrow_mut().clear();
        self.slack.set(look.length(token::SPACE_4));
        let carried = self.lift.as_ref().map(|lift| lift.id);
        let more = self.spec.more;
        let over_more = self.lift.as_ref().is_some_and(|lift| lift.target.is_some_and(|to| to.slot == more));
        // While one is carried, More is edged only where its menu takes it, so a slot that refuses stays dark.
        let more_fits = carried.is_some_and(|id| placed.fits(id, more));
        let spots = self.spots.clone();
        let mut row = div()
            .id(SharedString::from(self.spec.place))
            .key_context(CONTEXT)
            .on_action(cx.listener(Self::open_menu))
            .on_action(cx.listener(Self::cancel))
            .relative()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .child(canvas(move |bounds, _, _| spots.borrow_mut().row_area = Some(bounds), |_, _, _, _| {}).absolute().top_0().left_0().size_full());
        // More's menu hangs from More itself, so it opens under the button wherever the row has put it.
        let mut menu = self.more_open.map(|active| self.more_menu(&placed, active, carried, &look, cx));
        for id in &self.shown(&placed, self.spec.place, cx) {
            if let Some(control) = self.spec.control(id) {
                let hung = if *id == more { menu.take() } else { None };
                row = row.child(self.control(control, carried == Some(control.id), (more_fits, over_more), hung, &look, cx));
            }
        }
        if let Some(open) = &self.moves {
            row = row.child(self.moves_menu(&placed, open, &look, cx));
        }
        if self.press.is_some() || self.lift.is_some() {
            row = row.child(self.follow(cx));
        }
        if let Some(lift) = &self.lift {
            row = row.children(self.ghost(lift, &look, cx));
        }
        labelled(row, Role::Toolbar, words::get(self.spec.name))
    }
}

impl ButtonRow {
    /// `lit` is whether More takes the carried control, and whether it is over More now. `menu` is More's menu, open,
    /// drawn from the control's own bottom left.
    fn control(&self, control: &'static Control, carried: bool, lit: (bool, bool), menu: Option<AnyElement>, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let (more_fits, over_more) = lit;
        let id = control.id;
        let more = id == self.spec.more;
        let prefs = &prefs::get().button_row;
        let (hover_opacity, left_opacity) = (prefs.hover_opacity, prefs.left_opacity);
        let hover = look.color(token::BG_HOVER);
        let lit = look.color(token::ACCENT);
        let spots = self.spots.clone();
        let own = self.own(id, look, cx);
        let name = own.label.clone();
        let movable = self.placed(cx).movable(id);
        let part = self.part(id);
        let button = face(control, more, &own, look).id(SharedString::from(id));
        let mut button = adorn(button, &self.customise, &part, movable, look, cx)
            .cursor_pointer()
            .focus_visible(move |style| style.border_color(lit))
            .when(control.kind == Kind::Secondary, |face| face.hover(move |style| style.bg(hover)))
            .when(control.kind == Kind::Approve, |face| face.hover(move |style| style.opacity(hover_opacity)))
            .when(carried, |face| face.opacity(left_opacity))
            .when(more && more_fits, |face| face.border_color(lit))
            .when(more && over_more, |face| face.bg(look.color(token::ACCENT_FAINT)))
            .tooltip(tip(words::get(control.tip)))
            .child(
                canvas(
                    move |bounds, _, _| {
                        let mut spots = spots.borrow_mut();
                        spots.row.push((id, bounds));
                        if more {
                            spots.more = Some(bounds);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, event, window, cx| this.down(id, event, window, cx)))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| this.customise.update(cx, |customise, cx| customise.hold_end(cx))))
            .on_click(cx.listener(move |this, event, window, cx| this.clicked(id, event, window, cx)))
            .on_mouse_down(MouseButton::Right, cx.listener(move |this, event: &MouseDownEvent, window, cx| this.open_moves(id, event.position, window, cx)))
            .on_action(cx.listener(move |this, _: &PickPart, window, cx| {
                let part = this.part(id);
                this.customise.update(cx, |customise, cx| customise.pick_now(part, window, cx));
            }))
            // Its left edge on More's, outside More's border.
            .children(menu.map(|menu| div().absolute().top_full().left(-look.length(token::BORDER_WIDTH)).child(menu)));
        if let Some(handle) = self.handle(id) {
            button = button.track_focus(handle);
        }
        labelled(button, Role::Button, name).into_any_element()
    }

    fn more_menu(&self, placed: &Placed, active: usize, carried: Option<&'static str>, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let opacity = prefs::get().button_row.left_opacity;
        let spots = self.spots.clone();
        let mut list = menu_box(look, "more-menu")
            .key_context(MENU_CONTEXT)
            .track_focus(&self.menu_focus)
            .on_action(cx.listener(|this, _: &MenuUp, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &MenuDown, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &MenuPick, window, cx| this.pick(window, cx)))
            .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, _, cx| {
                let on_more = this.spots.borrow().more.is_some_and(|more| more.contains(&event.position));
                // A part picked or held in the menu keeps it open, so its toolbar stays over the part.
                let customise = this.customise.read(cx);
                let picking = customise.held() || customise.picked_block().is_some_and(|block| this.spec.control(block).is_some());
                if this.lift.is_none() && this.moves.is_none() && !on_more && !picking {
                    this.more_open = None;
                    cx.notify();
                }
            }))
            .relative()
            .child(canvas(move |bounds, _, _| spots.borrow_mut().menu_area = Some(bounds), |_, _, _, _| {}).absolute().top_0().left_0().size_full());
        for (at, id) in self.shown(placed, self.spec.more, cx).into_iter().enumerate() {
            let Some(control) = self.spec.control(id) else { continue };
            let spots = self.spots.clone();
            let name = self.own(id, look, cx).label;
            let part = self.part(id);
            let one = item(look, SharedString::from(format!("more-{id}")), name.clone(), control.icon, at == active && self.moves.is_none());
            let one = adorn(one, &self.customise, &part, placed.movable(id), look, cx)
                .when(carried == Some(id), |one| one.opacity(opacity))
                .tooltip(tip(words::get(control.tip)))
                .relative()
                .child(canvas(move |bounds, _, _| spots.borrow_mut().menu.push((id, bounds)), |_, _, _, _| {}).absolute().top_0().left_0().size_full())
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, event, window, cx| this.down(id, event, window, cx)))
                .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| this.customise.update(cx, |customise, cx| customise.hold_end(cx))))
                .on_click(cx.listener(move |this, event, window, cx| this.clicked(id, event, window, cx)))
                .on_mouse_down(MouseButton::Right, cx.listener(move |this, event: &MouseDownEvent, window, cx| this.open_moves(id, event.position, window, cx)));
            list = list.child(labelled(one, Role::MenuItem, name));
        }
        // No position: anchored stands where its parent lays it out, under More, and is kept in the window.
        let list = labelled(list, Role::Menu, words::get(self.spec.more));
        deferred(anchored().snap_to_window().child(list)).with_priority(1).into_any_element()
    }

    fn moves_menu(&self, placed: &Placed, open: &Moves, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        // A right-click on another control opens its own moves on the same press: only these shut.
        let drawn = (open.id, open.at);
        let mut list = menu_box(look, "moves-menu")
            .key_context(MENU_CONTEXT)
            .track_focus(&self.menu_focus)
            .on_action(cx.listener(|this, _: &MenuUp, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &MenuDown, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &MenuPick, window, cx| this.pick(window, cx)))
            .on_mouse_down_out(cx.listener(move |this, _, _, cx| {
                if this.moves.as_ref().is_some_and(|now| now.id == drawn.0 && now.at == drawn.1) {
                    this.moves = None;
                    cx.notify();
                }
            }));
        let heads = self.heads(open.id, cx);
        let glyphs = |word: &str| match word {
            "pick.customise_this" => Some("pencil"),
            "pick.hide" => Some("eye-off"),
            "pick.show" => Some("eye"),
            _ => None,
        };
        let words_in = heads.into_iter().chain(moves(placed, open.id, self.spec.slots()).into_iter().map(|(word, _)| word));
        for (at, word) in words_in.enumerate() {
            let one = item(look, SharedString::from(format!("move-{word}")), words::get(word), glyphs(word), at == open.active).on_click(cx.listener(move |this, _, window, cx| {
                if let Some(open) = &mut this.moves {
                    open.active = at;
                }
                this.pick(window, cx);
            }));
            list = list.child(labelled(one, Role::MenuItem, words::get(word)));
        }
        let list = labelled(list, Role::Menu, words::get("button_row.menu"));
        div().absolute().child(deferred(anchored().position(open.at).snap_to_window().child(list)).with_priority(2)).into_any_element()
    }

    /// The pointer, wherever it goes in the window, while a control is held or carried.
    fn follow(&self, cx: &mut Context<Self>) -> AnyElement {
        let this = cx.entity().downgrade();
        canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let moving = this.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        let _ = moving.update(cx, |row, cx| row.moved_to(event.position, cx));
                    }
                });
                let letting = this.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        let _ = letting.update(cx, |row, cx| row.let_go(cx));
                    }
                });
            },
        )
        .absolute()
        .size_full()
        .into_any_element()
    }

    /// The carried control under the pointer, and the line where it would land.
    fn ghost(&self, lift: &Lift, look: &Look, cx: &App) -> Vec<AnyElement> {
        let Some(control) = self.spec.control(lift.id) else { return Vec::new() };
        let carried = face(control, false, &self.own(lift.id, look, cx), look).opacity(prefs::get().button_row.lifted_opacity).shadow(look.shadows(token::SHADOW_OVERLAY));
        let mut drawn = vec![div().absolute().child(deferred(anchored().position(lift.pointer - lift.grip).child(carried)).with_priority(3)).into_any_element()];
        if let Some(line) = self.line {
            let bar = div().w(line.size.width).h(line.size.height).rounded(look.length(token::RADIUS_SM)).bg(look.color(token::ACCENT));
            drawn.push(div().absolute().child(deferred(anchored().position(line.origin).child(bar)).with_priority(3)).into_any_element());
        }
        drawn
    }
}
