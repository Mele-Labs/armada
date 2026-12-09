//! The band over the message box that is not Needs you: the agent came up without some of its tools
//! (`ToolsBand`). It has the Needs you band's shape: a bar in one hue, and a panel that rides up from it.
//! What the Job waits on that is not the person is a card at the thread's end in place of Classic's
//! `WaitingBand`; the done card there waits until nothing waits on the person (`goal_card`).

use gpui::{div, prelude::*, AnyElement, App, Context, FontWeight, KeyDownEvent, Role, SharedString, Window};
use ipc::{
    ActOnSessionMcp, DismissWait, HeldOpenBy, McpServerAct, MendSessionTools, PullRequestWait, SessionId,
    StopWatch, ToolMissing, ToolsMissing, WatchList,
};

use super::acts::{button, refusal, Tone};
use super::rows::{glyph, tip, Size};
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look};
use crate::refusal::Failed;

pub(super) const DONE: &str = "done";

fn encoded<T: serde::Serialize>(body: &T) -> Result<String, String> {
    ipc::encode(body).map_err(|why| format!("{why:?}"))
}

/// What a band remembers of one Job.
#[derive(Default)]
pub(super) struct BandState {
    /// What the done card remembers.
    pub goal: super::goal_card::GoalState,
    /// The pieces that were missing when the person put the tools band away.
    pub tools_away: Option<Vec<ToolMissing>>,
    /// Pieces being put right now.
    pub mending: std::collections::HashSet<&'static str>,
    /// Why a piece, or the end, or a wait was refused.
    pub said: std::collections::HashMap<String, SharedString>,
    /// The Waiting on card is open to its rows; folded it is one line.
    pub waiting_open: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WaitKind {
    Watch,
    Merge,
    Checks,
}

impl WaitKind {
    /// What its glyph's tooltip says.
    fn said(self) -> &'static str {
        match self {
            WaitKind::Watch => "Watching",
            WaitKind::Merge => "Merging",
            WaitKind::Checks => "Checks running",
        }
    }

    fn glyph(self) -> &'static str {
        match self {
            WaitKind::Watch => "radar",
            WaitKind::Merge => "git-merge",
            WaitKind::Checks => "circle-dot",
        }
    }
}

/// One thing that keeps the Job open, in the words its tooltip says (`waitOf`).
pub(super) fn wait_of(held: &HeldOpenBy) -> (WaitKind, String) {
    match held {
        HeldOpenBy::Watch { name } => (WaitKind::Watch, format!("Held open by {name}")),
        HeldOpenBy::Job { name } => (WaitKind::Watch, name.clone()),
        HeldOpenBy::PullRequest { number, on: PullRequestWait::Queue } => (WaitKind::Merge, format!("#{number} in the merge queue")),
        HeldOpenBy::PullRequest { number, on: PullRequestWait::Checks { auto_merge } } => (
            WaitKind::Checks,
            if *auto_merge { format!("#{number} to auto-merge once Checks pass") } else { format!("Checks running on #{number}") },
        ),
        HeldOpenBy::PullRequest { number, on: PullRequestWait::AutoMerge } => (WaitKind::Merge, format!("#{number} to auto-merge")),
    }
}

fn piece_said(piece: ToolMissing) -> &'static str {
    match piece {
        ToolMissing::Mod => "No armada mod.",
        ToolMissing::Door => "No armada tools.",
        ToolMissing::TaskTools => "No task tools.",
    }
}

fn piece_name(piece: ToolMissing) -> &'static str {
    match piece {
        ToolMissing::Mod => "mod",
        ToolMissing::Door => "door",
        ToolMissing::TaskTools => "task_tools",
    }
}

/// The harness and its version, then a sentence for each thing missing (`toolsMissingSaid`).
pub(super) fn tools_said(tools: &ToolsMissing) -> String {
    let mut parts = Vec::new();
    if !tools.harness_version.is_empty() {
        parts.push(format!("{} {}.", tools.harness, tools.harness_version));
    }
    parts.extend(tools.missing.iter().map(|piece| piece_said(*piece).to_string()));
    parts.join(" ")
}

