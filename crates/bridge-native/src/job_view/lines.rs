//! The rows that are one line or one bar: slots, commands, started and waiting Jobs, a change of a
//! value (`job-view.md`, A7). `records.rs` holds the rows that carry a body.

use std::rc::Rc;

use chrono::{DateTime, Local};
use gpui::{div, prelude::*, AnyElement, Context, FontWeight, Role, SharedString};
use ipc::{Instant, LinkedEvent, SessionRow, SessionVoice, ThreadItem, WaiterEvent};

use super::menus::teach_entries;
use super::rows::{eyebrow, glyph, mono, tip, Size};
use super::{JobView, Page};
use crate::labels::labelled;
use crate::look::{token, Look};

/// How long the agent reasoned, in whole seconds from the item before (at least one, as Electron's
/// `secondsSince`), and whether the row opens: it comes just before a question while the agent has
/// written nothing to the person since their message (`openedBeforeBareQuestions`).
/// Words, then the stamp. When both do not fit on the one line the stamp drops under the words, so the words keep the room
/// and a long stamp (Date and Seconds on) never cuts them to a few letters.
fn then_stamp(words: impl IntoElement, stamp: AnyElement, look: &Look) -> gpui::Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(look.length(token::SPACE_2))
        .child(div().flex_grow(1.).flex_shrink(1.).min_w_0().max_w_full().child(words))
        .child(div().flex_none().ml_auto().child(stamp))
}

/// How long a thought took, in whole seconds and at least one: from the row before it to its own time.
pub(super) fn seconds_from(before: Option<&Instant>, at: &Instant) -> u64 {
    let parsed = |at: &Instant| DateTime::parse_from_rfc3339(at.as_str()).ok();
    before.and_then(parsed).zip(parsed(at)).map(|(before, at)| (((at - before).num_milliseconds() as f64) / 1000.).round().max(1.) as u64).unwrap_or(1)
}

pub(super) fn reasoning_reading(items: &[ThreadItem], ix: usize) -> (u64, bool) {
    let seconds = match items.get(ix).and_then(last_at) {
        Some(at) => seconds_from(ix.checked_sub(1).and_then(|before| items.get(before)).and_then(last_at), at),
        None => 1,
    };
    let mut owed = false;
    for item in &items[..ix] {
        let said: Vec<&SessionRow> = match item {
            ThreadItem::Row { row } => vec![row],
            ThreadItem::FleetTurn { rows, .. } => rows.iter().collect(),
            _ => Vec::new(),
        };
        for row in said {
            match row {
                SessionRow::Message { from: SessionVoice::You, .. } => owed = true,
                SessionRow::Message { from: SessionVoice::Agent, .. } => owed = false,
                _ => {}
            }
        }
    }
    let asks = match items.get(ix + 1) {
        Some(ThreadItem::Calls { rows, .. }) => matches!(rows.first(), Some(SessionRow::Tool { text, .. }) if text.starts_with("AskUserQuestion")),
        _ => false,
    };
    (seconds, owed && asks)
}

/// When an item's last row was written; a card's time is not read.
fn last_at(item: &ThreadItem) -> Option<&Instant> {
    match item {
        ThreadItem::Row { row } => Some(row.at()),
        ThreadItem::Calls { rows, .. } | ThreadItem::Checks { rows, .. } => rows.last().map(SessionRow::at),
        ThreadItem::FleetTurn { notice, rows, .. } => Some(rows.last().unwrap_or(notice).at()),
        ThreadItem::Subagent { at, .. } => Some(at),
        _ => None,
    }
}

