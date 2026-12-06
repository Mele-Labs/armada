//! The pieces the Voyage pane and the sitting are drawn from: a chip filled with a state's wash, a block under a header band, the
//! small caps over a side section, and a note's round mark. Every value is a token; the hi-fi sketch's own CSS is named beside each.

use gpui::{div, prelude::*, px, AnyElement, Div, ElementId, FontWeight, Hsla, SharedString, Stateful};

use crate::look::{token, Look};
use crate::titlebar::parts::glyph;

/// What state a chip, a glyph or a node says, by the status hue it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Landed in the branch, or green (`ok`).
    Done,
    /// Waiting on a review or on him (`plan`).
    Waiting,
    /// Being built (`run`).
    Running,
    /// Broke (`bad`).
    Failed,
    /// Not started, or waiting behind something (`idle`).
    Quiet,
}

impl Tone {
    /// The words of the state: the glyph and the chip's text.
    pub fn ink(self, look: &Look) -> Hsla {
        look.color(match self {
            Tone::Done => token::STATUS_COMPLETED_SUCCESS,
            Tone::Waiting => token::STATUS_AWAITING_REVIEW,
            Tone::Running => token::STATUS_RUNNING,
            Tone::Failed => token::STATUS_COMPLETED_FAILED,
            Tone::Quiet => token::FG_MUTED,
        })
    }

    /// The fill behind it.
    pub fn wash(self, look: &Look) -> Hsla {
        look.color(match self {
            Tone::Done => token::STATUS_COMPLETED_SUCCESS_BG,
            Tone::Waiting => token::STATUS_AWAITING_REVIEW_BG,
            Tone::Running => token::STATUS_RUNNING_BG,
            Tone::Failed => token::STATUS_COMPLETED_FAILED_BG,
            Tone::Quiet => token::BG_HOVER,
        })
    }
}

/// A chip filled with the state's wash, its words and glyph in the state's hue (`.chip`).
pub fn chip(look: &Look, tone: Tone, icon: Option<&str>, words: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1) + px(1.))
        .h(look.length(token::H_BADGE))
        .px(look.length(token::SPACE_2))
        .rounded(look.length(token::H_BADGE) / 2.)
        .bg(tone.wash(look))
        .text_color(tone.ink(look))
        .text_size(look.length(token::TEXT_2XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
        .whitespace_nowrap()
        .children(icon.map(|name| glyph(name, look.length(token::TEXT_2XS), tone.ink(look))))
        .child(words.into())
}

/// A chip in the accent's faint fill, as the context a talk box is bound to is drawn (`.ctx`).
pub fn context_chip(look: &Look, icon: &str, words: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1) + px(1.))
        .h(look.length(token::H_BADGE))
        .px(look.length(token::SPACE_2))
        .rounded(look.length(token::H_BADGE) / 2.)
        .bg(look.color(token::ACCENT_FAINT))
        .text_color(look.color(token::ACCENT))
        .text_size(look.length(token::TEXT_2XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
        .whitespace_nowrap()
        .child(glyph(icon, look.length(token::TEXT_2XS), look.color(token::ACCENT)))
        .child(words.into())
}

/// A block under a header band (`.blk`): a hairline outline all round, the band across the top with its glyph, its title in small
/// caps and whatever `right` holds at its end, and `body` under it.
pub fn block(look: &Look, id: impl Into<ElementId>, icon: &str, title: &str, right: Option<AnyElement>, body: Vec<AnyElement>) -> Stateful<Div> {
    let band = div()
        .flex_none()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .h(look.length(token::H_ROW_HEADER))
        .px(look.length(token::SPACE_3))
        .bg(look.color(token::BG_RAISED))
        .border_b(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_SUBTLE))
        .text_size(look.length(token::TEXT_2XS))
        .line_height(look.length(token::LEADING_2XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
        .text_color(look.color(token::FG_MUTED))
        .child(glyph(icon, look.length(token::TEXT_2XS) + px(1.), look.color(token::FG_MUTED)))
        .child(SharedString::from(title.to_uppercase()))
        .child(div().flex_1())
        .children(right);
    div()
        .id(id)
        .flex_none()
        .flex()
        .flex_col()
        .rounded(look.length(token::RADIUS_LG))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_SUBTLE))
        .overflow_hidden()
        .child(band)
        .children(body)
}

/// The small caps over a side section (`.sh`).
pub fn caps(look: &Look, words: &str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1) + px(2.))
        .mb(look.length(token::SPACE_1) + px(2.))
        .text_size(look.length(token::TEXT_2XS))
        .line_height(look.length(token::LEADING_2XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
        .text_color(look.color(token::FG_SUBTLE))
        .child(SharedString::from(words.to_uppercase()))
}

/// The round mark of the person who wrote a note, on the owner's own colour with the initial in the ground's (`.you`).
pub fn you(look: &Look, initial: &str) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(look.length(token::H_CONTROL_SM) - px(2.))
        .rounded(look.length(token::H_CONTROL_SM) / 2.)
        .bg(look.color(token::YOU))
        .text_size(look.length(token::TEXT_2XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
        .text_color(look.color(token::BG_BASE))
        .child(SharedString::from(initial.to_string()))
}