/// The acts that put one piece right, where this build can do it: a label, and whether it restarts the
/// agent. A door that will not reconnect has the restart to fall back on.
fn piece_acts(piece: ToolMissing, harness: &str) -> &'static [(&'static str, bool)] {
    match piece {
        ToolMissing::Door if harness == "codex" => &[("Restart the agent", true)],
        ToolMissing::Mod => &[("Restart the agent", true)],
        ToolMissing::Door => &[("Reconnect", false), ("Restart the agent", true)],
        // The update runs in the Job's terminal, which the native Job has no pane for yet.
        ToolMissing::TaskTools => &[],
    }
}

/// Whether the tools band shows: not put away for these pieces. A piece newly missing brings it back.
pub(super) fn tools_shown(missing: &[ToolMissing], away: Option<&[ToolMissing]>) -> bool {
    !missing.is_empty() && away.is_none_or(|gone| missing.iter().any(|piece| !gone.contains(piece)))
}

/// Which bands one Job draws now.
pub(super) struct Shown {
    pub tools: bool,
    pub end: bool,
    pub waiting: bool,
}

impl JobView {
    pub(super) fn bands_of(&self, id: &str, cx: &gpui::App) -> Shown {
        let none = Shown { tools: false, end: false, waiting: false };
        let (Some(record), Some(page)) = (self.record(id, cx), self.pages.get(id)) else { return none };
        let (things, review) = self.things(id, cx);
        let waits = !things.is_empty() || !review.is_empty();
        let tools = record.tools_missing.as_ref().is_some_and(|tools| tools_shown(&tools.missing, page.bands.tools_away.as_deref()));
        let asked = self.thread(id, cx).is_some_and(|held| held.head.asked.is_some());
        // A paused Job holds its claim and puts it to no one.
        let end = record.done_since.is_some() && !self.working(id, cx) && !asked && !self.closed(id, cx) && !self.paused(id, cx) && !waits;
        let failed = record.attachments.iter().any(|one| one.kind == "handoff_failed" && one.state == ipc::AttachmentState::Standing);
        let held = record.mark.is_some_and(|mark| mark.state == ipc::JobState::Held);
        let waiting = held && !waits && !end && !failed && !tools && !record.held_open_by.is_empty();
        Shown { tools, end, waiting }
    }

    /// The bands, one over the other, each with its panel when it is open.
    pub(super) fn render_bands(&self, id: &SharedString, cx: &Context<Self>) -> Option<AnyElement> {
        let look = cx.look();
        let shown = self.bands_of(id, cx);
        // The Done card is one of the Job's waiting cards while its band is drawn.
        if let Some(page) = self.pages.get(id) {
            page.keys.set(DONE, if shown.end { self.done_card(id, cx) } else { None });
        }
        if !shown.tools {
            return None;
        }
        let record = self.record(id, cx)?;
        let mut column = div().flex().flex_col().flex_none().w_full();
        if shown.tools {
            if let Some(tools) = &record.tools_missing {
                column = column.child(self.tools_band(id, tools, &record.harness, look, cx));
            }
        }
        // The bands stand in the box's column, as Electron's sit in the Needs you panel over it.
        let outer = self.column(look) + super::bleed(look) * 2.;
        Some(div().flex_none().flex().justify_center().px(look.length(token::SPACE_4)).child(column.max_w(outer)).into_any_element())
    }

    /// The bar every band draws: a trigger, and the cross of those that can be put away.
    fn bar(&self, look: &Look, hue: gpui::Hsla, open: bool, trigger: AnyElement, away: Option<AnyElement>) -> gpui::Div {
        div()
            .flex_none()
            .h(look.length(token::SPACE_6) + look.length(token::SPACE_1))
            .flex()
            .items_center()
            .rounded_t(look.length(if open { token::RADIUS_LG } else { token::RADIUS_MD }))
            .bg(hue)
            .text_color(look.color(token::FG_INVERSE))
            .overflow_hidden()
            .child(trigger)
            .children(away)
    }

