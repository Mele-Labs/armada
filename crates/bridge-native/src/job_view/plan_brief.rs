//! The Brief at the head of the Plan tab, which it took in from the Spine (`BriefZone`): one line, the brief's first,
//! that a press, Enter or Space opens in place to the whole brief, how the Job started, and the tasks of his projects
//! the Job holds.

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, KeyDownEvent, Role, SharedString};
use ipc::{DeliveryChoice, ProjectRow, ProjectTaskState, SessionMode, SessionRow, SessionVoice, ThreadItem};

use super::rows::{glyph, tip, Size};
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look, Token};

/// The brief: his first message, or the message the Job was started with (`briefOf`).
fn brief_of(job: &ipc::SessionRecord, items: &[ThreadItem]) -> Option<String> {
    let sent = items.iter().find_map(|item| match item {
        ThreadItem::Row { row: SessionRow::Message { from: SessionVoice::You, text, .. } } => Some(text.clone()),
        _ => None,
    });
    let text = sent.or_else(|| job.hosted.as_ref().and_then(|hosted| hosted.start.as_ref()).and_then(|start| start.message.clone()))?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// How it started, each row only where it says something (`startedRows`).
fn started_rows(job: &ipc::SessionRecord) -> Vec<(&'static str, String)> {
    let from = job.started.as_ref();
    let hosted = job.hosted.as_ref();
    let delivery = from.and_then(|from| from.delivery).or_else(|| hosted.and_then(|hosted| hosted.start.as_ref()).and_then(|start| start.picked.as_ref()).map(|picked| picked.choice));
    let mode = from.and_then(|from| from.mode).or_else(|| hosted.map(|hosted| hosted.mode));
    let rows = [
        ("Workflow", from.and_then(|from| from.workflow.clone()).or_else(|| job.workflow_copy.as_ref().map(|work| work.name.clone()))),
        (
            "Delivery",
            delivery.map(|choice| {
                match choice {
                    DeliveryChoice::AutoLand => "Auto land",
                    DeliveryChoice::OpenPr => "Open PR only",
                    DeliveryChoice::KeepLocal => "Keep local",
                }
                .to_string()
            }),
        ),
        ("Model", from.and_then(|from| from.model.clone()).or_else(|| hosted.and_then(|hosted| hosted.model.clone()))),
        ("Effort", from.and_then(|from| from.effort.clone()).or_else(|| hosted.and_then(|hosted| hosted.effort.clone()))),
        (
            "Mode",
            mode.map(|mode| {
                match mode {
                    SessionMode::Ask => "Ask",
                    SessionMode::Auto => "Auto",
                    SessionMode::AcceptEdits => "Accept edits",
                    SessionMode::Plan => "Plan",
                }
                .to_string()
            }),
        ),
    ];
    rows.into_iter().filter_map(|(label, value)| value.filter(|value| !value.is_empty()).map(|value| (label, value))).collect()
}

/// A task of his projects the Job holds: its title, its project's name and its state (`useTasksHeld`).
struct Held {
    id: String,
    title: String,
    project: String,
    state: ProjectTaskState,
}

fn tasks_held(projects: &ipc::Projects, job: &str) -> Vec<Held> {
    let named = projects.projects.iter().map(|project| (project.name.as_str(), &project.rows)).chain(std::iter::once(("No project", &projects.loose)));
    named
        .flat_map(|(name, rows)| {
            rows.iter().filter_map(move |row| match row {
                ProjectRow::Task { id, title, state, held_by: Some(holder), .. } if holder.session_id == job => Some(Held { id: id.clone(), title: title.clone(), project: name.to_string(), state: *state }),
                _ => None,
            })
        })
        .collect()
}

/// A task's glyph, word and hue (`TaskChip`).
fn task_look(state: ProjectTaskState) -> (&'static str, &'static str, Token) {
    match state {
        ProjectTaskState::Open => ("circle-dashed", "Open", token::FG_MUTED),
        ProjectTaskState::Held => ("circle-dot", "In a Job", token::STATUS_RUNNING),
        ProjectTaskState::Asked => ("message-circle-question-mark", "Done?", token::STATUS_AWAITING_REVIEW),
        ProjectTaskState::Done => ("check", "Done", token::STEP_ADVANCED),
    }
}

impl JobView {
    /// The Brief, folded to its first line until a press, Enter or Space opens it; none where the Job has no brief.
    pub(super) fn plan_brief(&self, id: &SharedString, job: &ipc::SessionRecord, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let items: &[ThreadItem] = self.thread(id, cx).map_or(&[], |held| held.items.as_slice());
        let text = brief_of(job, items)?;
        let open = self.pages.get(id).is_some_and(|page| page.side.brief_open);
        let excerpt = (!open).then(|| div().flex_1().min_w_0().truncate().text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(text.lines().next().unwrap_or_default().to_string())));
        let line = div()
            .id("plan-brief")
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .min_h(look.length(token::H_ROW))
            .px(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(gpui::transparent_black())
            .text_size(look.length(token::TEXT_XS))
            .cursor_pointer()
            .focusable()
            .tab_stop(true)
            .hover(|style| style.bg(look.color(token::BG_HOVER)))
            .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
            .aria_expanded(open)
            .child(glyph(look, if open { "chevron-down" } else { "chevron-right" }, Size::Small, look.color(token::FG_SUBTLE)))
            .child(div().flex_none().font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(token::FG_MUTED)).child("Brief"))
            .children(excerpt)
            .on_click(cx.listener(|this, _, _, cx| this.brief_turn(cx)))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                let keys = &event.keystroke;
                if matches!(keys.key.as_str(), "enter" | "space") && !keys.modifiers.modified() {
                    cx.stop_propagation();
                    this.brief_turn(cx);
                }
            }));
        let body = open.then(|| self.brief_body(id, job, text, look, cx));
        Some(div().flex().flex_col().gap(look.length(token::SPACE_1)).child(labelled(line, Role::Button, "Brief")).children(body).into_any_element())
    }

    fn brief_turn(&mut self, cx: &mut Context<Self>) {
        if let Some(page) = self.shown.clone().and_then(|id| self.pages.get_mut(&id)) {
            page.side.brief_open = !page.side.brief_open;
        }
        cx.notify();
    }

    /// The Brief opened: the whole brief, how the Job started, and the tasks of his projects the Job holds.
    fn brief_body(&self, id: &SharedString, job: &ipc::SessionRecord, text: String, look: &Look, cx: &Context<Self>) -> AnyElement {
        let edge = look.length(token::BORDER_WIDTH);
        let row = |label: &'static str, value: AnyElement| {
            div()
                .flex()
                .items_baseline()
                .gap(look.length(token::SPACE_4))
                .child(div().flex_none().w(look.length(token::SPACE_12) + look.length(token::SPACE_4)).text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).text_color(look.color(token::FG_SUBTLE)).child(label))
                .child(div().flex_1().min_w_0().text_color(look.color(token::FG_DEFAULT)).child(value))
        };
        let mut rows: Vec<gpui::Div> = started_rows(job).into_iter().map(|(label, value)| row(label, SharedString::from(value).into_any_element())).collect();
        if let Some(by) = job.started.as_ref().and_then(|started| started.by.clone()) {
            let to = by.id.as_str().to_string();
            rows.push(row(
                "Started by",
                labelled(
                    div()
                        .id("brief-by")
                        .text_color(look.color(token::ACCENT))
                        .cursor_pointer()
                        .tab_index(0)
                        .hover(|style| style.underline())
                        .focus_visible(|style| style.border_1().border_color(look.color(token::ACCENT)))
                        .child(SharedString::from(by.title.clone()))
                        .on_click(cx.listener(move |this, _, _, cx| this.open_job(to.clone(), cx))),
                    Role::Link,
                    by.title.clone(),
                )
                .into_any_element(),
            ));
        }
        let started = (!rows.is_empty()).then(|| {
            labelled(div().id("brief-started").flex().flex_col().gap(look.length(token::SPACE_1)).pt(look.length(token::SPACE_2)).border_t(edge).border_color(look.color(token::BORDER_SUBTLE)).children(rows), Role::List, "How it started")
        });
        let projects = match &self.fleet {
            Some(fleet) => fleet.read(cx).held().projects.clone(),
            None => Some(crate::data_source::get().projects()),
        };
        let held = projects.map(|projects| tasks_held(&projects, id)).unwrap_or_default();
        let tasks = (!held.is_empty()).then(|| {
            let label = if held.len() == 1 { "Task" } else { "Tasks" };
            let chips: Vec<AnyElement> = held
                .iter()
                .map(|task| {
                    let (icon, word, ink) = task_look(task.state);
                    labelled(
                        div()
                            .id(SharedString::from(format!("task:{}", task.id)))
                            .flex()
                            .items_center()
                            .gap(look.length(token::SPACE_2))
                            .py(look.length(token::SPACE_1))
                            .px(look.length(token::SPACE_2))
                            .rounded(look.length(token::RADIUS_MD))
                            .child(labelled(div().id(SharedString::from(format!("task-state:{}", task.id))).flex_none().tooltip(tip(word)).child(glyph(look, icon, Size::Small, look.color(ink))), Role::Image, word))
                            .child(div().min_w_0().truncate().text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(task.title.clone())))
                            .child(div().flex_none().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(task.project.clone()))),
                        Role::Group,
                        format!("Task {}", task.title),
                    )
                    .into_any_element()
                })
                .collect();
            div()
                .flex()
                .items_baseline()
                .gap(look.length(token::SPACE_4))
                .child(div().flex_none().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).text_color(look.color(token::FG_SUBTLE)).child(label))
                .child(labelled(div().id("brief-tasks").flex_1().min_w_0().flex().flex_col().gap(look.length(token::SPACE_1)).children(chips), Role::List, label))
        });
        labelled(
            div()
                .id("plan-brief-body")
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_3))
                .pl(look.length(token::SPACE_4))
                .pr(look.length(token::SPACE_2))
                .pb(look.length(token::SPACE_2))
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_XS))
                .child(div().text_color(look.color(token::FG_DEFAULT)).whitespace_normal().child(SharedString::from(text)))
                .children(started)
                .children(tasks),
            Role::Group,
            "Brief",
        )
        .into_any_element()
    }
}
