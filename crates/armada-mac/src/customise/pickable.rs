//! A part made pickable where it is drawn: it notes where it stands, wears the ring while picked, shows a grip
//! beside it where it can be moved, and hears the press, hold, right-click, chord and key that pick it (`pick`).

use gpui::{canvas, div, prelude::*, px, App, Div, Entity, FocusHandle, MouseButton, Stateful};

use super::kit::icon;
use super::pick::{Part, PickPart};
use super::Customise;
use crate::look::{token, Look};
use crate::prefs;

/// The group a part's grip shows on hover of.
pub const GROUP: &str = "pickable-part";

/// `element` noted, ringed while picked, faint while hidden in Customise, and with a grip at its left where it
/// `moves` and Customise is on or it is picked. The presses stay the caller's, as a row's control has its own.
pub fn adorn(element: Stateful<Div>, customise: &Entity<Customise>, part: &Part, moves: bool, look: &Look, cx: &App) -> Stateful<Div> {
    let this = customise.read(cx);
    let pick = &prefs::get().pick;
    let picked = this.picked_block() == Some(part.block);
    let on = this.on();
    let faint = on && part.hide && this.is_hidden(part.home, part.block);
    let spots = this.picking().spots.clone();
    let block = part.block;
    let out = px(pick.ring_width + pick.ring_offset);
    let (ring, grip) = (look.color(token::ACCENT), look.color(token::FG_SUBTLE));
    element
        .relative()
        .group(GROUP)
        .when(faint, |element| element.opacity(pick.hidden_opacity))
        .child(
            canvas(
                move |bounds, window, _| {
                    let before = spots.borrow_mut().insert(block, bounds);
                    // The toolbar was placed from where the part stood last frame; where it moved, draw again.
                    if picked && before != Some(bounds) {
                        window.on_next_frame(|window, _| window.refresh());
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .when(picked, |element| {
            element.child(
                div().absolute().top(-out).left(-out).right(-out).bottom(-out).border(px(pick.ring_width)).border_color(ring).rounded(look.length(token::RADIUS_MD) + out),
            )
        })
        .when(moves && (on || picked), |element| {
            element.child(
                div()
                    .absolute()
                    .right_full()
                    .top_0()
                    .bottom_0()
                    .flex()
                    .items_center()
                    .opacity(0.)
                    .group_hover(GROUP, |style| style.opacity(1.))
                    .child(icon(look, "grip-vertical", grip)),
            )
        })
}

/// `element` adorned, and picked by a hold, a right-click's menu, ctrl-alt-cmd, its key where it has `focus`, or
/// in Customise by a click.
pub fn pickable(element: Stateful<Div>, customise: &Entity<Customise>, part: Part, focus: Option<&FocusHandle>, look: &Look, cx: &App) -> Stateful<Div> {
    let on = customise.read(cx).on();
    let (tint, lit) = (look.color(token::ACCENT_FAINT), look.color(token::ACCENT));
    let element = adorn(element, customise, &part, false, look, cx)
        .when(on, |element| element.cursor_pointer().hover(move |style| style.bg(tint)))
        .when_some(focus, |element, focus| element.track_focus(focus).focus_visible(move |style| style.border_color(lit)));
    let (down, up, right, click, key) = (customise.clone(), customise.clone(), customise.clone(), customise.clone(), customise.clone());
    let (pressed, menu, clicked) = (part.clone(), part.clone(), part.clone());
    element
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            down.update(cx, |this, cx| this.press_down(pressed.clone(), event, window, cx));
        })
        .on_mouse_up(MouseButton::Left, move |_, _, cx| up.update(cx, |this, cx| this.hold_end(cx)))
        .on_mouse_down(MouseButton::Right, move |event, _, cx| {
            cx.stop_propagation();
            right.update(cx, |this, cx| this.open_menu(menu.clone(), event.position, cx));
        })
        .on_click(move |event, window, cx| {
            let swallowed = click.update(cx, |this, _| this.take_swallow());
            if swallowed && !event.is_keyboard() {
                cx.stop_propagation();
                return;
            }
            if click.read(cx).on() {
                cx.stop_propagation();
                click.update(cx, |this, cx| this.pick_now(clicked.clone(), window, cx));
            }
        })
        .on_action(move |_: &PickPart, window, cx| key.update(cx, |this, cx| this.pick_now(part.clone(), window, cx)))
}
