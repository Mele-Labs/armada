//! The plan card (`job-view.md`, B2): the plan the agent recorded, put to the person to approve, to
//! suggest on or to put away, and the record of it once approved.
//!
//! The plan's words are the record's (`SessionRecord::plan`); where it stands is the thread's
//! (`ThreadPlan`). The review sheet, with its marks editor, and the Judge's notes on a plan are other
//! screens; a suggestion made here goes as one `note` mark on the first group, as the sheet's own
//! Send back does.

use chrono::{DateTime, Local};
use gpui::{div, prelude::*, Animation, AnimationExt, AnyElement, Context, FontWeight, MouseButton, Role, SharedString};
use ipc::{ApprovePlan, DismissWaiting, PlanCardState, PlanMark, PlanTaskState, SendPlanChanges, SessionId, SessionPlan, ThreadPlan};

use std::rc::Rc;

use super::acts::{button, refusal, Answer, Mode, Tone, SHEET};
use super::judge::{plan_readings, Pinned};
use super::keys::{Card, Run};
use super::plan_track::{first_sentence, rows_of, Hooks, Row, Stand, Track};
use super::rows::{eyebrow, glyph, mono, tip, Size};
use super::{JobView, Page};
use crate::keymap::Act;
use crate::labels::labelled;
use crate::look::{token, Look};

fn encoded<T: serde::Serialize>(body: &T) -> Result<String, String> {
    ipc::encode(body).map_err(|why| format!("{why:?}"))
}

/// What a task's mark says, its glyph and its colour.
pub(super) fn task_look(state: PlanTaskState) -> (&'static str, crate::look::Token, &'static str) {
    match state {
        PlanTaskState::Open => ("circle-dashed", token::FG_SUBTLE, "Open"),
        PlanTaskState::Working => ("circle-dot", token::STEP_RUNNING, "Working"),
        PlanTaskState::HandedIn => ("check", token::FG_MUTED, "Handed in"),
        PlanTaskState::Done => ("check", token::STEP_ADVANCED, "Done"),
        PlanTaskState::Failed => ("x", token::STEP_FAILED, "Failed"),
    }
}

/// Where a waiting plan's Suggest goes: the card's note box, or, on the Plan tab, the plan's editor under `key`, `open`
/// already or held open by his marks.
pub(super) enum Suggests {
    Note,
    Editor { key: String, open: bool, marked: bool },
}

/// Approve on a plan's answers, for the card `key` drawn at `ix`.
fn approve_of(ix: usize, key: String, version: u32) -> impl Fn(&mut JobView, &mut gpui::Window, &mut Context<JobView>) + Clone + 'static {
    move |this: &mut JobView, window: &mut gpui::Window, cx: &mut Context<JobView>| {
        let session_id = SessionId::carried(this.shown.clone().unwrap_or_default().to_string());
        this.settle(ix, key.clone(), Answer::Approved, "/sessions/plan/approve", encoded(&ApprovePlan { session_id, version }), window, cx);
    }
}

