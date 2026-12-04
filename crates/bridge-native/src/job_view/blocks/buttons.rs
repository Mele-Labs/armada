//! The document's buttons, in its own corners: one with the accent's fill, and quiet ones.

use gpui::{div, prelude::*, FontWeight, SharedString, Stateful};

use super::theme::Shape;
use crate::look::{token, Look};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Press {
    /// The accent's fill: what the block is for.
    Primary,
    /// Words alone, a ground under them on hover.
    Quiet,
    /// A raised ground with a hairline.
    Plain,
}

/// A button of the document; the caller adds `on_click`, its tooltip and its label.
pub(super) fn button(look: &Look, shape: &Shape, id: String, said: &'static str, press: Press, on: bool) -> Stateful<gpui::Div> {
    let base = div()
        .id(SharedString::from(id))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .h(look.length(token::H_CONTROL))
        .px(look.length(token::SPACE_3))
        .rounded(shape.corner())
        .border(look.length(token::BORDER_WIDTH))
        .border_color(gpui::transparent_black())
        .text_size(look.length(token::TEXT_SM))
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
        .child(said);
    let styled = match press {
        Press::Primary => base.bg(look.color(token::ACCENT)).text_color(look.color(token::TEXT_ON_ACCENT)).when(on, |button| button.hover(|style| style.bg(look.color(token::ACCENT_HOVER)))),
        Press::Quiet => base.text_color(look.color(token::FG_MUTED)).when(on, |button| button.hover(|style| style.bg(look.color(token::BG_RAISED)).text_color(look.color(token::FG_DEFAULT)))),
        Press::Plain => base
            .bg(look.color(token::BG_RAISED))
            .border_color(look.color(token::BORDER_DEFAULT))
            .text_color(look.color(token::FG_DEFAULT))
            .when(on, |button| button.hover(|style| style.bg(look.color(token::BG_HOVER)).border_color(look.color(token::BORDER_STRONG)))),
    };
    styled.when(on, |button| button.cursor_pointer()).when(!on, |button| button.opacity(0.4))
}