impl JobView {
    /// A turn's reasoning: folded as how long it took (`SessionThread.tsx`), open on its words before
    /// a question asked with nothing written to the person.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn reasoning(&self, ix: usize, id: &str, text: &str, seconds: u64, open: bool, page: &Page, look: &Look, cx: &Context<Self>) -> AnyElement {
        let key = format!("reasoning:{id}");
        let shown = open != page.opened.contains(&key);
        let said = format!("Thought for {seconds}s");
        let head = vec![
            glyph(look, if shown { "chevron-down" } else { "chevron-right" }, Size::Small, look.color(token::FG_MUTED)).into_any_element(),
            div().child(said.clone()).into_any_element(),
        ];
        let body = self.prose_in(key.clone(), text, token::FG_MUTED, look, cx);
        self.fold_from(ix, key, said, head, Some(body), open, page, look, cx)
    }

    /// A row Fleet serves as it came (`ThreadItem::Row`), by its kind. `None` is a row no screen draws.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn row(
        &self,
        ix: usize,
        row: &SessionRow,
        page: &Page,
        look: &Look,
        now: DateTime<Local>,
        window: &mut gpui::Window,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        match row {
            SessionRow::Message { .. } => self.message(ix, row, page, look, now, window, cx),
            SessionRow::Ran { .. }
            | SessionRow::Requested { .. }
            | SessionRow::Saved { .. }
            | SessionRow::Retro { .. }
            | SessionRow::Sent { .. }
            | SessionRow::PlanChanges { .. }
            | SessionRow::Disputed { .. }
            | SessionRow::Draft { .. }
            | SessionRow::WindowAsk { .. }
            | SessionRow::Ask { .. } => Some(self.body_row(ix, row, page, look, now, cx)),
            SessionRow::Handoff { .. } => super::handoff::Card::of(row).map(|card| self.handoff_card(&card, super::handoff::Place::Thread(ix), page, look, cx)),
            SessionRow::PrChecks { id, number, head, state, tools, .. } => Some(self.pr_checks(id, *number, head, *state, tools, page, look, cx)),
            // How the work lands, where Fleet said so for the person: a line with a link to the setting.
            SessionRow::Delivery { id, said: Some(said), .. } => Some(self.delivery_line(id, said, page, look, cx)),
            // A browser the Job reached for outside Bridge: a line that opens the Job browser and tells the Job to use it.
            SessionRow::BrowserReminder { id, tool, address, .. } => Some(self.browser_reminder(ix, id, tool, address.as_deref(), page, look, cx)),
            // Never drawn in the thread: the plan's card is its own item, and the other has no screen.
            SessionRow::Plan { .. } | SessionRow::Delivery { .. } => None,
            _ => self.line(ix, row, page, look, now, cx),
        }
    }

    fn line(&self, ix: usize, row: &SessionRow, page: &Page, look: &Look, now: DateTime<Local>, cx: &Context<Self>) -> Option<AnyElement> {
        Some(match row {
            SessionRow::Tool { id, text, .. } => div()
                .id(SharedString::from(format!("command:{id}")))
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_SM))
                .text_color(look.color(token::FG_MUTED))
                .child(text.clone())
                .into_any_element(),
            SessionRow::Command { id, at, text } => {
                let spot = self.spot(page, &format!("command:{id}"), cx);
                let command = div()
                    .id(SharedString::from(format!("command:{id}")))
                    .track_focus(&spot.focus)
                    .focus_visible(|style| style.bg(look.color(token::BG_HOVER)))
                    .rounded(look.length(token::RADIUS_SM))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_SM))
                    .text_color(look.color(token::FG_MUTED))
                    .child(text.clone());
                let command = self.menu_on(command, &spot, "Command", spot.focus.clone(), Rc::new(teach_entries), self.teach_pick("command", text.clone(), Some(at.clone())), cx);
                labelled(command, Role::ListItem, text.clone()).into_any_element()
            }
            SessionRow::Compaction { id, text, .. } => {
                let head = vec![
                    glyph(look, "layers", Size::Small, look.color(token::FG_MUTED)).into_any_element(),
                    div().child("Conversation compacted").into_any_element(),
                ];
                let body = self.prose_in(format!("compaction:{id}"), text, token::FG_MUTED, look, cx);
                self.fold(ix, format!("compaction:{id}"), "Conversation compacted".into(), head, Some(body), page, look, cx)
            }
            SessionRow::Lease { id, at, slot, branch } | SessionRow::Release { id, at, slot, branch } => {
                let leased = matches!(row, SessionRow::Lease { .. });
                let held = look.color(token::SLOT_HELD);
                let said = format!("{} slot {slot}", if leased { "Leased" } else { "Released" });
                labelled(
                    div()
                        .id(SharedString::from(format!("lease:{id}")))
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_3))
                        .w_full()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(look.length(token::SPACE_2))
                                .min_w_0()
                                .px(look.length(token::SPACE_3))
                                .py(look.length(token::SPACE_1))
                                .rounded(look.length(token::RADIUS_LG))
                                .bg(held.opacity(0.1))
                                .text_size(look.length(token::TEXT_XS))
                                .line_height(look.length(token::LEADING_SM))
                                .text_color(look.color(token::FG_MUTED))
                                .child(glyph(look, "key-round", Size::Large, held))
                                .child(div().flex_none().font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(held).child(said))
                                .child(
                                    div()
                                        .min_w_0()
                                        .flex()
                                        .items_center()
                                        .gap(look.length(token::SPACE_1))
                                        .truncate()
                                        .text_color(look.color(token::FG_SUBTLE))
                                        .child(glyph(look, "git-branch", Size::Small, look.color(token::FG_SUBTLE)))
                                        .child(branch.clone()),
                                ),
                        )
                        .child(self.stamp(at, look, now, false, cx)),
                    Role::Region,
                    if leased { "Slot leased" } else { "Slot released" },
                )
                .into_any_element()
            }
            // Fleet started the process again after it ended in a turn, or stopped doing so: one quiet pill.
            SessionRow::Restart { id, at, stopped_after } => {
                let (icon, hue, said) = match stopped_after {
                    None => ("rotate-cw", look.color(token::FG_MUTED), "Process restarted".to_string()),
                    Some(times) => ("square", look.color(token::STATUS_ESCALATED), format!("Process stopped after {times} restarts")),
                };
                labelled(
                    div()
                        .id(SharedString::from(format!("restart:{id}")))
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_3))
                        .w_full()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(look.length(token::SPACE_2))
                                .px(look.length(token::SPACE_3))
                                .py(look.length(token::SPACE_1))
                                .rounded(look.length(token::RADIUS_LG))
                                .bg(hue.opacity(0.1))
                                .text_size(look.length(token::TEXT_XS))
                                .line_height(look.length(token::LEADING_SM))
                                .text_color(look.color(token::FG_MUTED))
                                .child(glyph(look, icon, Size::Large, hue))
                                .child(div().flex_none().font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(hue).child(said.clone())),
                        )
                        .child(self.stamp(at, look, now, false, cx)),
                    Role::Region,
                    said,
                )
                .into_any_element()
            }
            SessionRow::Window { id, title, url, .. } => self.window_row(id, title, url, look, cx),
            SessionRow::Started { id, at, session, fork } => {
                let ink = look.color(token::FG_INVERSE);
                let bar = Self::padded(look, div())
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_3))
                    .w_full()
                    .bg(look.color(token::FG_DEFAULT))
                    .text_color(ink)
                    .child(glyph(look, if *fork { "git-fork" } else { "corner-up-right" }, Size::Large, ink))
                    .child(eyebrow(look, if *fork { "Forked" } else { "Started" }))
                    .child(then_stamp(
                        div().truncate().text_size(look.length(token::TEXT_SM)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).child(session.title.clone()),
                        self.stamp(at, look, now, true, cx),
                        look,
                    ))
                    .child(glyph(look, "chevron-right", Size::Large, ink));
                self.opens(session.id.as_str(), format!("started:{id}"), session.title.clone(), cx, bar)
            }
            SessionRow::Linked { id, at, session, event, replaces } => {
                if replaces.is_some() {
                    return None;
                }
                let (said, icon, ink) = match event {
                    LinkedEvent::Needs => ("Needs you", "eye", token::STATUS_AWAITING_REVIEW),
                    LinkedEvent::Done => ("Done", "power", token::STEP_ADVANCED),
                    LinkedEvent::Merged => ("Merged", "git-merge", token::STEP_ADVANCED),
                    LinkedEvent::Started => ("Started", "circle-dot", token::FG_MUTED),
                };
                let edge = if *event == LinkedEvent::Needs { token::STATUS_AWAITING_REVIEW } else { token::BORDER_SUBTLE };
                let bar = Self::padded(look, div())
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_3))
                    .w_full()
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(look.color(edge))
                    .bg(look.color(token::BG_SUNKEN))
                    .font_family(mono(look))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .text_color(look.color(token::FG_DEFAULT))
                    .child(
                        div()
                            .id(SharedString::from(format!("linked-mark:{id}")))
                            .child(glyph(look, "link", Size::Small, look.color(token::FG_MUTED)))
                            .tooltip(tip("Linked Job")),
                    )
                    .child(then_stamp(
                        div()
                            .flex()
                            .items_center()
                            .gap(look.length(token::SPACE_2))
                            .child(div().min_w_0().truncate().font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).child(session.title.clone()))
                            .child(
                                div()
                                    .id(SharedString::from(format!("linked-event:{id}")))
                                    .flex_none()
                                    .child(glyph(look, icon, Size::Small, look.color(ink)))
                                    .tooltip(tip(said)),
                            ),
                        self.stamp(at, look, now, true, cx),
                        look,
                    ))
                    .child(glyph(look, "chevron-right", Size::Small, look.color(token::FG_MUTED)));
                self.opens(session.id.as_str(), format!("linked:{id}"), format!("{}, {said}", session.title), cx, bar)
            }
            SessionRow::Waiter { id, at, session, event, side, says, from, to, by } => {
                let waiting = *side == ipc::WaiterSide::Waiting;
                let said = match (event, waiting) {
                    (WaiterEvent::Waits, false) => "Waits on you",
                    (WaiterEvent::Waits, true) => "Waits on",
                    (WaiterEvent::Changed, _) if matches!(by, Some(ipc::WaitBy::You)) => "You changed it",
                    (WaiterEvent::Changed, _) => "Condition changed",
                    (WaiterEvent::Started, _) => "Started",
                };
                let ink = look.color(token::FG_INVERSE);
                let bar = Self::padded(look, div())
                    .flex()
                    .flex_col()
                    .gap(look.length(token::SPACE_1))
                    .w_full()
                    .bg(look.color(token::FG_DEFAULT))
                    .text_color(ink)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(look.length(token::SPACE_3))
                            .child(glyph(look, "link", Size::Small, ink))
                            .child(eyebrow(look, said))
                            .child(then_stamp(
                                div().truncate().text_size(look.length(token::TEXT_SM)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).child(session.title.clone()),
                                self.stamp(at, look, now, true, cx),
                                look,
                            ))
                            .child(glyph(look, "chevron-right", Size::Large, ink)),
                    )
                    .children(says.clone().map(|says| {
                        div()
                            .font_family(mono(look))
                            .text_size(look.length(token::TEXT_XS))
                            .line_height(look.length(token::LEADING_XS))
                            .child(says.lines().next().unwrap_or("").to_string())
                    }))
                    .children(from.clone().zip(to.clone()).map(|(from, to)| {
                        div()
                            .flex()
                            .items_center()
                            .gap(look.length(token::SPACE_2))
                            .font_family(mono(look))
                            .text_size(look.length(token::TEXT_XS))
                            .child(from)
                            .child(glyph(look, "arrow-right", Size::Small, ink))
                            .child(to)
                    }));
                self.opens(session.id.as_str(), format!("waiter:{id}"), format!("{}, {}", session.title, said.to_lowercase()), cx, bar)
            }
            SessionRow::Check { id, name, state, target, .. } => self.plain(
                format!("check:{id}"),
                format!("Check {name}"),
                look,
                vec![
                    self.check_mark(*state, look),
                    div().child(name.clone()).into_any_element(),
                    div().text_color(look.color(token::FG_SUBTLE)).child(target.clone().unwrap_or_default()).into_any_element(),
                ],
            ),
            _ => return None,
        })
    }

    /// The person changed a value of the Job: a bar in the `you` colour (A7.16).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn change(
        &self,
        id: &str,
        at: &ipc::Instant,
        what: ipc::ChangedValue,
        from: &str,
        to: &str,
        look: &Look,
        now: DateTime<Local>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let word = match what {
            ipc::ChangedValue::Workflow => "Workflow",
            ipc::ChangedValue::Model => "Model",
            ipc::ChangedValue::Effort => "Effort",
        };
        let ink = look.color(token::FG_INVERSE);
        labelled(
            Self::padded(look, div())
                .id(SharedString::from(format!("change:{id}")))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_3))
                .bg(look.color(token::YOU))
                .text_color(ink)
                .child(eyebrow(look, word))
                .child(then_stamp(
                    div()
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_2))
                        .font_family(mono(look))
                        .text_size(look.length(token::TEXT_2XS))
                        .child(from.to_string())
                        .child(glyph(look, "arrow-right", Size::Small, ink))
                        .child(to.to_string()),
                    self.stamp(at, look, now, true, cx),
                    look,
                )),
            Role::Region,
            format!("{word} changed"),
        )
        .into_any_element()
    }

    /// The Job's agent never started (A7.2): a red rail and chip, the cause beside it, and its log when there is one.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn not_started(
        &self,
        ix: usize,
        id: &str,
        at: &ipc::Instant,
        cause: &str,
        log: &[String],
        page: &Page,
        look: &Look,
        now: DateTime<Local>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let red = look.color(token::STATUS_COMPLETED_FAILED);
        let head = vec![
            glyph(look, "x", Size::Mark, red).into_any_element(),
            super::records::chip(look, token::STATUS_COMPLETED_FAILED, "Did not start").into_any_element(),
            then_stamp(div().truncate().text_color(look.color(token::FG_DEFAULT)).child(cause.to_string()), self.stamp(at, look, now, true, cx), look).into_any_element(),
        ];
        let body = (!log.is_empty()).then(|| self.log(&log.join("\n"), look).into_any_element());
        let frame = div()
            .flex()
            .rounded(look.length(token::RADIUS_SM))
            .overflow_hidden()
            .bg(red.opacity(0.07))
            .child(div().flex_none().w(gpui::px(3.)).bg(red))
            .child(div().flex_1().min_w_0().pl(look.length(token::SPACE_3)).pr(look.length(token::SPACE_2)).py(look.length(token::SPACE_1)).child(self.fold(ix, format!("start-failed:{id}"), "Failed to start".into(), head, body, page, look, cx)));
        labelled(div().id(SharedString::from(format!("not-started:{id}"))).child(frame), Role::Region, "Failed to start")
            .into_any_element()
    }
}
