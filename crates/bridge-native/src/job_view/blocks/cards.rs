//! A Job's card and a pull request's: a glyph tile in the state's hue, the title, a chip with the state's word, then for
//! a Job a thin line of how far along it is, for a pull request its number under the title, and one muted line. Filled from Fleet while Fleet has it, so a press opens it in the
//! app; from the snapshot the Job wrote where not, and then a press opens nothing.

use std::rc::Rc;

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, Role, SharedString};
use ipc::blocks::CardSnapshot;

use super::find::piece;
use super::theme::Shape;
use super::{BlockEvent, BlockPage, CardFacts};
use crate::job_view::rows::{glyph, tip, Size};
use crate::job_view::sketch_card::mixed;
use crate::labels::labelled;
use crate::look::{token, Token};

/// A snapshot's state word read as Fleet's would be: its glyph and hue.
pub(super) fn snapshot_facts(snapshot: &CardSnapshot, pull: bool) -> CardFacts {
    let word = snapshot.state.clone().unwrap_or_default();
    let (glyph, hue): (&'static str, Token) = match word.to_ascii_lowercase().as_str() {
        "merged" => ("git-merge", token::STEP_ADVANCED),
        "done" | "passed" | "green" | "approved" => ("circle-check", token::STATUS_COMPLETED_SUCCESS),
        "failed" | "failing" | "red" => ("circle-x", token::STATUS_COMPLETED_FAILED),
        "waiting" | "needs you" | "asking" | "ready" => ("eye", token::STATUS_AWAITING_REVIEW),
        "closed" | "stopped" | "ended" => ("square", token::STATUS_NOT_STARTED),
        _ if pull => ("git-pull-request", token::STATUS_RUNNING),
        _ => ("circle-dot", token::STATUS_RUNNING),
    };
    let mut said = word.clone();
    if let Some(first) = said.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    CardFacts { title: snapshot.title.clone(), glyph, word: said.into(), hue, progress: None, line: snapshot.line.clone(), live: false }
}

impl BlockPage {
    pub(super) fn job_card(&self, id: &str, job: &str, snapshot: Option<&CardSnapshot>, shape: &Rc<Shape>, cx: &Context<Self>) -> AnyElement {
        let facts = self.world.jobs.get(job).cloned().or_else(|| snapshot.map(|one| snapshot_facts(one, false)));
        let opens = job.to_string();
        self.card(id, "Job", None, facts, shape, move |cx| cx.emit(BlockEvent::OpenJob(opens.clone())), cx)
    }

    pub(super) fn pull_card(&self, id: &str, number: u64, snapshot: Option<&CardSnapshot>, shape: &Rc<Shape>, cx: &Context<Self>) -> AnyElement {
        let facts = self.world.pulls.get(&number).cloned().or_else(|| snapshot.map(|one| snapshot_facts(one, true)));
        self.card(id, "Pull request", Some(number), facts, shape, move |cx| cx.emit(BlockEvent::OpenPull(number)), cx)
    }

    /// A plugin's card, which Fleet puts the plugin's answer in place of before it serves a document: only a mock draws
    /// one, from its snapshot.
    pub(super) fn plugin_card(&self, id: &str, snapshot: Option<&CardSnapshot>, shape: &Rc<Shape>, cx: &Context<Self>) -> AnyElement {
        self.card(id, "Plugin card", None, snapshot.map(|one| snapshot_facts(one, false)), shape, |_| {}, cx)
    }

    /// A card; `number` is a pull request's, which has no progress to draw.
    #[allow(clippy::too_many_arguments)]
    fn card(&self, id: &str, kind: &'static str, number: Option<u64>, facts: Option<CardFacts>, shape: &Rc<Shape>, open: impl Fn(&mut Context<Self>) + 'static, cx: &Context<Self>) -> AnyElement {
        let look = &shape.look;
        let Some(facts) = facts else {
            return div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(format!("{kind} not found")).into_any_element();
        };
        let ink = look.color(facts.hue);
        let tile = div().flex_none().size(look.length(token::SPACE_6)).rounded_full().flex().items_center().justify_center().bg(mixed(look, facts.hue, 0.22)).child(glyph(look, facts.glyph, Size::Small, ink));
        let chip = (!facts.word.is_empty()).then(|| {
            div()
                .id(SharedString::from(format!("blocks-card-state:{id}")))
                .flex_none()
                .px(look.length(token::SPACE_2))
                .py(look.length(token::BORDER_WIDTH) * 2.)
                .rounded_full()
                .bg(ink.opacity(0.14))
                .text_color(ink)
                .text_size(look.length(token::TEXT_2XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .whitespace_nowrap()
                .tooltip(tip(facts.word.clone()))
                .child(facts.word.clone())
        });
        let track = number.is_none().then(|| div().w_full().h(look.length(token::SPACE_1)).rounded_full().bg(look.color(token::BG_SUNKEN)).overflow_hidden().children(facts.progress.map(|done| div().h_full().w(gpui::relative(done.clamp(0., 1.))).rounded_full().bg(ink))));
        let name = if facts.live { format!("Open {}", facts.title) } else { facts.title.clone() };
        let card = div()
            .id(SharedString::from(format!("blocks-card:{id}")))
            .w_full()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .p(look.length(token::SPACE_4))
            .rounded(shape.corner())
            .bg(look.color(token::BG_RAISED))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .child(tile)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(look.length(token::TEXT_SM))
                                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                                    .text_color(look.color(token::FG_DEFAULT))
                                    .child(self.marked(&piece(id, "ct"), &facts.title, look)),
                            )
                            .children(number.map(|number| div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(format!("#{number}"))))),
                    )
                    .children(chip),
            )
            .children(track)
            .children(facts.line.clone().map(|line| div().truncate().text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_SUBTLE)).child(self.marked(&piece(id, "cl"), &line, look))));
        let card = if facts.live {
            card.cursor_pointer().hover(|style| style.border_color(look.color(token::BORDER_DEFAULT)).bg(look.color(token::BG_HOVER))).tooltip(tip(format!("Open this {} in Armada", kind.to_lowercase()))).on_click(cx.listener(move |_, _, window, cx| {
                // A drag that selected the card's title is no press.
                if !gpui_base::TextSelection::has_selection(window, cx) {
                    open(cx);
                }
            }))
        } else {
            card.tooltip(tip("As the Job wrote it: Fleet does not have it here"))
        };
        labelled(card, if facts.live { Role::Button } else { Role::Group }, name).into_any_element()
    }
}