    /// The panel above its bar: the same frame the Needs you panel has.
    fn drawer(&self, look: &Look, hue: gpui::Hsla, name: &'static str, body: AnyElement) -> AnyElement {
        div()
            .id(SharedString::from(format!("{name}-panel")))
            .occlude()
            .max_h(look.length(token::SPACE_12) * 10.)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_4))
            .pt(look.length(token::SPACE_3))
            .pb(look.length(token::SPACE_4))
            .border_x(look.length(token::BORDER_WIDTH))
            .border_color(hue)
            .bg(look.color(token::BG_RAISED))
            .child(body)
            .into_any_element()
    }

    fn frame(&self, name: &'static str, panel: AnyElement, bar: gpui::Div) -> gpui::Stateful<gpui::Div> {
        div()
            .id(SharedString::from(format!("{name}-band")))
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .child(bar)
            .child(panel)
    }

    // ---- Tools missing ------------------------------------------------------------------------------

    fn tools_band(&self, id: &SharedString, tools: &ToolsMissing, harness: &str, look: &Look, cx: &Context<Self>) -> AnyElement {
        let hue = look.color(token::STATUS_COMPLETED_FAILED);
        let said = tools_said(tools);
        let head = tools.missing.iter().fold(said.clone(), |left, piece| left.replace(piece_said(*piece), "")).trim().to_string();
        let page = self.pages.get(id);
        let rows = tools.missing.iter().map(|piece| {
            let piece = *piece;
            let running = page.is_some_and(|page| page.bands.mending.contains(piece_name(piece)));
            let error = page.and_then(|page| page.bands.said.get(&format!("tools:{}", piece_name(piece))).cloned());
            let acts = piece_acts(piece, harness).iter().map(|&(act, restart)| {
                labelled(
                    button(look, SharedString::from(format!("tools-fix:{}:{}", piece_name(piece), restart)), act, Tone::Secondary, false, None, !running)
                        .on_click(cx.listener(move |this, _, window, cx| this.mend(piece, restart, window, cx))),
                    Role::Button,
                    act,
                )
            });
            div()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_1))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(look.length(token::SPACE_3))
                        .child(div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT)).child(piece_said(piece)))
                        .child(div().flex().items_center().gap(look.length(token::SPACE_2)).children(acts)),
                )
                .children(error.map(|why| refusal(look, piece_name(piece), why)))
        });
        let body = div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .children((!head.is_empty()).then(|| div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(head))))
            .children(rows)
            .into_any_element();
        let trigger = labelled(
            div()
                .id("tools-trigger")
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_3))
                .child(glyph(look, "unplug", Size::Small, look.color(token::FG_INVERSE)))
                .child(div().text_size(look.length(token::TEXT_XS)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).child("Tools missing")),
            Role::Label,
            "Tools missing",
        )
        .into_any_element();
        let away = labelled(
            div()
                .id("tools-dismiss")
                .flex_none()
                .h_full()
                .flex()
                .items_center()
                .px(look.length(token::SPACE_3))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::FG_INVERSE).opacity(0.18)))
                .tooltip(tip("Dismiss"))
                .child(glyph(look, "x", Size::Small, look.color(token::FG_INVERSE)))
                .on_click(cx.listener(|this, _, _, cx| this.put_tools_away(cx))),
            Role::Button,
            "Dismiss",
        )
        .into_any_element();
        let panel = self.drawer(look, hue, "tools", body);
        // Its body is always up, and Esc inside it puts the band away.
        let panel = div().id("tools-keys").on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
            if event.keystroke.key == "escape" {
                this.put_tools_away(cx);
                cx.stop_propagation();
            }
        })).child(panel);
        labelled(self.frame("tools", panel.into_any_element(), self.bar(look, hue, true, trigger, Some(away))), Role::Region, SharedString::from(said)).into_any_element()
    }

    fn put_tools_away(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let missing = self.record(&id, cx).and_then(|record| record.tools_missing.as_ref().map(|tools| tools.missing.clone()));
        if let (Some(page), Some(missing)) = (self.pages.get_mut(&id), missing) {
            page.bands.tools_away = Some(missing);
        }
        cx.notify();
    }

    /// Put one piece right: the agent restarts with Fleet's copy of the mod, or its door reconnects.
    fn mend(&mut self, piece: ToolMissing, restart: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        if self.fleet.is_none() && crate::mock::scenario_is("job-bands")
            && restart && piece == ToolMissing::Door && self.record(&id, cx).is_some_and(|record| record.harness == "codex")
        {
            // The native walk receives the fixture's successful catalog result after restart.
            let mut records = self.mock_records.take().unwrap_or_else(|| self.list.read(cx).records().to_vec());
            if let Some(record) = records.iter_mut().find(|record| record.id.as_str() == id.as_str()) {
                record.tools_missing = None;
            }
            self.mock_records = Some(records);
            self.sync(&id, cx);
            cx.notify();
            return;
        }
        let session_id = SessionId::carried(id.to_string());
        let (route, body): (&'static str, _) = match piece {
            ToolMissing::TaskTools => return,
            _ if restart => ("/sessions/tools/mend", encoded(&MendSessionTools { session_id })),
            _ => ("/sessions/mcp/act", encoded(&ActOnSessionMcp { session_id, server: "armada-fleet".into(), act: McpServerAct::Reconnect })),
        };
        let name = piece_name(piece);
        let Some(page) = self.pages.get_mut(&id) else { return };
        if !page.bands.mending.insert(name) {
            return;
        }
        page.bands.said.remove(&format!("tools:{name}"));
        cx.notify();
        let headline = if restart { "The agent was not restarted" } else { "The Fleet tools were not reconnected" };
        self.post_then(
            route,
            body,
            headline,
            move |this, outcome, cx| {
                if let Some(page) = this.pages.get_mut(&id) {
                    page.bands.mending.remove(name);
                    if let Some(why) = outcome {
                        page.bands.said.insert(format!("tools:{name}"), why);
                    }
                }
                cx.notify();
            },
            window,
            cx,
        );
    }

    // ---- Waiting ------------------------------------------------------------------------------------

    /// What the Job waits on that is not him, as a card at the thread's end (owner, 12 Nov): a row for each
    /// wait with its kind's glyph in its state's hue, and the stop behind a right press. It has no close; it
    /// leaves when Fleet says nothing holds the Job open.
    pub(super) fn waiting_card(&self, id: &SharedString, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let held = &self.record(id, cx)?.held_open_by;
        if held.is_empty() {
            return None;
        }
        let open = self.pages.get(id).is_some_and(|page| page.bands.waiting_open);
        let rows: Vec<(WaitKind, String, Option<String>)> = held
            .iter()
            .map(|one| {
                let (kind, said) = wait_of(one);
                (kind, said, if let HeldOpenBy::Job { name } = one { Some(name.clone()) } else { None })
            })
            .collect();
        let first = rows.first().map(|(_, said, _)| said.clone()).unwrap_or_default();
        let rows: Vec<AnyElement> = rows
            .into_iter()
            .enumerate()
            .map(|(at, (kind, said, job))| {
                let ink = look.color(match kind {
                    WaitKind::Merge => token::STATUS_HANDED_IN,
                    WaitKind::Checks | WaitKind::Watch => token::STATUS_RUNNING,
                });
                labelled(
                    div()
                        .id(SharedString::from(format!("wait:{at}")))
                        .flex()
                        // A long wait wraps under its glyph's first line before anything is cut.
                        .items_start()
                        .gap(look.length(token::SPACE_2))
                        .min_h(look.length(token::H_ROW))
                        .py((look.length(token::H_ROW) - look.length(token::LEADING_SM)) / 2.)
                        .px(look.length(token::SPACE_2))
                        .rounded(look.length(token::RADIUS_SM))
                        .hover(|style| style.bg(look.color(token::BG_HOVER)))
                        .text_size(look.length(token::TEXT_SM))
                        .line_height(look.length(token::LEADING_SM))
                        .text_color(look.color(token::FG_DEFAULT))
                        .child(div().id(SharedString::from(format!("wait-mark:{at}"))).flex_none().h(look.length(token::LEADING_SM)).flex().items_center().child(glyph(look, kind.glyph(), Size::Small, ink)).tooltip(tip(kind.said())))
                        .child(div().flex_1().min_w_0().child(SharedString::from(said.clone())))
                        // A linked Job's row opens that Job, found by its title among the Jobs Bridge holds.
                        .when_some(job, |row, name| {
                            row.cursor_pointer().on_click(cx.listener(move |this, _, _, cx| {
                                let found = this.list.read(cx).records().iter().find(|one| one.title.as_deref() == Some(name.as_str())).map(|one| one.id.as_str().to_string());
                                if let Some(job) = found {
                                    this.open_job(job, cx);
                                }
                            }))
                        })
                        .on_mouse_down(gpui::MouseButton::Right, cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.open_wait_menu(at, kind, event.position, window, cx);
                        })),
                    Role::Row,
                    said,
                )
                .into_any_element()
            })
            .collect();
        let said = self.pages.get(id).and_then(|page| page.bands.said.get("waiting").cloned());
        let spot = self.pages.get(id).map(|page| page.keys.spot("waiting-head", cx));
        let page_id = id.clone();
        let fold = {
            let page_id = page_id.clone();
            move |this: &mut JobView, cx: &mut Context<JobView>| {
                if let Some(page) = this.pages.get_mut(&page_id) {
                    page.bands.waiting_open = !page.bands.waiting_open;
                }
                cx.notify();
            }
        };
        let head = div()
            .id("waiting-head")
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_2))
            .h(look.length(token::H_ROW))
            .rounded(look.length(token::RADIUS_SM))
            .cursor_pointer()
            .hover(|style| style.bg(look.color(token::BG_HOVER)))
            .text_size(look.length(token::TEXT_XS))
            .text_color(look.color(token::FG_MUTED))
            .child(glyph(look, "radar", Size::Small, look.color(token::STATUS_HANDED_IN)))
            .child(div().flex_none().font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).child("Waiting on"))
            // Folded, the first wait stands in the line; open, the rows below say them all.
            .child(div().flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_SM)).text_color(look.color(token::FG_DEFAULT)).when(!open, |first_line| first_line.child(SharedString::from(first))))
            .child(glyph(look, if open { "chevron-down" } else { "chevron-right" }, Size::Small, look.color(token::FG_MUTED)))
            .tooltip(tip(if open { "Fold" } else { "Open" }))
            .on_click(cx.listener({
                let fold = fold.clone();
                move |this, _, _, cx| fold(this, cx)
            }));
        let head = match spot.as_ref() {
            Some(spot) => head.track_focus(&spot.focus).tab_index(0).focus_visible(|style| style.border_1().border_color(look.color(token::ACCENT))),
            None => head,
        };
        let head = labelled(head, Role::Button, "Waiting on");
        Some(
            labelled(
                div()
                    .id("waiting")
                    // The thread column's whole width, as the subagents card and Classic's card take it.
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(look.length(token::SPACE_1))
                    .p(look.length(token::SPACE_2))
                    .overflow_hidden()
                    .rounded(look.length(token::RADIUS_MD))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(look.color(token::STATUS_HANDED_IN))
                    .bg(look.color(token::BG_RAISED))
                    .shadow(look.shadows(token::SHADOW_OVERLAY))
                    // Esc folds an open card while focus is in it.
                    .on_key_down(cx.listener({
                        move |this, event: &KeyDownEvent, _, cx| {
                            if event.keystroke.key == "escape" && this.pages.get(&page_id).is_some_and(|page| page.bands.waiting_open) {
                                fold(this, cx);
                                cx.stop_propagation();
                            }
                        }
                    }))
                    .child(head)
                    // Open, the rows keep to five lines and scroll, so the thread keeps its room.
                    .when(open, |card| card.child(div().id("waiting-rows").flex().flex_col().max_h(look.length(token::H_ROW) * 5.).overflow_y_scroll().children(rows)))
                    .children(said.map(|why| refusal(look, "waiting", why))),
                Role::Region,
                "Waiting on",
            )
            .into_any_element(),
        )
    }

    /// A wait's right press: its stop, worded for what it is.
    fn open_wait_menu(&mut self, at: usize, kind: WaitKind, point: gpui::Point<gpui::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        use crate::dropdown::{Dropdown, Entry, Picked};
        let label = if kind == WaitKind::Watch { "Stop the watch" } else { "Stop waiting on it" };
        let entries = vec![Entry::Item { id: "wait-stop", label: label.into(), icon: Some("square"), danger: false, key: None, off: None }];
        let back = window.focused(cx);
        let menu = cx.new(|cx| Dropdown::new("Wait", entries, point, gpui::Anchor::TopLeft, false, cx).at_point(window, cx));
        let again = back.clone();
        let picked = cx.subscribe_in(&menu, window, move |this, _, _: &Picked, window, cx| {
            this.tabs_menu = None;
            this.stop_waiting(at, window, cx);
            if let Some(back) = again.as_ref() {
                window.focus(back, cx);
            }
            cx.notify();
        });
        let dismissed = cx.subscribe_in(&menu, window, move |this, _, _: &gpui::DismissEvent, window, cx| {
            this.tabs_menu = None;
            if let Some(back) = back.as_ref() {
                window.focus(back, cx);
            }
            cx.notify();
        });
        let keys = gpui::Focusable::focus_handle(menu.read(cx), cx);
        window.defer(cx, move |window, cx| window.focus(&keys, cx));
        self.tabs_menu = Some(super::tabs::AddMenu { menu, _subs: vec![picked, dismissed] });
        cx.notify();
    }

    /// A wait's cross: a watch is stopped as its own Stop does, and a pull request only stops holding the Job open.
    fn stop_waiting(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let Some(held) = self.record(&id, cx).and_then(|record| record.held_open_by.get(at).cloned()) else { return };
        let session_id = SessionId::carried(id.to_string());
        let job = id.clone();
        let failed = move |this: &mut JobView, outcome: Option<SharedString>, cx: &mut Context<JobView>| {
            if let (Some(page), Some(why)) = (this.pages.get_mut(&job), outcome) {
                page.bands.said.insert("waiting".into(), why);
            }
            cx.notify();
        };
        match held {
            HeldOpenBy::PullRequest { number, .. } => {
                let body = encoded(&DismissWait { session_id, pull_request: number });
                self.post_then("/watches/dismiss_wait", body, "The wait was not dismissed", failed, window, cx);
            }
            HeldOpenBy::Watch { name } | HeldOpenBy::Job { name } => self.stop_watch_named(session_id, name, failed, window, cx),
        }
    }

    /// The Job's live watch by that name is read, then stopped.
    fn stop_watch_named(
        &mut self,
        session_id: SessionId,
        name: String,
        then: impl FnOnce(&mut JobView, Option<SharedString>, &mut Context<JobView>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(fleet) = self.fleet.clone() else { return };
        let Some(port) = fleet.read(cx).held().port() else {
            then(self, Some("Fleet is not connected".into()), cx);
            return;
        };
        cx.spawn_in(window, async move |this, cx| {
            let outcome: Result<(), Failed> = cx
                .background_executor()
                .spawn(async move {
                    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
                    let path = format!("/watches?session_id={}", session_id.as_str());
                    let (status, bytes) = runtime.block_on(crate::transport::get(port, &path))?;
                    let bytes = crate::refusal::answered("GET", &path, None, status, bytes)?;
                    let list: WatchList = ipc::decode("WatchList", &bytes).map_err(|why| format!("{why:?}"))?;
                    let Some(watch) = list.watches.iter().find(|watch| watch.live && watch.name == name) else { return Ok(()) };
                    let body = ipc::encode(&StopWatch { session_id: Some(session_id.clone()), watch: watch.id.clone() }).map_err(|why| format!("{why:?}"))?;
                    let sent = body.len();
                    let (status, bytes) = runtime.block_on(crate::transport::post(port, "/watches/stop", body))?;
                    crate::refusal::answered("POST", "/watches/stop", Some(sent), status, bytes)?;
                    Ok(())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let why = act_refused(outcome, "The watch was not stopped", cx);
                then(this, why, cx)
            });
        })
        .detach();
    }

    /// An act sent off the main thread; `then` runs with Fleet's reason when it was refused, and with none when it was taken.
    /// A refusal raises the failure toast headed `headline` as well.
    fn post_then(
        &mut self,
        route: &'static str,
        body: Result<String, String>,
        headline: &'static str,
        then: impl FnOnce(&mut JobView, Option<SharedString>, &mut Context<JobView>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(fleet) = self.fleet.clone() else { return };
        let Some(port) = fleet.read(cx).held().port() else {
            then(self, Some("Fleet is not connected".into()), cx);
            return;
        };
        cx.spawn_in(window, async move |this, cx| {
            let outcome: Result<(), Failed> = cx
                .background_executor()
                .spawn(async move {
                    let body = body?;
                    crate::refusal::post(port, route, body).map(|_| ())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let why = act_refused(outcome, headline, cx);
                then(this, why, cx)
            });
        })
        .detach();
    }
}

/// Why an act was not taken, as its band says it; a refusal also raises the failure toast, after this update.
fn act_refused(outcome: Result<(), Failed>, headline: &'static str, cx: &mut App) -> Option<SharedString> {
    let failed = outcome.err()?;
    let said = SharedString::from(failed.to_string());
    cx.defer(move |cx| failed.tell_refusal(headline, cx));
    Some(said)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wait_is_worded_from_what_holds_the_job_open() {
        let said = |held: HeldOpenBy| wait_of(&held).1;
        assert_eq!(said(HeldOpenBy::Watch { name: "ci".into() }), "Held open by ci");
        assert_eq!(said(HeldOpenBy::Job { name: "Audit".into() }), "Audit");
        assert_eq!(said(HeldOpenBy::PullRequest { number: 7, on: PullRequestWait::Queue }), "#7 in the merge queue");
        assert_eq!(said(HeldOpenBy::PullRequest { number: 7, on: PullRequestWait::AutoMerge }), "#7 to auto-merge");
        assert_eq!(said(HeldOpenBy::PullRequest { number: 7, on: PullRequestWait::Checks { auto_merge: true } }), "#7 to auto-merge once Checks pass");
        assert_eq!(said(HeldOpenBy::PullRequest { number: 7, on: PullRequestWait::Checks { auto_merge: false } }), "Checks running on #7");
    }

    #[test]
    fn the_tools_band_stays_away_until_a_new_piece_is_missing() {
        use ToolMissing::*;
        assert!(tools_shown(&[Mod], None));
        assert!(!tools_shown(&[Mod], Some(&[Mod])));
        assert!(!tools_shown(&[Mod], Some(&[Mod, Door])));
        assert!(tools_shown(&[Mod, Door], Some(&[Mod])));
        assert!(!tools_shown(&[], None));
    }

    #[test]
    fn a_missing_codex_door_offers_restart_without_reconnect() {
        assert_eq!(piece_acts(ToolMissing::Door, "codex"), [("Restart the agent", true)]);
        assert_eq!(
            piece_acts(ToolMissing::Door, "agent-cli"),
            [("Reconnect", false), ("Restart the agent", true)],
        );
    }

    #[test]
    fn the_tools_line_names_the_harness_then_each_piece() {
        let tools = ToolsMissing { harness: "Harness".into(), update: "harness update".into(), harness_version: "2.1".into(), missing: vec![ToolMissing::Mod, ToolMissing::TaskTools] };
        assert_eq!(tools_said(&tools), "Harness 2.1. No armada mod. No task tools.");
        let bare = ToolsMissing { harness_version: String::new(), ..tools };
        assert_eq!(tools_said(&bare), "No armada mod. No task tools.");
    }
}
