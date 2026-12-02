//! The card: one decision, drawn whole. A head band names its kind and title, its options are its body, and the acts at its
//! foot close it. A Job's Needs you draws a question the Job asks on it (`job_view/needs_card.rs`).
//!
//! **A press on an option, or its number, settles the card at once** with that option.

pub(crate) mod kind;
pub(crate) mod press;

use std::rc::Rc;

use gpui::{div, prelude::*, AnyElement, Context, Div, FontWeight, Role, SharedString, Stateful, Window};

pub(crate) use kind::Kind;
use press::{chip, kind_chip, pressed, round};
use crate::labels::labelled;
use crate::look::{token, Look};
use crate::titlebar::parts::{glyph, kbd, tip};

/// An option's name for a reader: its label, then its cost.
fn option_name(label: &SharedString, cost: Option<&SharedString>) -> String {
    match cost {
        Some(cost) => format!("{label}, {cost}"),
        None => label.to_string(),
    }
}

/// The card's frame: its hue on its edge, a raised ground, rounded corners.
pub(crate) fn card_frame(id: &str, look: &Look) -> Stateful<Div> {
    div()
        .id(SharedString::from(format!("card-{id}")))
        .flex_none()
        .rounded(round(look))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::OPERATOR_EDGE))
        .bg(look.color(token::BG_RAISED))
        .overflow_hidden()
}

/// The card's head band: its kind chip and its title, with room after them for the chips that name what it is about.
fn card_head(kind: Kind, title: SharedString, look: &Look) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .px(look.length(token::SPACE_4))
        .py(look.length(token::SPACE_3))
        .bg(look.color(token::OPERATOR_FAINT))
        .border_b(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::OPERATOR_EDGE))
        .child(kind_chip(kind, look))
        .child(div().flex_1().min_w(gpui::relative(0.5)).text_size(look.length(token::TEXT_LG)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(title))
}

/// Fleet's refusal of his last press on the card, in red.
fn refused_line(why: SharedString, look: &Look) -> impl IntoElement {
    labelled(
        div()
            .id("card-refused")
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .text_size(look.length(token::TEXT_SM))
            .text_color(look.color(token::STATUS_COMPLETED_FAILED))
            .child(glyph("circle-alert", look.length(token::SPACE_4), look.color(token::STATUS_COMPLETED_FAILED)))
            .child(div().flex_1().min_w_0().child(why.clone())),
        Role::Alert,
        why,
    )
}

/// The group the option rows stand in.
fn option_group(id: &str, rows: impl IntoIterator<Item = impl IntoElement>, look: &Look) -> Div {
    div().mt(look.length(token::SPACE_1)).child(labelled(div().id(SharedString::from(format!("options-{id}"))).flex().flex_col().gap(look.length(token::SPACE_2)).children(rows), Role::Group, "Options"))
}

/// One option row, without its press: the key badge where a mark would stand, the label and its cost, My pick on the
/// pick, and Choose at the right where the pointer or the keys are on it.
fn option_row(card: &str, at: usize, label: &SharedString, cost: Option<&SharedString>, pick: bool, keyed: bool, look: &Look) -> Stateful<Div> {
    let said = match (cost, pick) {
        (Some(cost), true) => format!("My pick. {cost}"),
        (Some(cost), false) => cost.to_string(),
        (None, true) => "My pick".into(),
        (None, false) => String::new(),
    };
    let (accent, fill) = (look.color(token::ACCENT), look.color(token::BG_HOVER));
    let group = SharedString::from(format!("option-{card}-{at}"));
    let choose = chip("Choose", look.color(token::TEXT_ON_ACCENT), accent, look)
        .id(SharedString::from(format!("choose-{card}-{at}")))
        .child(glyph("chevron-right", look.length(token::SPACE_3), look.color(token::TEXT_ON_ACCENT)))
        .opacity(0.)
        .group_hover(group.clone(), |style| style.opacity(1.));
    div()
        .id(SharedString::from(format!("option-{card}-{at}")))
        .group(group)
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_3))
        .min_h(look.length(token::H_CONTROL_LG) + look.length(token::SPACE_3))
        .py(look.length(token::SPACE_2))
        .px(look.length(token::SPACE_3))
        .rounded(look.length(token::RADIUS_LG) * 1.25)
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(if pick { token::OPERATOR_EDGE } else { token::BORDER_DEFAULT }))
        .bg(look.color(if pick { token::OPERATOR_FAINT } else { token::BG_OVERLAY }))
        .text_size(look.length(token::TEXT_SM))
        .cursor_pointer()
        .hover(move |style| style.bg(fill).border_color(accent))
        .focusable()
        .tab_stop(true)
        .focus_visible(move |style| style.bg(fill).border_color(accent))
        .when(!said.is_empty(), |row| row.tooltip(tip(said.clone())))
        .when(keyed, |row| row.child(kbd((at + 1).to_string(), look)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).child(label.clone()))
                .children(cost.cloned().map(|cost| div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(cost))),
        )
        .when(pick, |row| row.child(div().text_size(look.length(token::TEXT_2XS)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::OPERATOR)).child("My pick")))
        .child(choose)
}

/// What a press on the card does, on the view that draws it.
pub(crate) type Act<V> = Rc<dyn Fn(&mut V, &mut Window, &mut Context<V>)>;

/// One thing a card offers: its label, what it costs or does, whether it is the pick, and what a press does.
pub(crate) struct Offer<V> {
    pub label: SharedString,
    pub cost: Option<SharedString>,
    pub pick: bool,
    pub act: Act<V>,
}

/// The card, as a view fills it. The view keeps what the card does; the card is drawn here.
pub(crate) struct Card<V> {
    /// The item's id, which names the card's elements.
    pub id: String,
    pub kind: Kind,
    pub title: SharedString,
    /// Chips at the head's end: what a question names.
    pub names: Vec<AnyElement>,
    /// Where the card stands among the ones behind it, at the head's end.
    pub stepper: Option<AnyElement>,
    pub offers: Vec<Offer<V>>,
    /// The number keys press its options: their caps show.
    pub keyed: bool,
    /// Fleet's refusal of the last press.
    pub refused: Option<SharedString>,
    /// The acts at its foot, right-aligned.
    pub foot: Vec<AnyElement>,
}

impl<V: 'static> Card<V> {
    /// The card whole.
    pub(crate) fn draw(self, look: &Look, cx: &Context<V>) -> AnyElement {
        let Card { id, kind, title, names, stepper, offers, keyed, refused, foot } = self;
        let head = card_head(kind, title.clone(), look).children(names).children(stepper);
        let rows = offers.into_iter().enumerate().map(|(at, offer)| {
            let row = option_row(&id, at, &offer.label, offer.cost.as_ref(), offer.pick, keyed, look);
            let act = offer.act;
            labelled(pressed(row, cx, move |this, window, cx| act(this, window, cx)), Role::Button, option_name(&offer.label, offer.cost.as_ref()))
        });
        let options = option_group(&id, rows, look);
        let refused = refused.map(|why| refused_line(why, look));
        let foot = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_end()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_4))
            .py(look.length(token::SPACE_3))
            .border_t(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .bg(look.color(token::BG_OVERLAY))
            .children(foot);
        let body = div().flex().flex_col().gap(look.length(token::SPACE_3)).px(look.length(token::SPACE_4)).py(look.length(token::SPACE_4)).child(options).children(refused);
        labelled(card_frame(&id, look).child(head).child(body).child(foot), Role::Article, title).into_any_element()
    }
}
