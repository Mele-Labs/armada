//! The presses and chips a card is drawn with, which other screens draw too.

use gpui::{div, prelude::*, Context, Div, FontWeight, Hsla, MouseButton, Pixels, SharedString, Stateful, Window};

use super::kind::Kind;
use crate::look::{token, Look};
use crate::titlebar::parts::{glyph, kbd};

/// The card's corners: rounder than a control's, as the native screens draw cards.
pub(crate) fn round(look: &Look) -> Pixels {
    look.length(token::RADIUS_LG) * 1.5
}

pub(crate) fn chip(word: impl Into<SharedString>, hue: Hsla, ground: Hsla, look: &Look) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1))
        .h(look.length(token::H_BADGE))
        .px(look.length(token::SPACE_2))
        .rounded_full()
        .bg(ground)
        .text_color(hue)
        .text_size(look.length(token::TEXT_2XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
        .child(word.into())
}

pub(crate) fn kind_chip(kind: Kind, look: &Look) -> Div {
    chip(kind.word, look.color(kind.hue), look.color(kind.ground), look)
}

/// A press on a card: the pick filled in the card's hue, the rest outlined, Later and Ask bare. `JobPick` is a
/// Job's own pick on one of its questions, filled in the accent that rings a Job's pick elsewhere.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Weight {
    Pick,
    JobPick,
    /// A press that undoes a failure: filled in the failed hue.
    Danger,
    Plain,
    Bare,
}

pub(crate) fn press(id: impl Into<SharedString>, label: SharedString, icon: Option<&'static str>, key: Option<SharedString>, weight: Weight, look: &Look) -> Stateful<Div> {
    let id: SharedString = id.into();
    let (ground, hover, ink, edge) = match weight {
        Weight::Pick => (look.color(token::OPERATOR), look.color(token::OPERATOR), look.color(token::FG_INVERSE), look.color(token::OPERATOR)),
        Weight::JobPick => (look.color(token::ACCENT), look.color(token::ACCENT_HOVER), look.color(token::TEXT_ON_ACCENT), look.color(token::ACCENT)),
        Weight::Danger => {
            let danger = look.color(token::STATUS_COMPLETED_FAILED);
            (danger, danger.opacity(0.85), look.color(token::FG_INVERSE), danger)
        }
        Weight::Plain => (look.color(token::BG_RAISED), look.color(token::BG_HOVER), look.color(token::FG_DEFAULT), look.color(token::BORDER_STRONG)),
        Weight::Bare => (gpui::transparent_black(), look.color(token::BG_HOVER), look.color(token::FG_MUTED), gpui::transparent_black()),
    };
    let ring = look.edge(token::FOCUS_RING).map_or(look.color(token::ACCENT), |(_, colour)| colour);
    let cap = key.map(|key| {
        let cap = kbd(key, look);
        if matches!(weight, Weight::Pick | Weight::JobPick | Weight::Danger) { cap.bg(ink.opacity(0.16)).border_color(ink.opacity(0.5)).text_color(ink) } else { cap }
    });
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .h(look.length(token::H_CONTROL_LG))
        .px(look.length(token::SPACE_3))
        .rounded(look.length(token::RADIUS_LG))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(edge)
        .bg(ground)
        .text_color(ink)
        .text_size(look.length(token::TEXT_SM))
        .font_weight(FontWeight(look.number(if matches!(weight, Weight::Pick | Weight::JobPick | Weight::Danger) { token::WEIGHT_HEADING } else { token::WEIGHT_MEDIUM })))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .focusable()
        .tab_stop(true)
        .focus_visible(move |style| style.border_color(ring))
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .children(icon.map(|icon| glyph(icon, look.length(token::SPACE_4), ink)))
        .child(label)
        .children(cap)
}

/// What a press does on a click, and on Enter or Space while it has the keys: the key goes no further,
/// so the view's own Enter is not said as well. Any view's, as the card it presses on is shared.
pub(crate) fn pressed<V: 'static>(element: Stateful<Div>, cx: &Context<V>, act: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static) -> Stateful<Div> {
    let act = std::rc::Rc::new(act);
    let by_key = act.clone();
    element.on_click(cx.listener(move |this, _, window, cx| act(this, window, cx))).on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
        let key = &event.keystroke;
        if matches!(key.key.as_str(), "enter" | "space") && !key.modifiers.modified() {
            cx.stop_propagation();
            by_key(this, window, cx);
        }
    }))
}
