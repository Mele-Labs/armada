//! What Jobs proposed, drawn on the board: a dashed outline in the hue of what waits on him, a chip naming the Job, and Approve
//! and Dismiss. Also the Open decisions block's Show settled and the field his outcome is typed in.

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, Hsla, MouseButton, Pixels, Role, SharedString};
use gpui_component::input::Input;
use ipc::{BoardProposal, MetricCall, MetricRecipe};

use super::board::Board;
use super::model::{self, Press, Proposed};
use crate::labels::labelled;
use crate::look::{token, Look, Token};
use crate::settings::view::ring_colour;
use crate::titlebar::parts::{glyph, mono, tip};

/// The hue of a proposal: it waits on him, as Needs you does.
pub(super) const PROPOSED_HUE: Token = token::YOU;

/// The line a recipe runs, as he would read it: the program and its arguments, or the method and the address.
pub(super) fn call_line(recipe: &MetricRecipe) -> String {
    match &recipe.call {
        MetricCall::Cli { argv, .. } => argv.join(" "),
        MetricCall::Http { method, url, .. } => format!("{method} {url}"),
        MetricCall::Mcp { server, tool, .. } => format!("{} {tool}", server.join(" ")),
    }
}

/// `Reads every 5 minutes`.
pub(super) fn every_words(secs: u32) -> String {
    match secs {
        0..=59 => format!("Reads every {secs} seconds"),
        60..=119 => "Reads every minute".to_string(),
        _ if secs % 3600 == 0 && secs >= 3600 => match secs / 3600 {
            1 => "Reads every hour".to_string(),
            hours => format!("Reads every {hours} hours"),
        },
        _ => format!("Reads every {} minutes", secs / 60),
    }
}

/// A dashed full outline in the proposal's hue, over a faint tint of it.
pub(super) fn dashed<E: Styled>(element: E, look: &Look) -> E {
    element.border(look.length(token::BORDER_WIDTH)).border_dashed().border_color(look.color(PROPOSED_HUE)).bg(look.color(PROPOSED_HUE).opacity(0.06))
}

