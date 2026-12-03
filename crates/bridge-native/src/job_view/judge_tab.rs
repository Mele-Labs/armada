//! The Judge of the whole Job (`JudgeTab.tsx`), a tab of the top pane: the toolbelt's Judge and its key
//! open it, or bring it forward, as Electron's `JudgeAct` shows the Judge layer. At its foot, what
//! judging is and a box that asks; above that, each judge's reading under its judge's name, with what was
//! asked and how the reading stands: its shape while it reads, why it failed, or its notes. A clean reading says so.
//!
//! The tab's × shuts it; nothing else does, as a tab in Electron is closed by its ×.

use gpui::{div, prelude::*, Animation, AnimationExt, AnyElement, Context, Entity, FontWeight, Role, SharedString, Subscription, Window};
use gpui_component::input::{InputEvent, Textarea, TextareaState};
use ipc::{AskJudge, JudgeArtifact, JudgeKind, JudgeReading, JudgeState, SessionId, SessionRecord};

use super::acts::{Answer, SHEET};
use super::judge::{how_of, judged_said, press_of, press_of_all, Pinned, Press};
use super::rows::{glyph, Size};
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look};

/// Where the whole Job's notes and refusals are kept on the page's cards.
const KEY: &str = "job";

/// The tab's box while it is open on a Job, and what Enter in it does.
pub(super) struct JudgePane {
    area: Entity<TextareaState>,
    /// What was asked in this frame, read until Fleet's reading of it arrives.
    asked: Option<String>,
    /// The id of the judge type chosen, which the tab keeps while it is open.
    pub(super) chosen: String,
    /// The row of judge types, one stop for Tab where ← and → move the choice.
    pub(super) chips: gpui::FocusHandle,
    _enter: Subscription,
}

/// Each judge's reading of the whole Job, going or kept: Fleet keeps one a judge type, in the order of the judges' names.
pub(super) fn whole_readings<'a>(record: &'a SessionRecord, job: &str) -> Vec<&'a JudgeReading> {
    super::judge::readings_of(record, JudgeKind::Job, job)
}

/// One judge's part of the tab: its reading, or none yet where it was just asked.
struct Section<'a> {
    judge: String,
    name: String,
    reading: Option<&'a JudgeReading>,
    going: bool,
}

impl JobView {
    /// Where the judges of the whole Job stand together, and the words that name each judge's reading.
    fn whole_state(&self, id: &SharedString, cx: &gpui::App) -> (Press, String) {
        let ask = "Send a judge to read it".to_string();
        let Some(record) = self.record(id, cx) else { return (Press::Idle, ask) };
        let Some(page) = self.pages.get(id) else { return (Press::Idle, ask) };
        let readings = whole_readings(record, id);
        let judging = super::judge::judging_in(page.cards.answers.get(&format!("judge:{KEY}")), &readings);
        let each: Vec<Press> = readings.iter().map(|one| press_of(Some(*one), false, |note| how_of(page, one, note).is_none())).collect();
        let state = if judging { Press::Reading } else { press_of_all(&each) };
        let said = match (state, readings.as_slice()) {
            (Press::Reading, _) => "Judge reading".to_string(),
            (_, []) => ask,
            (Press::Failed, [one]) => one.failed.clone().unwrap_or(ask),
            (state, [one]) => judged_said(state, one),
            (_, all) => all.iter().zip(&each).map(|(one, state)| judged_said(*state, one)).collect::<Vec<_>>().join(". "),
        };
        (state, said)
    }

    /// The tab's parts, one a judge: each judge's reading, then the judge just asked where it has none yet.
    fn sections<'a>(&'a self, id: &SharedString, cx: &'a gpui::App) -> Vec<Section<'a>> {
        let Some(page) = self.pages.get(id) else { return Vec::new() };
        let readings = self.record(id, cx).map(|record| whole_readings(record, id)).unwrap_or_default();
        let answer = page.cards.answers.get(&format!("judge:{KEY}"));
        let asked = match answer {
            Some(Answer::Judging { judge, .. }) if super::judge::judging_in(answer, &readings) => Some(judge.clone()),
            _ => None,
        };
        let mut all: Vec<Section<'a>> = readings
            .iter()
            .map(|one| {
                let judge = crate::judge_types::judge_of(one).to_string();
                let going = one.state == JudgeState::Reading || asked.as_deref() == Some(judge.as_str());
                Section { name: crate::judge_types::name_of(one), judge, reading: Some(*one), going }
            })
            .collect();
        if let Some(judge) = asked.filter(|asked| !all.iter().any(|one| one.judge == *asked)) {
            let listed = match self.judge_list(cx) {
                Some(Ok(list)) => list.iter().find(|one| one.id == judge).map(|one| one.name.clone()),
                _ => None,
            };
            all.push(Section { name: listed.unwrap_or_else(|| crate::judge_types::titled(&judge)), judge, reading: None, going: true });
        }
        all
    }

