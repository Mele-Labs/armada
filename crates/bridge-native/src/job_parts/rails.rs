//! The rail of small square presses a canvas stands at its edge, as the sketch pad and the lanes canvas draw it: one
//! press's frame, and a group of them.

use gpui::{div, prelude::*, AnyElement, MouseButton, Role, SharedString, Stateful};

use crate::labels::labelled;
use crate::look::{token, Look};

pub(crate) fn rail_frame(look: &Look, act: &'static str, on: bool, off: bool) -> Stateful<gpui::Div> {
    div()
        .id(SharedString::from(format!("rail-{act}")))
        .flex()
        .items_center()
        .justify_center()
        .size(look.length(token::H_CONTROL_SM))
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(if on { look.color(token::ACCENT) } else { gpui::transparent_black() })
        .when(on, |button| button.bg(look.color(token::ACCENT_MUTED)))
        .when(off, |button| button.opacity(0.4))
        .when(!off, |button| button.cursor_pointer().hover(|style| style.bg(look.color(token::BG_HOVER))))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

pub(crate) fn rail_group(look: &Look, said: &'static str, acts: Vec<AnyElement>) -> AnyElement {
    labelled(
        div()
            .id(said)
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .p(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .bg(look.color(token::BG_OVERLAY))
            .shadow(look.shadows(token::SHADOW_OVERLAY))
            .children(acts),
        Role::Group,
        said,
    )
    .into_any_element()
}