/// The chip naming the Job that proposed it.
pub(super) fn job_chip(key: &str, job: &str, height: Pixels, look: &Look) -> AnyElement {
    let hue = look.color(PROPOSED_HUE);
    let said = format!("Proposed by {job}");
    labelled(
        div()
            .id(SharedString::from(format!("{key}-job")))
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .h(height)
            .max_w(look.length(token::SPACE_12) * 4.0)
            .px(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_SM))
            .bg(hue.opacity(0.16))
            .text_size(look.length(token::TEXT_2XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
            .text_color(hue)
            .tooltip(tip(said.clone()))
            .child(glyph("bot", look.length(token::SPACE_3), hue))
            .child(div().min_w_0().truncate().child(SharedString::from(job.to_string()))),
        Role::Label,
        said,
    )
    .into_any_element()
}

impl Board {
    /// One of Approve and Dismiss: a glyph with its word where `words`, else the glyph alone, `height` tall.
    fn answer_button(&self, id: String, approve: bool, proposed: &Proposed, words: bool, height: Pixels, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let (mark, word) = if approve { ("check", "Approve") } else { ("x", "Dismiss") };
        let name = format!("{word} {}", proposed.what);
        let hue = look.color(PROPOSED_HUE);
        let press = if approve { Press::Approve(proposed.id.clone()) } else { Press::Dismiss(proposed.id.clone()) };
        let pending = Board::held(&press).is_some_and(|held| self.acting.contains(&held));
        let ring = ring_colour(look);
        let (ground, edge, ink): (Hsla, Hsla, Hsla) = if approve { (hue.opacity(0.18), hue, hue) } else { (gpui::transparent_black(), look.color(token::BORDER_DEFAULT), look.color(token::FG_MUTED)) };
        let button = div()
            .id(SharedString::from(id))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .gap(look.length(token::SPACE_1))
            .h(height)
            .when(words, |button| button.px(look.length(token::SPACE_2)))
            .when(!words, |button| button.w(height))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(edge)
            .bg(ground)
            .text_size(look.length(token::TEXT_2XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
            .text_color(ink)
            .focusable()
            .tab_stop(!pending)
            .focus_visible(move |style| style.border_color(ring))
            .tooltip(tip(name.clone()))
            // A press on it is not a press on the row, nor the start of a drag of the block.
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                cx.stop_propagation();
                window.prevent_default();
            })
            .when(!pending, |button| {
                button.cursor_pointer().hover(|style| style.bg(look.color(token::BG_HOVER))).on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.press(press.clone(), cx);
                }))
            })
            .child(glyph(mark, look.length(token::SPACE_3), ink))
            .when(words, |button| button.child(word));
        labelled(button, Role::Button, name).into_any_element()
    }

    /// The Job's chip, then Approve and Dismiss.
    pub(super) fn answer_controls(&self, key: &str, proposed: &Proposed, words: bool, height: Pixels, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .child(job_chip(key, &proposed.job, height, look))
            .child(self.answer_button(format!("{key}-approve"), true, proposed, words, height, look, cx))
            .child(self.answer_button(format!("{key}-dismiss"), false, proposed, words, height, look, cx))
            .into_any_element()
    }

    /// A proposed panel's body: the line it would run, how often, and the filter that reads its answer.
    pub(super) fn proposed_metric_body(&self, slug: &str, recipe: &MetricRecipe, look: &Look) -> AnyElement {
        let line = |words: String, code: bool| {
            div()
                .min_w_0()
                .truncate()
                .text_size(look.length(token::TEXT_2XS))
                .text_color(look.color(if code { token::FG_DEFAULT } else { token::FG_SUBTLE }))
                .when(code, |line| line.font_family(mono(look)))
                .child(SharedString::from(words))
        };
        let said = format!("{}, {}", call_line(recipe), every_words(recipe.every_secs()));
        labelled(
            div()
                .id(SharedString::from(format!("{slug}-proposed")))
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_1))
                .p(look.length(token::SPACE_3))
                .child(line(call_line(recipe), true))
                .child(line(recipe.map.clone(), true))
                .child(line(every_words(recipe.every_secs()), false)),
            Role::Group,
            said,
        )
        .into_any_element()
    }

    /// The bar over a board drawn as a Job proposed it, where the proposal moves blocks he has: whose it is, Approve and Dismiss.
    pub(super) fn moves_bar(&self, proposal: &BoardProposal, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let proposed = model::proposed(proposal);
        let words = format!("{} proposes this layout", proposal.job_title);
        let height = look.length(token::H_CONTROL_SM);
        labelled(
            dashed(
                div()
                    .id("dashboard-proposed-layout")
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .h(look.length(token::H_ROW_ACTION))
                    .px(look.length(token::SPACE_3))
                    .mb(look.length(token::SPACE_3))
                    .rounded(look.length(token::RADIUS_LG)),
                look,
            )
            .child(glyph("layout-dashboard", look.length(token::SPACE_4), look.color(PROPOSED_HUE)))
            .child(div().flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_XS)).child(SharedString::from(words.clone())))
            .child(self.answer_controls("dashboard-proposed-layout", &proposed, true, height, look, cx)),
            Role::Group,
            words,
        )
        .into_any_element()
    }

    /// Show settled, or Hide settled, in the Open decisions block's header, where any is settled.
    pub(super) fn settled_toggle(&self, look: &Look, cx: &mut Context<Self>) -> Option<AnyElement> {
        let any = self.acts.decisions.iter().flat_map(|read| &read.decisions).any(|one| one.outcome.is_some());
        if !any {
            return None;
        }
        let words = if self.acts.show_settled { "Hide settled" } else { "Show settled" };
        let ring = ring_colour(look);
        Some(
            labelled(
                div()
                    .id("decisions-settled")
                    .flex_none()
                    .h(look.length(token::H_BADGE))
                    .px(look.length(token::SPACE_2))
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .rounded(look.length(token::RADIUS_SM))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(gpui::transparent_black())
                    .text_size(look.length(token::TEXT_2XS))
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .text_color(look.color(token::FG_MUTED))
                    .whitespace_nowrap()
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(move |style| style.border_color(ring))
                    .cursor_pointer()
                    .hover(|style| style.bg(look.color(token::BG_HOVER)))
                    .on_mouse_down(MouseButton::Left, |_, window, cx| {
                        cx.stop_propagation();
                        window.prevent_default();
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_settled(cx)))
                    .child(glyph(if self.acts.show_settled { "eye-off" } else { "eye" }, look.length(token::SPACE_3), look.color(token::FG_MUTED)))
                    .child(words),
                Role::Button,
                words,
            )
            .into_any_element(),
        )
    }

    /// The field his outcome is typed in, under the decision `key` names, with Settle and Cancel. Enter settles, Esc leaves.
    pub(super) fn settle_row(&self, key: &str, question: &str, look: &Look, cx: &mut Context<Self>) -> Option<AnyElement> {
        let settling = self.acts.settling.as_ref().filter(|one| format!("decision-{}", one.id) == key)?;
        let typed = self.settle_typed(cx);
        let height = look.length(token::H_CONTROL_SM);
        let ring = ring_colour(look);
        let text_button = |id: &'static str, word: &'static str, name: String, primary: bool, live: bool| {
            let (ground, edge, ink) = if primary { (look.color(token::ACCENT), look.color(token::ACCENT), look.color(token::TEXT_ON_ACCENT)) } else { (gpui::transparent_black(), look.color(token::BORDER_DEFAULT), look.color(token::FG_MUTED)) };
            let button = div()
                .id(id)
                .flex_none()
                .h(height)
                .px(look.length(token::SPACE_2))
                .flex()
                .items_center()
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(edge)
                .bg(ground)
                .text_size(look.length(token::TEXT_2XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .text_color(ink)
                .when(!live, |button| button.opacity(0.5))
                .focusable()
                .tab_stop(live)
                .focus_visible(move |style| style.border_color(ring))
                .child(word);
            (button, name)
        };
        let (settle, settle_name) = text_button("decision-settle-send", "Settle", format!("Settle {question}"), true, typed);
        let settle = if typed { settle.cursor_pointer().on_click(cx.listener(|this, _, window, cx| this.send_settle(window, cx))) } else { settle };
        let (cancel, cancel_name) = text_button("decision-settle-cancel", "Cancel", "Cancel".to_string(), false, true);
        let cancel = cancel.cursor_pointer().hover(|style| style.bg(look.color(token::BG_HOVER))).on_click(cx.listener(|this, _, window, cx| this.cancel_settle(window, cx)));
        let field = labelled(
            div()
                .id(SharedString::from(format!("{key}-outcome")))
                .flex_1()
                .min_w_0()
                .h(height)
                .px(look.length(token::SPACE_2))
                .flex()
                .items_center()
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_STRONG))
                .bg(look.color(token::BG_SUNKEN))
                .child(div().flex_1().min_w_0().key_context(crate::keymap::TEXT_BOX).text_size(look.length(token::TEXT_XS)).child(Input::new(&settling.input).appearance(false))),
            Role::TextInput,
            format!("Outcome of {question}"),
        );
        Some(
            div()
                .id(SharedString::from(format!("{key}-settle")))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .pl(look.length(token::SPACE_6) + look.length(token::SPACE_2))
                .pr(look.length(token::SPACE_1))
                .py(look.length(token::SPACE_1))
                .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        this.cancel_settle(window, cx);
                        cx.stop_propagation();
                    }
                }))
                .child(field)
                .child(labelled(settle, Role::Button, settle_name))
                .child(labelled(cancel, Role::Button, cancel_name))
                .into_any_element(),
        )
    }
}