    /// The toolbelt's Judge: a balance that reads the judges' state, as `JudgeAct` draws it.
    pub(super) fn judge_act(&self, id: &SharedString, look: &Look, cx: &Context<Self>) -> AnyElement {
        let (state, said) = self.whole_state(id, cx);
        let mark = match state {
            Press::Reading => glyph(look, "circle-dot", Size::Mark, look.color(token::STEP_RUNNING))
                .with_animation("whole-judge-reading", Animation::new(look.duration(token::DURATION_PULSE)).repeat().with_easing(gpui::pulsating_between(0.4, 1.)), |mark, delta| mark.opacity(delta))
                .into_any_element(),
            Press::Clean => glyph(look, "circle-check", Size::Mark, look.color(token::STEP_ADVANCED)).into_any_element(),
            _ => glyph(look, "scale", Size::Mark, look.color(token::FG_SUBTLE)).into_any_element(),
        };
        labelled(
            div()
                .id("act-judge")
                .relative()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(look.length(token::H_CONTROL))
                .rounded(look.length(token::RADIUS_MD))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .tooltip(super::head::keyed_tip("judge", said.into()))
                .child(mark)
                .children((state == Press::Unread).then(|| {
                    div()
                        .absolute()
                        .top(look.length(token::SPACE_1))
                        .right(look.length(token::SPACE_1))
                        .size(look.length(token::SPACE_2))
                        .rounded_full()
                        .bg(look.color(token::STATUS_AWAITING_REVIEW))
                        .border(look.length(token::BORDER_WIDTH))
                        .border_color(look.color(token::BG_BASE))
                }))
                .on_click(cx.listener(|this, _, window, cx| this.open_judge_pane(window, cx))),
            Role::Button,
            "Judge",
        )
        .into_any_element()
    }

