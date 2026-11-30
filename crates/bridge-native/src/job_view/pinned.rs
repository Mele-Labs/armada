//! What the thread pins at its foot: Stop (A1.10), the card of the subagents running now (A4.3), the card of
//! what the Job waits on that is not the person, the card of the items it waits on that another holds, the card of
//! what he sent that waits for the Job's Mac, the card of a wait for a worktree slot, and the card of a move to his
//! other Mac.

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, Role, SharedString};
use ipc::{RunningKind, RunningWork, ThreadItem, ToolSubagent, ToolSubagentState};

use super::rows::{elapsed_words, glyph, mono, tip, Size};
use super::{JobView, Page};
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look};

/// The subagents the thread says are running: what the card at its foot counts, and what Now lists.
pub(super) fn running_subagents(items: &[ThreadItem]) -> Vec<&ToolSubagent> {
    items
        .iter()
        .filter_map(|item| match item {
            ThreadItem::Subagent { subagent, .. } if subagent.state == ToolSubagentState::Running => Some(subagent),
            _ => None,
        })
        .collect()
}

impl JobView {
    /// The last card that stands in sight, the subagents running, what the Job waits on or what waits for its Mac, held in sight at the thread's foot while the rows scroll under it
    /// (`position: sticky; bottom: space-2`): where it stands in the thread it is drawn there, and while that
    /// place is below what is on screen it stands at the foot of the view instead.
    pub(super) fn render_subagents_pin(&self, id: &SharedString, cx: &Context<Self>) -> Option<AnyElement> {
        let page = self.pages.get(id)?;
        let at = page.extras.iter().rposition(|extra| matches!(extra, super::Extra::Subagents | super::Extra::Waiting | super::Extra::WaitsFor | super::Extra::ClaimWaits | super::Extra::SlotWait | super::Extra::Moving))?;
        let item_ix = page.entry(page.items + at);
        let viewport = page.list.viewport_bounds();
        let seen = page.list.bounds_for_item(item_ix).is_some_and(|bounds| bounds.bottom() <= viewport.bottom());
        if seen {
            return None;
        }
        let held = self.thread(id, cx)?;
        let look = cx.look();
        let card = match page.extras[at] {
            super::Extra::Waiting => self.waiting_card(id, look, cx)?,
            super::Extra::WaitsFor => self.waits_for_card(id, look, cx)?,
            super::Extra::ClaimWaits => self.claim_waits_card(id, look, cx)?,
            super::Extra::Moving => self.moving_card(id, look, cx)?,
            super::Extra::SlotWait => self.slot_wait_card(id, look, cx)?,
            _ => self.subagents_card(item_ix, &held.items, page, look, cx)?,
        };
        Some(
            div()
                .w_full()
                .px(look.length(token::SPACE_4) + super::bleed(look))
                .flex()
                .justify_center()
                .child(div().w_full().min_w_0().max_w(self.column(look)).child(card))
                .into_any_element(),
        )
    }

    /// What stands at the foot of the view over the rows: the chip to what waits below, over the subagents card.
    pub(super) fn render_foot(&self, id: &SharedString, cx: &Context<Self>) -> Option<AnyElement> {
        let (chip, pin) = (self.render_callchip(id, cx), self.render_subagents_pin(id, cx));
        if chip.is_none() && pin.is_none() {
            return None;
        }
        let look = cx.look();
        Some(div().absolute().bottom(look.length(token::SPACE_2)).left_0().right_0().flex().flex_col().gap(look.length(token::SPACE_2)).children(chip).children(pin).into_any_element())
    }

