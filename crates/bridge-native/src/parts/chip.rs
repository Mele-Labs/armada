//! A chip: a small word in a colour, on a tint of it, ringed by a hairline of it.
//!
//! Its look is the state chip's (`job_view/band_card.rs`, `state_chip`): a round-ended pill, the
//! colour at 16 percent behind the word, 2xs medium type, a glyph before the word. The Mac pill
//! (`pairing.rs`, `pill`) draws the same tint with square corners; the state chip is the one on
//! most screens. The hairline in the hue is the screens' rule for a coloured thing.

use gpui::{div, prelude::*, AnyElement, Div, ElementId, FontWeight, Hsla, Role, SharedString, Stateful};
use ipc::MacColour;

use crate::labels::labelled;
use crate::look::{token, Look};

pub fn chip(look: &Look, id: impl Into<ElementId>, ink: Hsla, glyph: Option<&str>, said: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1))
        .px(look.length(token::SPACE_2))
        .rounded_full()
        .border(look.length(token::BORDER_WIDTH))
        .border_color(ink.opacity(0.4))
        .bg(ink.opacity(0.16))
        .text_size(look.length(token::TEXT_2XS))
        .line_height(look.length(token::LEADING_2XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
        .text_color(ink)
        .children(glyph.map(|name| super::glyph(name, look.length(token::TEXT_2XS), ink)))
        .child(said.into())
}

/// The hue of a Mac's colour.
pub fn colour_of(look: &Look, colour: MacColour) -> Hsla {
    look.color(match colour {
        MacColour::Blue => token::SKETCH_BLUE,
        MacColour::Teal => token::SKETCH_TEAL,
        MacColour::Green => token::SKETCH_GREEN,
        MacColour::Orange => token::SKETCH_ORANGE,
    })
}

/// A chip for a Mac the window may not list, such as a teammate's, in the hue given.
pub fn pill_in(look: &Look, id: SharedString, name: &str, hue: gpui::Hsla) -> AnyElement {
    labelled(pill_drawn(look, id, name, hue), Role::Image, SharedString::from(name.to_string())).into_any_element()
}

/// A Mac's chip beside a name that matters more: it gives way to the name, stops at a width of its own, ends in an
/// ellipsis, and the whole Mac name is its tooltip.
pub fn pill_capped(look: &Look, id: SharedString, name: &str, hue: gpui::Hsla) -> AnyElement {
    let said = SharedString::from(name.to_string());
    div()
        .id(SharedString::from(format!("{id}-slot")))
        .flex()
        .min_w_0()
        .max_w(look.length(token::SPACE_12) * 2.25)
        .tooltip(move |window, cx| gpui_component::tooltip::Tooltip::new(said.clone()).build(window, cx))
        .child(pill_in(look, id, name, hue))
        .into_any_element()
}

pub fn pill_drawn(look: &Look, id: SharedString, name: &str, hue: gpui::Hsla) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .max_w_full()
        .truncate()
        .px(look.length(token::SPACE_1))
        .rounded(look.length(token::RADIUS_SM))
        .bg(hue.opacity(0.16))
        .text_color(hue)
        .text_size(look.length(token::TEXT_2XS))
        .line_height(look.length(token::LEADING_XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
        .child(SharedString::from(name.to_string()))
}