    /// Bring the Judge tab forward, or open it, and put the keys in its box.
    pub(super) fn open_judge_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.add_tab("judge", window, cx);
        if let Some(area) = self.shown.as_ref().and_then(|job| self.pages.get(job)).and_then(|page| page.judge.as_ref()).map(|pane| pane.area.clone()) {
            area.update(cx, |area, cx| area.focus(window, cx));
        }
    }

    /// The tab's box, made when the tab comes forward on a Job and kept while it stays open.
    pub(super) fn keep_judge(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        if self.pages.get(&job).is_some_and(|page| page.judge.is_some()) {
            return;
        }
        let box_key = format!("judge:{KEY}:Judge");
        let held = self.pages.get(&job).and_then(|page| page.cards.boxes.get(&box_key).cloned());
        let area = held.unwrap_or_else(|| cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 8).submit_on_enter(true)));
        let enter = cx.subscribe_in(&area, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.ask_whole(window, cx);
            }
        });
        if let Some(page) = self.pages.get_mut(&job) {
            page.cards.boxes.insert(box_key, area.clone());
            page.judge = Some(JudgePane { area, asked: None, chosen: crate::judge_types::DEFAULT.to_string(), chips: cx.focus_handle().tab_stop(true), _enter: enter });
        }
        self.judge_read(&job, cx);
        self.read_judge_types(window, cx);
        cx.notify();
    }

    /// The tab's ×: its box goes, so a reading's notes are read again when it next opens.
    pub(super) fn close_judge_tab(&mut self) {
        if let Some(page) = self.shown.as_ref().and_then(|id| self.pages.get_mut(id)) {
            page.judge = None;
        }
    }

    /// Ask the Judge of the whole Job. The pane reads as reading in this frame; Fleet's reading replaces it.
    fn ask_whole(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        if self.whole_state(&job, cx).0 == Press::Reading {
            return;
        }
        let Some(area) = self.pages.get(&job).and_then(|page| page.judge.as_ref()).map(|pane| pane.area.clone()) else { return };
        let prompt = area.read(cx).value().trim().to_string();
        area.update(cx, |area, cx| area.set_value("", window, cx));
        let title = self.record(&job, cx).map(|record| record.title.clone().unwrap_or_default()).filter(|title| !title.is_empty()).unwrap_or_else(|| "the Job".to_string());
        let judge = self.judge_asked_as(super::judge::Chips::Tab, cx);
        let asked = judge.clone().unwrap_or_else(|| crate::judge_types::DEFAULT.to_string());
        let held = self.record(&job, cx).and_then(|record| super::judge::readings_of(record, JudgeKind::Job, &job).into_iter().find(|one| crate::judge_types::judge_of(one) == asked)).map(|one| one.id.clone());
        let mark = format!("judge:{KEY}");
        if let Some(page) = self.pages.get_mut(&job) {
            page.cards.answers.insert(mark.clone(), Answer::Judging { judge: asked, held });
            page.cards.said.remove(KEY);
            if let Some(pane) = page.judge.as_mut() {
                pane.asked = Some(prompt.clone());
            }
        }
        cx.notify();
        let body = ipc::encode(&AskJudge { session_id: SessionId::carried(job.to_string()), artifact: JudgeArtifact { kind: JudgeKind::Job, id: job.to_string(), title }, prompt, judge })
            .map_err(|why| format!("{why:?}"));
        let back = job.clone();
        self.post_with(
            job,
            "/sessions/judge",
            body,
            move |this, why, cx| {
                if let Some(page) = this.pages.get_mut(&back) {
                    page.cards.answers.remove(&mark);
                    page.cards.said.insert(KEY.to_string(), why);
                }
                cx.notify();
            },
            window,
            cx,
        );
    }

    /// The tab's body: each judge's reading, and at its foot what judging is and the box.
    pub(super) fn pane_judge(&self, id: &SharedString, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let page = self.pages.get(id)?;
        let pane = page.judge.as_ref()?;
        let id = id.clone();
        let (state, _) = self.whole_state(&id, cx);
        // While the asking is this frame's, what was asked is what was just typed.
        let judging = matches!(page.cards.answers.get(&format!("judge:{KEY}")), Some(Answer::Judging { .. }));
        let asked_as = match page.cards.answers.get(&format!("judge:{KEY}")) {
            Some(Answer::Judging { judge, .. }) => Some(judge.as_str()),
            _ => None,
        };
        let refused = page.cards.said.get(KEY).cloned();
        let gate = look.color(token::KIND_GATE);
        let asked_line = |prompt: String| {
            let said = if prompt.is_empty() { "What did we miss?".to_string() } else { prompt };
            div()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_1))
                .child(div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child("Asked"))
                .child(div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(said)))
        };
        let said_line = |icon: Option<&'static str>, words: String, ink: gpui::Hsla| {
            div()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .text_size(look.length(token::TEXT_SM))
                .line_height(look.length(token::LEADING_SM))
                .text_color(ink)
                .children(icon.map(|icon| glyph(look, icon, Size::Mark, look.color(token::STEP_ADVANCED))))
                .child(SharedString::from(words))
                .into_any_element()
        };
        let pending = |judge: &str| {
            labelled(
                div().id(SharedString::from(format!("judge-pending-{judge}"))).flex().flex_col().gap(look.length(token::SPACE_2)).children([0.3, 0.9, 0.6].into_iter().enumerate().map(|(at, wide)| {
                    div()
                        .h(look.length(token::SPACE_3))
                        .w(gpui::relative(wide))
                        .rounded(look.length(token::RADIUS_SM))
                        .bg(look.color(token::FG_DEFAULT).opacity(0.07))
                        .with_animation(SharedString::from(format!("judge-pending-{judge}-{at}")), Animation::new(look.duration(token::DURATION_PULSE)).repeat().with_easing(gpui::pulsating_between(0.5, 1.)), |shape, at| shape.opacity(at))
                })),
                Role::Status,
                "Judge reading",
            )
            .into_any_element()
        };
        // Each judge's reading under its judge's name: its shape while it reads, why it failed, or its notes.
        // One judge alone takes no heading; the name only tells readings apart.
        let parts = self.sections(&id, cx);
        let alone = parts.len() == 1;
        let sections: Vec<AnyElement> = parts
            .into_iter()
            .map(|section| {
                let head = if section.going { format!("Judge reading as {}", section.name) } else { format!("Judged as {}", section.name) };
                let mine = judging && asked_as == Some(section.judge.as_str());
                let prompt = if mine { pane.asked.clone() } else { section.reading.map(|one| one.prompt.clone()) };
                let stands: Option<AnyElement> = if section.going {
                    Some(pending(&section.judge))
                } else {
                    section.reading.map(|one| match one.state {
                        JudgeState::Failed => said_line(None, one.failed.clone().unwrap_or_default(), look.color(token::STEP_FAILED)),
                        JudgeState::Done if one.notes.is_empty() => said_line(Some("circle-check"), "Nothing missed".to_string(), look.color(token::FG_DEFAULT)),
                        _ => Pinned::whole_job(SHEET, KEY, one)
                            .and_then(|at| self.notes_list(&at, at.whole(), "Notes from the judge".to_string(), page, look, cx))
                            .unwrap_or_else(|| div().into_any_element()),
                    })
                };
                labelled(
                    div()
                        .id(SharedString::from(format!("judge-pane-{}", section.judge)))
                        .flex()
                        .flex_col()
                        .gap(look.length(token::SPACE_3))
                        .when(!alone, |part| {
                            part.child(labelled(
                                div()
                                    .id(SharedString::from(format!("judge-pane-head-{}", section.judge)))
                                    .text_size(look.length(token::TEXT_SM))
                                    .line_height(look.length(token::LEADING_SM))
                                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                                    .text_color(look.color(token::FG_DEFAULT))
                                    .child(SharedString::from(head.clone())),
                                Role::Heading,
                                head.clone(),
                            ))
                        })
                        .children(prompt.map(asked_line))
                        .children(stands),
                    Role::Group,
                    head,
                )
                .into_any_element()
            })
            .collect();
        let reading_box = div()
            .id("judge-pane-reading")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_4))
            .children(sections)
            .children(refused.map(|why| super::acts::refusal(look, KEY, why)));
        let what = |words: &'static str| div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_MUTED)).child(words);
        let reading_now = state == Press::Reading;
        let send = labelled(
            div()
                .id("judge-pane-send")
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .h(look.length(token::H_CONTROL_SM))
                .px(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(gate)
                .bg(gate.opacity(0.22))
                .text_size(look.length(token::TEXT_SM))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .text_color(gate)
                .when(reading_now, |send| send.opacity(0.4))
                .when(!reading_now, |send| send.cursor_pointer().hover(|style| style.bg(gate.opacity(0.34))))
                .child(glyph(look, "send", Size::Small, gate))
                .child("Judge")
                .on_click(cx.listener(|this, _, window, cx| this.ask_whole(window, cx))),
            Role::Button,
            "Ask the Judge",
        );
        let field = labelled(
            div()
                .id("judge-pane-box")
                .key_context(crate::keymap::TEXT_BOX)
                .flex_1()
                .min_w_0()
                .text_size(look.length(token::TEXT_SM))
                .text_color(look.color(token::FG_DEFAULT))
                .child(Textarea::new(&pane.area).appearance(false).aria_label("Anything in particular?")),
            Role::TextInput,
            "Anything in particular?",
        );
        let composer = div()
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(gate)
            .bg(look.color(token::BG_SUNKEN))
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(look.length(token::SPACE_2))
                    .p(look.length(token::SPACE_2))
                    .rounded(look.length(token::RADIUS_LG))
                    .bg(gate.opacity(look.percent(token::STATUS_WASH)))
                    .child(field)
                    .child(send),
            );
        let foot = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .child(what("A Judge reads this Job once on the strongest model, read-only. It sees what you asked for, the work and the repository, and never the agent's account of it. A note reaches the agent only if you send it."))
            .child(what("Say what to look at in particular. Left empty, it looks for what was missed."))
            .children(self.judge_chips(KEY, super::judge::Chips::Tab, look, cx))
            .child(composer);
        Some(
            labelled(
                div().id("judge-pane").size_full().min_h_0().flex().flex_col().gap(look.length(token::SPACE_3)).p(look.length(token::SPACE_3)).child(reading_box).child(foot),
                Role::Region,
                "Judge",
            )
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::Role;

    use super::super::parts_fold::{drawn, drawn_like, redraw, rooted_job};

    #[gpui::test]
    fn the_judge_tab_draws_each_judges_reading_of_the_job_under_its_name(cx: &mut gpui::TestAppContext) {
        let (view, cx) = rooted_job(cx, "jobs-two-judges", "mock-03", gpui::size(gpui::px(1400.), gpui::px(900.)), |_| {});
        view.update_in(cx, |view, window, cx| view.open_judge_pane(window, cx));
        redraw(cx);
        let heads = drawn_like(cx, Role::Heading, "Judged as ");
        let at = |name: &str| heads.iter().position(|one| one == name);
        assert!(at("Judged as Adversarial").is_some(), "Adversarial's reading stands under its name: {heads:?}");
        assert!(at("Judged as Code").is_some(), "and Code's under its own: {heads:?}");
        assert!(at("Judged as Adversarial") < at("Judged as Code"), "in the order of the names");
        assert!(drawn(cx, Role::Group, "Finding: The plan names no test for the new state"), "Adversarial's note waits");
        assert_eq!(drawn_like(cx, Role::List, "Notes from the judge").len(), 1, "one list of notes: Code found nothing");
    }

    #[gpui::test]
    fn the_judge_tab_of_a_job_one_judge_read_draws_no_heading(cx: &mut gpui::TestAppContext) {
        let (view, cx) = rooted_job(cx, "jobs-two-judges", "mock-02", gpui::size(gpui::px(1400.), gpui::px(900.)), |_| {});
        view.update_in(cx, |view, window, cx| view.open_judge_pane(window, cx));
        redraw(cx);
        assert!(drawn_like(cx, Role::Heading, "Judge").iter().all(|one| !one.starts_with("Judged as ") && !one.starts_with("Judge reading as ")), "one judge takes no heading");
        assert!(drawn(cx, Role::Status, "Judge reading"), "its reading still stands");
    }
}
