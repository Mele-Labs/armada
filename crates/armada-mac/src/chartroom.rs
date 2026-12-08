//! Chartroom surfaces shared by the native fixtures.

use gpui::{div, prelude::*, Div, Hsla};

use crate::look::home_fixture_tokens::Tokens;

pub(crate) fn card(look: &Tokens, fill: Hsla) -> Div {
    div().flex().flex_col().gap(look.length("panel-gap")).p(look.length("card-padding"))
        .bg(fill).border(look.length("hairline")).border_color(look.color("outline-variant"))
        .rounded(look.length("panel-radius"))
}