    /// Stop: ends what the agent is doing. The Job stays live and its next message resumes it.
    pub(super) fn stop_button(&self, look: &Look, cx: &Context<Self>) -> AnyElement {
        let off = self.off_shown_to("/sessions/stop", cx);
        let ink = look.color(if off.is_some() { token::FG_SUBTLE } else { token::STATUS_COMPLETED_FAILED });
        labelled(
            div()
                .id("stop")
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .gap(look.length(token::SPACE_1))
                .h(look.length(token::H_CONTROL_SM))
                .px(look.length(token::SPACE_2))
                .rounded(look.length(token::H_CONTROL_SM) / 2.)
                .text_size(look.length(token::TEXT_XS))
                .text_color(ink)
                .when(off.is_none(), |button| {
                    button
                        .bg(look.color(token::STATUS_COMPLETED_FAILED_BG))
                        .cursor_pointer()
                        .hover(|style| style.bg(look.color(token::STATUS_COMPLETED_FAILED).opacity(0.24)))
                })
                .when_some(off.clone(), |button, off| button.tooltip(tip(off)))
                // A filled square and its word, so it never reads as an empty checkbox.
                .child(div().flex_none().size(look.length(token::SPACE_2)).rounded(look.length(token::RADIUS_SM) * 0.5).bg(ink))
                .child("Stop")
                // The head's Stop, so both answer at once and a refusal is put back in one place.
                .on_click(cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.head_act("stop", window, cx);
                })),
            Role::Button,
            "Stop",
        )
        .into_any_element()
    }

    /// The background tasks Fleet lists in the record's `running`, each with its place there.
    pub(super) fn background_tasks<'a>(&self, id: &str, cx: &'a gpui::App) -> impl Iterator<Item = (usize, &'a RunningWork)> {
        self.record(id, cx).into_iter().flat_map(|job| job.running.iter().enumerate().filter(|(_, one)| one.kind == RunningKind::BackgroundTask))
    }

    /// One background task in the running card, drawn as a subagent row is: the running ring, what it is, its kind and how long it has run.
    fn background_line(&self, id: &str, at: usize, work: &RunningWork, look: &Look) -> AnyElement {
        let since = elapsed_words(work.since.as_str(), &super::runs::running_now(id).to_rfc3339());
        let said = SharedString::from(format!("Background task {}", work.what));
        labelled(
            div()
                .id(SharedString::from(format!("background-live:{at}")))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_2))
                .py(look.length(token::SPACE_1))
                .rounded(look.length(token::RADIUS_SM))
                .text_size(look.length(token::TEXT_SM))
                .text_color(look.color(token::FG_DEFAULT))
                .child(div().flex_1().min_w_0().truncate().child(SharedString::from(work.what.clone())))
                .child(div().flex_none().text_color(look.color(token::FG_MUTED)).child("shell"))
                .children(since.map(|since| div().flex_none().font_family(mono(look)).text_color(look.color(token::FG_SUBTLE)).child(since))),
            Role::Status,
            said,
        )
        .into_any_element()
    }

    /// The subagents and background tasks running now: a card at the foot with what runs, and the list behind a press.
    pub(super) fn subagents_card(&self, ix: usize, items: &[ThreadItem], page: &Page, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let running = running_subagents(items);
        let id = self.shown.clone().unwrap_or_default();
        let background: Vec<(usize, &RunningWork)> = self.background_tasks(&id, cx).collect();
        if running.is_empty() && background.is_empty() {
            return None;
        }
        let open = self.open_in_card("subagents");
        let count = match running.len() {
            0 => "Running in the background".to_string(),
            1 => "1 subagent running".to_string(),
            many => format!("{many} subagents running"),
        };
        let toggle = labelled(
            div()
                .id("subagents-toggle")
                .flex_1()
                .min_w_0()
                .h(look.length(token::H_CONTROL))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_3))
                .cursor_pointer()
                .rounded(look.length(token::RADIUS_MD))
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .text_size(look.length(token::TEXT_SM))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .text_color(look.color(token::FG_DEFAULT))
                .child(SharedString::from(count.clone()))
                .child(glyph(look, if open { "chevron-down" } else { "chevron-up" }, Size::Large, look.color(token::FG_MUTED)))
                .on_click(cx.listener(move |this, _, _, cx| this.flip_in_card(ix, "subagents", cx))),
            Role::Button,
            count,
        );
        let head = div().flex().items_center().gap(look.length(token::SPACE_1)).pr(look.length(token::SPACE_1)).child(toggle).child(self.stop_button(look, cx));
        let rows = open.then(|| {
            div()
                .flex()
                .flex_col()
                .border_t(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .p(look.length(token::SPACE_1))
                .children(running.iter().map(|subagent| self.subagent_line(&format!("subagent-live:{}", subagent.id), subagent, format!("Subagent {}", subagent.task), look, cx)))
                .children(background.iter().map(|(at, work)| self.background_line(&id, *at, work, look)))
        });
        let _ = page;
        Some(
            labelled(
                div()
                    .id("subagents")
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .rounded(look.length(token::RADIUS_MD))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(look.color(token::BORDER_SUBTLE))
                    .bg(look.color(token::BG_RAISED))
                    .shadow(look.shadows(token::SHADOW_OVERLAY))
                    .relative()
                    .child(crate::parts::ring::ring_overlay(look, "subagents-ring", look.length(token::RADIUS_MD), look.color(token::STATUS_RUNNING)))
                    .child(head)
                    .children(rows),
                Role::Region,
                "Running now",
            )
            .into_any_element(),
        )
    }
}
