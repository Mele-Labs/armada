//! The Ready to try card, on fixture content: Classic's head band, what the build is, and its answers on a row he
//! rearranges by holding a button and dropping it on More or back on the row (`button_row`). A press says which
//! answer it was; nothing is sent.

use gpui::{div, prelude::*, Context, Entity, FontWeight, Hsla, Rgba, Role, Subscription, Window};

use crate::button_row::{ButtonRow, Control, Kind, Pressed, RowSpec};
use crate::cards::{self, CardSlot};
use crate::customise::kit::tip;
use crate::customise::tokens::look_for;
use crate::customise::Customise;
use crate::labels::labelled;
use crate::look::{token, Look, Token};
use crate::thread::ThreadStandIn;
use crate::{prefs, words};

/// The card's module id, whose look it draws with.
const MODULE: &str = "ready";

/// Classic's answers to a build: Looks good and Ask for changes, then More, Explain and Discuss, with Show me how,
/// Skip and Remind me in More.
static ANSWERS: RowSpec = RowSpec {
    place: "ready.answers",
    home: "ready",
    name: "ready.answers",
    more: "ready.more",
    row: &[
        Control { id: "ready.looks_good", tip: "ready.looks_good_tip", icon: None, kind: Kind::Approve },
        Control { id: "ready.ask_for_changes", tip: "ready.ask_for_changes_tip", icon: None, kind: Kind::Secondary },
        Control { id: "ready.more", tip: "ready.more_tip", icon: Some("ellipsis"), kind: Kind::Secondary },
        Control { id: "ready.explain", tip: "ready.explain_tip", icon: Some("message-circle-question-mark"), kind: Kind::Secondary },
        Control { id: "ready.discuss", tip: "ready.discuss_tip", icon: Some("messages-square"), kind: Kind::Secondary },
    ],
    menu: &[
        Control { id: "ready.show_me_how", tip: "ready.show_me_how_tip", icon: Some("play"), kind: Kind::Secondary },
        Control { id: "ready.skip", tip: "ready.skip_tip", icon: Some("skip-forward"), kind: Kind::Secondary },
        Control { id: "ready.remind_me", tip: "ready.remind_me_tip", icon: Some("clock"), kind: Kind::Secondary },
    ],
};

pub struct ReadyCard {
    /// The live cards above it, where the build card ships.
    cards: Entity<CardSlot>,
    answers: Entity<ButtonRow>,
    /// A thread's frame under it, whose parts he can change in Customise.
    thread: Entity<ThreadStandIn>,
    /// The answer last pressed, by id.
    said: Option<&'static str>,
    _pressed: Subscription,
}

impl ReadyCard {
    pub fn new(customise: Entity<Customise>, cx: &mut Context<Self>) -> ReadyCard {
        let cards = cx.new(|cx| CardSlot::new(cards::ABOVE_READY, customise.clone(), cx));
        let thread = cx.new(|cx| ThreadStandIn::new(customise.clone(), cx));
        let answers = cx.new(|cx| ButtonRow::new(&ANSWERS, MODULE, customise, cx));
        let pressed = cx.subscribe(&answers, |this, _, pressed: &Pressed, cx| {
            this.said = Some(pressed.0);
            cx.notify();
        });
        ReadyCard { cards, answers, thread, said: None, _pressed: pressed }
    }
}

/// `ink` laid over the card's ground by `share`, opaque, as Classic tints its head band.
fn mixed(look: &Look, ink: Token, share: f32) -> Hsla {
    let (base, ink) = (Rgba::from(look.color(token::BG_RAISED)), Rgba::from(look.color(ink)));
    let at = |from: f32, to: f32| from + (to - from) * share;
    Rgba { r: at(base.r, ink.r), g: at(base.g, ink.g), b: at(base.b, ink.b), a: 1. }.into()
}

impl Render for ReadyCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = look_for(MODULE, cx);
        let tints = &prefs::get().ready;
        let state = token::STATUS_COMPLETED_SUCCESS;
        let ink = look.color(state);
        let edge = look.length(token::BORDER_WIDTH);
        let corner = look.length(token::RADIUS_LG) * tints.corner_scale;
        let chip = labelled(
            div()
                .id("ready-state")
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .px(look.length(token::SPACE_2))
                .rounded(look.length(token::H_CONTROL_SM))
                .bg(ink.opacity(tints.chip_tint))
                .text_size(look.length(token::TEXT_2XS))
                .line_height(look.length(token::LEADING_2XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                .text_color(ink)
                .tooltip(tip(words::get("ready.state_tip")))
                .child(gpui::svg().path(crate::assets::icon_path("circle-dot")).flex_none().size(look.length(token::TEXT_2XS)).text_color(ink))
                .child(words::get("ready.state")),
            Role::Status,
            words::get("ready.state"),
        );
        let job = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_XS))
            .text_color(look.color(token::FG_MUTED))
            .child(words::get("ready.job"));
        let head = div()
            .flex()
            .items_center()
            .min_w_0()
            .gap(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_4))
            .py(look.length(token::SPACE_3))
            .rounded_t(corner - edge)
            .bg(mixed(&look, state, tints.band_tint))
            .border_b(edge)
            .border_color(ink.opacity(tints.band_edge))
            .child(chip)
            .child(job);
        let about = div()
            .px(look.length(token::SPACE_4))
            .pt(look.length(token::SPACE_3))
            .text_size(look.length(token::TEXT_BASE))
            .line_height(look.length(token::LEADING_BASE))
            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
            .child(words::get("ready.about"));
        let said = self.said.map(|id| {
            let line = div()
                .id("ready-said")
                .flex()
                .gap(look.length(token::SPACE_2))
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_XS))
                .child(div().font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).child(words::get(id)))
                .child(div().text_color(look.color(token::FG_MUTED)).child(words::get("ready.fixture")));
            labelled(line, Role::Status, format!("{} {}", words::get(id), words::get("ready.fixture")))
        });
        let foot = div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .mt(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_4))
            .py(look.length(token::SPACE_3))
            .border_t(edge)
            .border_color(look.color(token::BORDER_SUBTLE))
            .child(self.answers.clone())
            .children(said);
        let card = div()
            .id("ready-card")
            .flex()
            .flex_col()
            .rounded(corner)
            .border(edge)
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_RAISED))
            .shadow(look.shadows(token::SHADOW_CARD))
            .child(head)
            .child(about)
            .child(foot);
        div().id("ready-scroll").size_full().overflow_y_scroll().p(look.length(token::SPACE_4)).flex().flex_col().child(self.cards.clone()).child(labelled(card, Role::Group, words::get("ready.state"))).child(self.thread.clone())
    }
}
