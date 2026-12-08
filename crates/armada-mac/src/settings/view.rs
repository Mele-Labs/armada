//! Stand-in for Classic's `settings::view`: the four helpers the Theme section draws with, copied from
//! `crates/bridge-native/src/settings/view.rs` as they are there.

use gpui::{div, prelude::*, AnyElement, App, Bounds, Div, FocusHandle, FontWeight, Hsla, Pixels, Role, SharedString, Stateful, Window};

use crate::look::{token, Look};

fn mono(look: &Look) -> SharedString {
    look.font_stack(token::FONT_MONO).into_iter().next().unwrap_or_default()
}

/// The focus colour, from the theme's focus edge, as every native ring takes it.
fn ring_colour(look: &Look) -> Hsla {
    look.edge(token::FOCUS_RING).map_or(look.color(token::ACCENT), |(_, colour)| colour)
}

/// The ring a focused control draws, in the focus colour.
pub fn ringed(look: &Look, element: Stateful<Div>, focus: &FocusHandle, window: &Window) -> Stateful<Div> {
    if focus.is_focused(window) {
        element.border(look.length(token::FOCUS_RING_WIDTH)).border_color(ring_colour(look))
    } else {
        element
    }
}

/// A card, as Classic's `Card` with a header: the title, what sits at the header's right, then the body.
pub fn card(look: &Look, id: impl Into<gpui::ElementId>, title: &str, right: Option<AnyElement>, body: Vec<AnyElement>) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex_none()
        .flex()
        .flex_col()
        .rounded(look.length(token::RADIUS_LG))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_SUBTLE))
        .bg(look.color(token::SURFACE_CARD))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(look.length(token::SPACE_3))
                .px(look.length(token::PAD_CARD))
                .pt(look.length(token::PAD_CARD))
                .pb(look.length(token::SPACE_4))
                .child(
                    div()
                        .text_size(look.length(token::TEXT_XS))
                        .line_height(look.length(token::LEADING_XS))
                        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                        .text_color(look.color(token::FG_DEFAULT))
                        .child(SharedString::from(title.to_string())),
                )
                .children(right),
        )
        .child(div().flex().flex_col().gap(look.length(token::SPACE_6)).px(look.length(token::PAD_CARD)).pb(look.length(token::PAD_CARD)).children(body))
}

/// What was refused, in its own words, red. A span in backticks is drawn as inline code. Each word is its own
/// piece, so the line wraps between words.
pub fn refusal(look: &Look, said: impl Into<SharedString>) -> Div {
    let said: SharedString = said.into();
    let ink = look.color(token::STATUS_COMPLETED_FAILED);
    let words = said.split('`').enumerate().flat_map(|(n, part)| part.split_whitespace().map(move |word| (n % 2 == 1, word.to_string()))).map(|(code, word)| {
        let piece = div().child(word);
        if code {
            piece.px(look.length(token::SPACE_1)).rounded(look.length(token::RADIUS_SM)).bg(look.color(token::BG_SUNKEN)).font_family(mono(look))
        } else {
            piece
        }
    });
    div()
        .flex()
        .flex_wrap()
        .items_baseline()
        .gap_x(look.length(token::SPACE_1))
        .text_size(look.length(token::TEXT_XS))
        .line_height(look.length(token::LEADING_XS))
        .text_color(ink)
        .children(words)
}

/// Where a labelled element was drawn last frame, for a list opened under it.
pub fn bounds_of(window: &Window, cx: &App, role: Role, name: &str) -> Option<Bounds<Pixels>> {
    cx.try_global::<crate::labels::LabelBook>().and_then(|book| book.find(window.window_handle().window_id(), role, name)).map(|drawn| drawn.bounds)
}
