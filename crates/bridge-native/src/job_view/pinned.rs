//! What the thread pins at its foot: Stop (A1.10), the "In the background" section of what runs past the line (A4.3),
//! the card of what the Job waits on that is not the person, the card of the items it waits on that another holds, the card of
//! what he sent that waits for the Job's Mac, the card of a wait for a worktree slot, and the card of a move to his
//! other Mac.

use gpui::{div, prelude::*, AnimationExt, AnyElement, Context, Role, SharedString};
use ipc::{RunningKind, ThreadItem, ToolSubagent, ToolSubagentState};

use super::rows::{elapsed_words, mono, tip};
use super::head::STOP_RUNNING;
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look};

/// The subagents the thread says are running: what the background section lists, and what Now lists.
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
    /// The last card that stands in sight, what the Job waits on or what waits for its Mac, held in sight at the thread's foot while the rows scroll under it
    /// (`position: sticky; bottom: space-2`): where it stands in the thread it is drawn there, and while that
    /// place is below what is on screen it stands at the foot of the view instead.
    pub(super) fn render_subagents_pin(&self, id: &SharedString, cx: &Context<Self>) -> Option<AnyElement> {
        let page = self.pages.get(id)?;
        let at = page.extras.iter().rposition(|extra| matches!(extra, super::Extra::Waiting | super::Extra::WaitsFor | super::Extra::ClaimWaits | super::Extra::SlotWait | super::Extra::Moving))?;
        let item_ix = page.entry(page.items + at);
        let viewport = page.list.viewport_bounds();
        let seen = page.list.bounds_for_item(item_ix).is_some_and(|bounds| bounds.bottom() <= viewport.bottom());
        if seen {
            return None;
        }
        let look = cx.look();
        let card = match page.extras[at] {
            super::Extra::Waiting => self.waiting_card(id, look, cx)?,
            super::Extra::WaitsFor => self.waits_for_card(id, look, cx)?,
            super::Extra::ClaimWaits => self.claim_waits_card(id, look, cx)?,
            super::Extra::Moving => self.moving_card(id, look, cx)?,
            super::Extra::SlotWait => self.slot_wait_card(id, look, cx)?,
            _ => return None,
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

    /// What stands at the foot of the view over the rows: the chip to what waits below, over the card that waits.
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

    /// What runs past the line: the record's `running` first, then the subagents the thread says are running, each id once.
    pub(super) fn behind(&self, id: &str, cx: &gpui::App) -> Vec<Behind> {
        let thread = self.thread(id, cx).map(|held| running_subagents(&held.items)).unwrap_or_default();
        let record = self.record(id, cx).map(|job| job.running.as_slice()).unwrap_or_default();
        let mut seen: Vec<Behind> = Vec::new();
        let listed = record
            .iter()
            .map(|work| Behind { id: work.id.clone(), what: work.what.clone(), since: work.since.as_str().to_string(), kind: work.kind, opens: None })
            .chain(thread.iter().map(|one| Behind { id: one.id.clone(), what: one.task.clone(), since: one.since.as_str().to_string(), kind: RunningKind::Subagent, opens: None }));
        for one in listed {
            if !seen.iter().any(|kept| kept.id == one.id) {
                seen.push(one);
            }
        }
        // A subagent's name opens its thread where the thread holds it.
        for one in seen.iter_mut().filter(|one| one.kind == RunningKind::Subagent) {
            one.opens = self.thread(id, cx).and_then(|held| {
                held.items.iter().find_map(|item| match item {
                    ThreadItem::Subagent { subagent, .. } if subagent.id == one.id => Some(subagent.clone()),
                    _ => None,
                })
            });
        }
        seen
    }

    /// "In the background": a hairline over a small label and a row for each subagent or command running past the line, each with
    /// its kind, its name, how long it has run and a Stop that ends that one and never the turn. The live card holds it, the
    /// working pill holds it, or a card of its own does (`Extra::Background`). `None` where nothing runs.
    pub(super) fn background_section(&self, id: &str, hairline: bool, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let behind = self.behind(id, cx);
        if behind.is_empty() {
            return None;
        }
        let off = self.off_to(id, STOP_RUNNING, cx);
        let ink = look.color(if off.is_some() { token::FG_SUBTLE } else { token::STATUS_COMPLETED_FAILED });
        let rows = behind.into_iter().map(|one| {
            let key = one.id.clone();
            let stop = labelled(
                div()
                    .id(SharedString::from(format!("background-stop:{key}")))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .h(look.length(token::H_CONTROL_SM))
                    .px(look.length(token::SPACE_2))
                    .rounded(look.length(token::RADIUS_SM))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(ink)
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .text_color(ink)
                    .when(off.is_none(), |button| button.cursor_pointer().hover(|style| style.bg(look.color(token::STATUS_COMPLETED_FAILED_BG))))
                    .when_some(off.clone(), |button, off| button.tooltip(tip(off)))
                    // Filled, as the turn's Stop is, so it never reads as an empty checkbox.
                    .child(div().flex_none().size(look.length(token::SPACE_1) * 1.5).bg(ink))
                    .child("Stop")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.stop_running(key.clone(), window, cx);
                    })),
                Role::Button,
                format!("Stop {}", one.what),
            );
            let name = div().flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT));
            let name = match one.opens {
                Some(subagent) => labelled(
                    name.id(SharedString::from(format!("background-name:{}", one.id))).cursor_pointer().hover(|style| style.underline()).child(one.what.clone()).on_click(cx.listener(move |this, _, window, cx| this.read_subagent(subagent.clone(), window, cx))),
                    Role::Button,
                    format!("Subagent {}", one.what),
                )
                .into_any_element(),
                None => name.child(one.what.clone()).into_any_element(),
            };
            let (since, job) = (one.since.clone(), id.to_string());
            let time = div().flex_none().font_family(mono(look)).text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_SUBTLE)).with_animation(
                SharedString::from(format!("background-count:{}", one.id)),
                crate::parts::ring::count_animation(),
                move |time, _| time.child(elapsed_words(&since, &super::runs::running_now(&job).to_rfc3339()).unwrap_or_default()),
            );
            div()
                .id(SharedString::from(format!("background-row:{}", one.id)))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .min_w_0()
                .min_h(look.length(token::H_CONTROL))
                .child(
                    div()
                        .flex_none()
                        .px(look.length(token::SPACE_2))
                        .rounded(look.length(token::RADIUS_SM))
                        .bg(look.color(token::ACCENT_MUTED))
                        .text_color(look.color(token::ACCENT))
                        .text_size(look.length(token::TEXT_XS))
                        .line_height(look.length(token::LEADING_XS))
                        .child(match one.kind {
                            RunningKind::Subagent => "subagent",
                            RunningKind::BackgroundTask => "command",
                        }),
                )
                .child(name)
                .child(time)
                .child(stop)
        });
        Some(
            labelled(
                div()
                    .id("background")
                    .flex()
                    .flex_col()
                    .gap(look.length(token::SPACE_2) + look.length(token::SPACE_1) * 0.5)
                    .min_w_0()
                    .font_family(look.font_stack(token::FONT_SANS).into_iter().next().unwrap_or_default())
                    .when(hairline, |section| section.pt(look.length(token::SPACE_2)).border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
                    .child(div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_MUTED)).child("In the background"))
                    .child(div().flex().flex_col().gap(look.length(token::SPACE_2)).min_w_0().children(rows)),
                Role::Region,
                "In the background",
            )
            .into_any_element(),
        )
    }

    /// A card of its own for what runs past a turn that has ended: the section alone.
    pub(super) fn background_card(&self, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let id = self.shown.clone()?;
        let section = self.background_section(&id, false, look, cx)?;
        Some(
            div()
                .w_full()
                .flex()
                .flex_col()
                .px(look.length(token::SPACE_3) + look.length(token::SPACE_1) * 0.5)
                .py(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_LG) + look.length(token::SPACE_1))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .bg(look.color(token::BG_SUNKEN))
                .child(section)
                .into_any_element(),
        )
    }
}

/// One subagent or command running past the line, as its row says it.
pub(super) struct Behind {
    pub(super) id: String,
    pub(super) what: String,
    pub(super) since: String,
    pub(super) kind: RunningKind,
    /// The subagent the thread holds for it, which its name opens.
    pub(super) opens: Option<ToolSubagent>,
}