impl JobView {
    /// The plan as a card: waiting, set aside or approved.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn plan_card(&self, ix: usize, card: &ThreadPlan, page: &Page, look: &Look, now: DateTime<Local>, cx: &Context<Self>) -> AnyElement {
        let _ = now;
        let job = self.shown.clone().unwrap_or_default();
        let answer = page.cards.answers.get(&card.id);
        let approved = card.state == PlanCardState::Approved || matches!(answer, Some(Answer::Approved | Answer::Going));
        let aside = !approved && (card.state == PlanCardState::SetAside || matches!(answer, Some(Answer::SetAside)));
        let item = format!("plan:{}", card.version);
        // While it asks, the first card is the one place it is answered: here it is a line that opens the sheet on it.
        if !approved && !aside {
            if let Some(ask) = self.open_ask_of(&job, &item, cx) {
                return self.ask_pointer(&format!("thread:{item}"), &ask, super::ask_line::Stands::Thread, look, cx);
            }
        }
        self.plan_card_whole(ix, card, None, page, look, cx)
    }

    /// The plan's card drawn whole, with its own answers. The first card draws it too while the plan is the ask it holds, `named`
    /// as that card is, so a walk or a reader finds it by the same words.
    pub(super) fn plan_card_whole(&self, ix: usize, card: &ThreadPlan, named: Option<String>, page: &Page, look: &Look, cx: &Context<Self>) -> AnyElement {
        let key = card.id.clone();
        let job = self.shown.clone().unwrap_or_default();
        let record = self.record(&job, cx).and_then(|record| record.plan.as_ref()).filter(|plan| plan.version == card.version);
        let answer = page.cards.answers.get(&key);
        let (readings, earlier) = self.record(&job, cx).map(|held| plan_readings(held, card.version)).unwrap_or_default();
        let approved = card.state == PlanCardState::Approved || matches!(answer, Some(Answer::Approved | Answer::Going));
        let going = matches!(answer, Some(Answer::Going));
        let aside = !approved && (card.state == PlanCardState::SetAside || matches!(answer, Some(Answer::SetAside)));
        // A waiting plan stays whole; one he approved is a line that opens the Plan tab; one put away folds by a press.
        let folded = aside && self.folded(&key, true);
        let target = self.is_target(&key);
        let approve = approve_of(ix, key.clone(), card.version);
        {
            let (suggest_key, aside_key) = (key.clone(), key.clone());
            let version = card.version;
            let title = record
                .and_then(|plan| plan.headline.clone().filter(|line| !line.trim().is_empty()).or_else(|| Some(first_sentence(&plan.summary))))
                .filter(|line| !line.is_empty())
                .unwrap_or_else(|| format!("version {version}"));
            let approve_run = approve.clone();
            page.keys.set(
                &key,
                (!approved && !aside).then(|| Card {
                    at: ix,
                    kind: "Plan".into(),
                    title,
                    yes: Some(("Approve".into(), Rc::new(move |this, window, cx| approve_run(this, window, cx)))),
                    change: record.and_then(|plan| plan.groups.first()).map(|_| -> (String, Run) {
                        ("Suggest".into(), Rc::new(move |this, window, cx| this.open_box(ix, &suggest_key, Mode::Note, "", window, cx)))
                    }),
                    send_back: Some((
                        "Not yet".into(),
                        Rc::new(move |this, window, cx| {
                            let session_id = SessionId::carried(this.shown.clone().unwrap_or_default().to_string());
                            let body = encoded(&DismissWaiting { session_id, item_id: format!("plan:{version}"), reason: None, misread: false });
                            this.settle(ix, aside_key.clone(), Answer::SetAside, "/sessions/waiting/dismiss", body, window, cx);
                        }),
                    )),
                    no: None,
                }),
            );
        }
        let live = !folded && !approved;
        let mut column = div().flex().flex_col().gap(look.length(token::SPACE_2));
        if approved {
            column = column.child(self.plan_folded(&key, record, going, look, cx));
        } else {
            let head = if aside {
                let band_key = key.clone();
                labelled(
                    div()
                        .id(SharedString::from(format!("plan-band:{key}")))
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_2))
                        .cursor_pointer()
                        .text_color(look.color(token::FG_SUBTLE))
                        .hover(|style| style.text_color(look.color(token::FG_DEFAULT)))
                        .child(glyph(look, "list-checks", Size::Small, look.color(token::FG_MUTED)))
                        .child(eyebrow(look, "Plan set aside"))
                        .child(div().flex_none().font_family(mono(look)).text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_SUBTLE)).child(format!("v{}", card.version)))
                        .child(div().flex_1())
                        .child(glyph(look, if folded { "chevron-right" } else { "chevron-down" }, Size::Small, look.color(token::FG_MUTED)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.aim(&band_key);
                            this.fold_card(ix, &band_key, true, cx)
                        })),
                    Role::Button,
                    "Plan set aside",
                )
                .into_any_element()
            } else {
                div()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .child(div().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).text_color(look.color(token::STEP_WAITING)).child("Plan to approve"))
                    .children((card.version >= 2).then(|| {
                        div().flex_none().font_family(mono(look)).text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_SUBTLE)).child(format!("v{}", card.version))
                    }))
                    .into_any_element()
            };
            column = column.child(head);
            // The Judge's notes are pinned to the plan while it waits and is open; its keys answer wherever focus is on the card.
            let pinned = record.filter(|_| live).map(|plan| Pinned::on_card(ix, &key, &readings, &earlier, plan)).unwrap_or_default();
            if !folded {
                if let Some(plan) = record {
                    column = column.child(self.plan_body(ix, &key, plan, &pinned, page, look, cx));
                }
                if let Some(why) = page.cards.said.get(&key) {
                    column = column.child(refusal(look, &key, why.clone()));
                }
                // Sent back or dismissed, here or in the sheet, it waits for the Job's next plan with nothing to press.
                if !matches!(answer, Some(Answer::SentBack(_) | Answer::Dismissed | Answer::Withdrawn)) {
                    column = column.child(self.plan_answers(ix, &key, card.version, record, &readings, &earlier, aside, page, look, approve, Suggests::Note, cx));
                }
            }
        }
        let aim = key.clone();
        let name = named.unwrap_or_else(|| if approved { "Plan approved" } else if aside { "Plan set aside" } else { "Plan to approve" }.to_string());
        let spot = page.keys.spot(&format!("plan-card:{key}"), cx);
        let act_key = key.clone();
        let version = card.version;
        labelled(
            div()
                .id(SharedString::from(format!("plan:{key}")))
                .track_focus(&spot.focus)
                .key_context("plan")
                .on_action(cx.listener(move |this, act: &Act, window, cx| this.plan_act(act, ix, &act_key, version, live, window, cx)))
                // An approved plan's line stands as wide as the thread's other cards, reaching past the words only where they do.
                .when(!approved || self.band_narrow(look), |card| card.mx(-(look.length(token::SPACE_4) + look.length(token::SPACE_1))))
                // An approved plan is one bordered line, and that line is its own frame: nothing is drawn round it.
                .when(!approved, |card| {
                    card.p(look.length(token::SPACE_3))
                        .rounded(look.length(token::RADIUS_MD))
                        .border(look.length(token::BORDER_WIDTH))
                        .border_color(look.color(if target { token::ACCENT } else { token::BORDER_DEFAULT }))
                        .bg(look.color(token::BG_RAISED))
                })
                .when(aside && folded, |card| card.py(look.length(token::SPACE_1)))
                .on_mouse_down(MouseButton::Left, cx.listener({
                    let focus = spot.focus.clone();
                    move |this, _, window, cx| {
                        this.aim(&aim);
                        // A note or a box inside the card takes the press first; the card takes it when nothing in it did.
                        if !focus.contains_focused(window, cx) {
                            window.focus(&focus, cx);
                        }
                        cx.notify();
                    }
                }))
                .child(column),
            Role::Article,
            name,
        )
        .into_any_element()
    }

    /// A plan waiting on him, on the Plan tab: the thread's card as it reads there, its kick, headline, You'll see, track
    /// and answers, with Suggest opening the plan's editor under them. A plan he has marked opens with the editor open.
    pub(super) fn plan_on_tab(&self, id: &SharedString, plan: &SessionPlan, look: &Look, cx: &Context<Self>) -> AnyElement {
        let card = self.thread(id, cx).and_then(|held| held.head.plan.clone()).filter(|card| card.version == plan.version);
        let key = card.as_ref().map_or_else(|| format!("plan-tab:{id}"), |card| card.id.clone());
        let record = self.record(id, cx);
        let page = self.pages.get(id.as_str());
        let answer = page.and_then(|page| page.cards.answers.get(&key));
        let aside = card.as_ref().is_some_and(|card| card.state == PlanCardState::SetAside) || matches!(answer, Some(Answer::SetAside));
        let edit = format!("pane:{id}:edit");
        let marked = !self.plan_marks(id).is_empty();
        let open = marked || self.panes.plan_open.contains(&edit);
        let kick = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .child(div().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).text_color(look.color(token::STEP_WAITING)).child(if aside { "Plan set aside" } else { "Plan to approve" }))
            .children((plan.version >= 2).then(|| div().flex_none().font_family(mono(look)).text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_SUBTLE)).child(format!("v{}", plan.version))));
        let mut column = div().flex().flex_col().gap(look.length(token::SPACE_2)).child(kick);
        let Some(page) = page else { return column.into_any_element() };
        let pinned = record.map(|record| Pinned::of_plan(SHEET, &key, record, plan)).unwrap_or_default();
        column = column.child(self.plan_body(SHEET, &key, plan, &pinned, page, look, cx));
        if let Some(why) = page.cards.said.get(&key) {
            column = column.child(refusal(look, &key, why.clone()));
        }
        let answered = matches!(answer, Some(Answer::Approved | Answer::Going | Answer::SentBack(_) | Answer::Dismissed | Answer::Withdrawn));
        if let (Some(card), Some(record), false) = (card.as_ref(), record, answered) {
            let (readings, earlier) = plan_readings(record, card.version);
            let suggests = Suggests::Editor { key: edit, open, marked };
            column = column.child(self.plan_answers(SHEET, &key, card.version, Some(plan), &readings, &earlier, aside, page, look, approve_of(SHEET, key.clone(), card.version), suggests, cx));
        }
        if open {
            if let Some(job) = record {
                column = column.children(self.now_plan(id, job, look, cx));
            }
        }
        column.into_any_element()
    }

    /// The plan he approved, as the thread keeps it: its standing and the step it is at, and a press opens the Job's Plan tab.
    fn plan_folded(&self, key: &str, record: Option<&SessionPlan>, going: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let step = record.map(|plan| {
            let rows = rows_of(plan, true);
            let steps = rows.iter().filter(|row| matches!(row, Row::Step { .. })).count();
            let done = rows.iter().filter(|row| matches!(row, Row::Step { stand: Stand::Done, .. })).count();
            format!("Step {} of {steps}", (done + 1).min(steps))
        });
        let mark = if going {
            glyph(look, "loader-circle", Size::Large, look.color(token::FG_MUTED))
                .with_animation(
                    "plan-going",
                    Animation::new(look.duration(token::DURATION_SPIN)).repeat(),
                    |mark, delta| mark.with_transformation(gpui::Transformation::rotate(gpui::percentage(delta))),
                )
                .into_any_element()
        } else {
            div().id(SharedString::from(format!("plan-mark:{key}"))).flex_none().tooltip(tip("Plan approved")).child(glyph(look, "circle-check", Size::Large, look.color(token::STEP_ADVANCED))).into_any_element()
        };
        let line = div()
            .id(SharedString::from(format!("plan-open:{key}")))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_RAISED))
            .text_size(look.length(token::TEXT_XS))
            .text_color(look.color(token::FG_MUTED))
            .cursor_pointer()
            .focusable()
            .tab_stop(true)
            .hover(|style| style.bg(look.color(token::BG_HOVER)))
            .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
            .child(mark)
            .child(div().flex_none().font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::STEP_ADVANCED)).child(if going { "Sending" } else { "Plan approved" }))
            .children(step.map(|step| div().flex_none().child(SharedString::from(step))))
            .child(div().flex_1())
            .child(div().flex_none().text_color(look.color(token::ACCENT)).child("Open plan"))
            .child(glyph(look, "chevron-right", Size::Small, look.color(token::ACCENT)))
            .on_click(cx.listener(|this, _, window, cx| this.add_tab("plan", window, cx)))
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                let key = &event.keystroke;
                if matches!(key.key.as_str(), "enter" | "space") && !key.modifiers.modified() {
                    cx.stop_propagation();
                    this.add_tab("plan", window, cx);
                }
            }));
        labelled(line, Role::Button, "Open plan").into_any_element()
    }

    /// What the plan says: the headline, what he will see and the track of its steps and his stops.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn plan_body(&self, ix: usize, key: &str, plan: &SessionPlan, pinned: &[Pinned], page: &Page, look: &Look, cx: &Context<Self>) -> AnyElement {
        let changes = plan.changes.as_ref().filter(|changes| plan.version >= 2 && !changes.is_empty());
        // Its sketches measure their width under a key of their own place: the review sheet and the thread draw this plan at
        // once, and one key read at both widths redrew the drawing at each in turn (his note of 27 Nov: it flickers).
        let sketched = format!("{key}@{ix}");
        let headline = plan.headline.clone().filter(|line| !line.trim().is_empty()).unwrap_or_else(|| first_sentence(&plan.summary));
        let you_see = plan.you_see.clone().filter(|line| !line.trim().is_empty());
        let head = div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .children((!headline.is_empty()).then(|| {
                div()
                    .text_size(look.length(token::TEXT_BASE))
                    .line_height(look.length(token::LEADING_BASE))
                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                    .text_color(look.color(token::FG_DEFAULT))
                    .child(SharedString::from(headline))
            }))
            .children(you_see.map(|line| {
                div()
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .text_color(look.color(token::FG_MUTED))
                    .child(SharedString::from(format!("You'll see: {line}")))
            }));
        let under = |group: &ipc::SessionPlanGroup| -> Option<AnyElement> {
            let sketches = self.plan_sketches(&sketched, plan, Some((&group.id, &group.title)), page, look, cx);
            let findings = self.group_findings(pinned, group, page, look, cx);
            (sketches.is_some() || findings.is_some())
                .then(|| div().flex().flex_col().gap(look.length(token::SPACE_2)).children(sketches).children(findings).into_any_element())
        };
        let beside = |group: &ipc::SessionPlanGroup| self.notes_chip(pinned, group, page, look, cx);
        let pressed = |at: &str| page.cards.opened.contains(at);
        let track = self.plan_track(
            Track { scope: sketched.clone(), plan, live: false, changes, ground: token::BG_RAISED },
            Hooks { pressed: &pressed, flip: Rc::new(move |this, at, cx| this.flip_in_card(ix, at, cx)), beside: &beside, under: &under, menu: false },
            look,
            cx,
        );
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .child(head)
            .children(self.plan_sketches(&sketched, plan, None, page, look, cx))
            .children(self.whole_plan_notes(pinned, page, look, cx))
            .child(track)
            .into_any_element()
    }

    /// Approve, Suggest and Not yet (B2.7), with the box a suggestion is typed in, and the Judge's press at the end.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn plan_answers(
        &self,
        ix: usize,
        key: &str,
        version: u32,
        record: Option<&SessionPlan>,
        readings: &[&ipc::JudgeReading],
        earlier: &[&ipc::JudgeReading],
        aside: bool,
        page: &Page,
        look: &Look,
        approve: impl Fn(&mut JobView, &mut gpui::Window, &mut Context<JobView>) + Clone + 'static,
        suggests: Suggests,
        cx: &Context<Self>,
    ) -> AnyElement {
        let noting = matches!(suggests, Suggests::Note) && page.cards.modes.get(key) == Some(&Mode::Note);
        // With the editor open its own Send changes and Approve answer, so the row keeps Suggest, to shut it, and the Judge.
        let editing = matches!(suggests, Suggests::Editor { open: true, .. });
        let note_blank = self.typed_in(key, Mode::Note, cx).trim().is_empty();
        let first_group = record.and_then(|plan| plan.groups.first()).map(|group| group.id.clone());
        // In a narrow thread the presses wrap to a second row rather than be cut at the card's edge.
        let row = div().flex().flex_wrap().items_center().gap(look.length(token::SPACE_2));
        let row = if noting {
            let (send_key, cancel_key) = (key.to_string(), key.to_string());
            row.child(labelled(
                button(look, SharedString::from(format!("plan-send:{key}")), "Send changes", Tone::Primary, false, None, !note_blank && first_group.is_some()).when(
                    !note_blank && first_group.is_some(),
                    |b| {
                        b.on_click(cx.listener(move |this, _, window, cx| {
                            let text = this.typed_in(&send_key, Mode::Note, cx).trim().to_string();
                            let Some(group) = first_group.clone() else { return };
                            let session_id = SessionId::carried(this.shown.clone().unwrap_or_default().to_string());
                            let mark = PlanMark::Note { id: format!("note-new-{ix}"), group, task: None, text };
                            let body = encoded(&SendPlanChanges { session_id, version, marks: vec![mark], approve: false });
                            let job = this.shown.clone().unwrap_or_default();
                            this.close_box(ix, &send_key, cx);
                            this.post_card(job, ix, send_key.clone(), "/sessions/plan/changes", body, window, cx);
                        }))
                    },
                ),
                Role::Button,
                "Send changes",
            ))
            .child(labelled(
                button(look, SharedString::from(format!("plan-cancel:{key}")), "Cancel", Tone::Ghost, false, None, true)
                    .on_click(cx.listener(move |this, _, _, cx| this.close_box(ix, &cancel_key, cx))),
                Role::Button,
                "Cancel",
            ))
        } else {
            let (suggest_key, aside_key) = (key.to_string(), key.to_string());
            let suggest = match suggests {
                Suggests::Editor { marked: true, .. } => None,
                Suggests::Editor { key: edit, .. } => Some(
                    button(look, SharedString::from(format!("plan-suggest:{key}")), "Suggest", Tone::Secondary, false, None, true)
                        .tooltip(tip(if editing { "Shut the editor" } else { "Edit the plan" }))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.panes.plan_open.remove(&edit) {
                                this.panes.plan_open.insert(edit.clone());
                            }
                            cx.notify();
                        })),
                ),
                Suggests::Note => Some(
                    button(look, SharedString::from(format!("plan-suggest:{key}")), "Suggest", Tone::Secondary, false, None, true)
                        .tooltip(tip("Suggest (\u{2325}E)"))
                        .on_click(cx.listener(move |this, _, window, cx| this.open_box(ix, &suggest_key, Mode::Note, "", window, cx))),
                ),
            };
            row.when(!editing, |row| {
                row.child(labelled(
                    button(look, SharedString::from(format!("plan-approve:{key}")), "Approve", Tone::Primary, false, None, true)
                        .tooltip(tip("Approve (\u{2325}\u{21b5})"))
                        .on_click(cx.listener(move |this, _, window, cx| approve(this, window, cx))),
                    Role::Button,
                    "Approve",
                ))
            })
            .when(!aside, |row| {
                row.children(suggest.map(|suggest| labelled(suggest, Role::Button, "Suggest")))
            })
            .when(!aside && !editing, |row| {
                row.child(labelled(
                    super::acts::gated(button(look, SharedString::from(format!("plan-not-yet:{key}")), "Not yet", Tone::Secondary, false, None, true).tooltip(tip("Not yet (\u{2325}R)")), self.off_shown(cx)).on_click(cx.listener(
                        move |this, _, window, cx| {
                            let session_id = SessionId::carried(this.shown.clone().unwrap_or_default().to_string());
                            let body = encoded(&DismissWaiting { session_id, item_id: format!("plan:{version}"), reason: None, misread: false });
                            this.settle(ix, aside_key.clone(), Answer::SetAside, "/sessions/waiting/dismiss", body, window, cx);
                        },
                    )),
                    Role::Button,
                    "Not yet",
                ))
            })
        };
        let mut column = div().flex().flex_col().gap(look.length(token::SPACE_2));
        if noting {
            column = column.children(self.box_of(key, Mode::Note, "Note", look, cx));
        }
        let row = row.child(self.judge_press(ix, key, super::judge::plan_artifact(version), readings, earlier, page, look, cx));
        column
            .child(labelled(super::acts::gated(row.id(SharedString::from(format!("answers:{key}"))), self.off_shown_to("/sessions/plan/approve", cx)), Role::Toolbar, "Answers"))
            .into_any_element()
    }
}
