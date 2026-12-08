//! Chartroom surfaces shared by the native fixtures.

use gpui::{div, prelude::*, Div, Hsla};

use crate::tokens::Tokens;

pub fn card(look: &Tokens, fill: Hsla) -> Div {
    div().flex().flex_col().gap(look.length("panel-gap")).p(look.length("card-padding"))
        .bg(fill).border(look.length("hairline")).border_color(look.color("outline-variant"))
        .rounded(look.length("panel-radius"))
}

pub fn list_row(look: &Tokens) -> Div {
    div().flex().items_center().gap(look.length("item-gap")).p(look.length("item-gap"))
        .bg(look.color("surface-container-low")).rounded(look.length("item-radius"))
}
