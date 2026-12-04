//! A plan as one track: a hairline down the left, a step row for each group and a stop row where a group's
//! gate waits on him. The card he approves, the Plan tab it goes live in and a new version marked against the
//! last one all draw this track, so the plan reads the same before and after Approve.
//!
//! [`rows_of`] works out which rows the track holds and where each stands, from the plan Fleet served and
//! nothing else; the drawing only reads them.

use gpui::{canvas, div, prelude::*, Animation, AnimationExt, AnyElement, Bounds, Context, FontWeight, Hsla, KeyDownEvent, PathBuilder, Pixels, Role, SharedString, Stateful, Window};
use gpui::{point, px};
use ipc::{PlanChanges, PlanGate, PlanTaskState, ReadyState, SessionPlan, SessionPlanGroup, SessionRow, ThreadItem};

use std::rc::Rc;

use super::plan::task_look;
use super::plan_sketches::drawn_at;
use super::rows::{glyph, mono, tip, Size};
use super::spine::Offer;
use super::workflow::Work;
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look, Token};
use crate::parts::ring::ring_overlay;

/// What a stop asks of him, by the gate that holds the group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StopKind {
    Sketch,
    Walk,
    Page,
    Preview,
    Approve,
}

impl StopKind {
    /// The stop a group's gate puts in the track, or none where the gate waits on nobody.
    pub(super) fn of(group: &SessionPlanGroup) -> Option<StopKind> {
        Some(match group.gate {
            PlanGate::SketchApproved => StopKind::Sketch,
            PlanGate::WalkApproved => StopKind::Walk,
            PlanGate::DocumentApproved => StopKind::Page,
            PlanGate::YouApproved if group.preview => StopKind::Preview,
            PlanGate::YouApproved => StopKind::Approve,
            _ => return None,
        })
    }

    pub(super) fn glyph(self) -> &'static str {
        match self {
            StopKind::Sketch => "pencil",
            StopKind::Walk => "circle-play",
            StopKind::Page => "file-text",
            StopKind::Preview => "app-window",
            StopKind::Approve => "circle-check",
        }
    }

    pub(super) fn word(self) -> &'static str {
        match self {
            StopKind::Sketch => "Sketch",
            StopKind::Walk => "Walk",
            StopKind::Page => "Page",
            StopKind::Preview => "Preview",
            StopKind::Approve => "Approve",
        }
    }

    /// What its glyph's tooltip says it asks of him.
    fn asks(self) -> &'static str {
        match self {
            StopKind::Sketch => "Sketch to OK",
            StopKind::Walk => "Walk to press through",
            StopKind::Page => "Page to read",
            StopKind::Preview => "Preview to try",
            StopKind::Approve => "Yours to approve",
        }
    }
}

/// Where a step stands. Only a plan he approved has any step but `Open`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stand {
    Open,
    Now,
    Done,
}

/// Where a stop stands: waiting on him, the first of those, or approved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StopStand {
    Waiting,
    Next,
    Approved,
}

/// What the tests after a `checks_green` group are doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tests {
    Running,
    Passed,
    Failed,
}

impl Tests {
    /// Its glyph, its ink and what it says.
    pub(super) fn look(self) -> (&'static str, Token, &'static str) {
        match self {
            Tests::Running => ("shield-check", token::FG_SUBTLE, "tests running"),
            Tests::Passed => ("shield-check", token::STEP_ADVANCED, "tests passed"),
            Tests::Failed => ("shield-x", token::STEP_FAILED, "tests failed"),
        }
    }
}

/// A thing made for a stop, and what a press on it opens.
struct Made {
    glyph: &'static str,
    title: String,
    name: String,
    said: &'static str,
    opens: Opens,
}

enum Opens {
    Sketch(String),
    Walk(String),
    Ready(String),
}

/// One row of the track.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Row<'a> {
    Step { group: &'a SessionPlanGroup, stand: Stand, done: usize, total: usize },
    /// `before` is a stop ahead of its group, for the sketches the group names; otherwise it is the group's gate, after it.
    Stop { group: &'a SessionPlanGroup, kind: StopKind, stand: StopStand, before: bool },
    Shield { group: &'a SessionPlanGroup, tests: Tests },
    Landed,
}

/// A task that is finished by the agent's word or by an edit Fleet saw.
fn finished(state: PlanTaskState) -> bool {
    matches!(state, PlanTaskState::Done | PlanTaskState::HandedIn)
}

/// The rows of the track, in plan order. A plan not yet approved is all open steps and waiting stops.
pub(super) fn rows_of(plan: &SessionPlan, live: bool) -> Vec<Row<'_>> {
    let mut rows = Vec::new();
    let mut next_taken = false;
    for group in &plan.groups {
        let total = group.tasks.len();
        let done = group.tasks.iter().filter(|task| finished(task.state)).count();
        let stand = if !live {
            Stand::Open
        } else if total > 0 && done == total {
            Stand::Done
        } else if done > 0 || group.tasks.iter().any(|task| task.state == PlanTaskState::Working) {
            Stand::Now
        } else {
            Stand::Open
        };
        // The sketches a group names are looked at before it starts, and the plan's Approve settles them.
        if !group.sketches.is_empty() {
            rows.push(Row::Stop { group, kind: StopKind::Sketch, stand: if live { StopStand::Approved } else { StopStand::Waiting }, before: true });
        }
        rows.push(Row::Step { group, stand, done, total });
        if let Some(kind) = StopKind::of(group) {
            let stand = if live && group.gate_closed.is_some() {
                StopStand::Approved
            } else if live && !next_taken {
                next_taken = true;
                StopStand::Next
            } else {
                StopStand::Waiting
            };
            rows.push(Row::Stop { group, kind, stand, before: false });
        }
        if live && group.gate == PlanGate::ChecksGreen {
            let tests = if group.gate_closed.is_some() {
                Some(Tests::Passed)
            } else {
                group.gate_checks.as_ref().map(|checks| if checks.state == "running" { Tests::Running } else { Tests::Failed })
            };
            rows.extend(tests.map(|tests| Row::Shield { group, tests }));
        }
    }
    if live && plan.groups.iter().any(|group| group.gate == PlanGate::Merged && group.gate_closed.is_some()) {
        rows.push(Row::Landed);
    }
    rows
}

/// One group of the plan against what the last version said.
pub(super) struct Revised<'a> {
    pub group: &'a SessionPlanGroup,
    added_group: bool,
    renamed_group: Option<&'a str>,
    added: Vec<&'a str>,
    renamed: Vec<(&'a str, &'a str)>,
    moved: Vec<&'a str>,
    gone: Vec<&'a str>,
}

impl Revised<'_> {
    fn changed(&self) -> bool {
        self.added_group || self.renamed_group.is_some() || !(self.added.is_empty() && self.renamed.is_empty() && self.moved.is_empty() && self.gone.is_empty())
    }
}

pub(super) fn revised<'a>(plan: &'a SessionPlan, changes: &'a PlanChanges) -> Vec<Revised<'a>> {
    plan.groups
        .iter()
        .map(|group| {
            let has = |id: &str| group.tasks.iter().any(|task| task.id == id);
            Revised {
                group,
                added_group: changes.added.iter().any(|id| *id == group.id),
                renamed_group: changes.renamed.iter().find(|one| one.id == group.id).map(|one| one.from.as_str()),
                added: changes.added.iter().map(String::as_str).filter(|id| has(id)).collect(),
                renamed: changes.renamed.iter().filter(|one| has(&one.id)).map(|one| (one.id.as_str(), one.from.as_str())).collect(),
                moved: changes.moved.iter().map(|one| one.id.as_str()).filter(|id| has(id)).collect(),
                gone: changes.removed.iter().filter(|one| one.group == group.id).map(|one| one.text.as_str()).collect(),
            }
        })
        .collect()
}

/// What a track is drawn from and how it sits.
pub(super) struct Track<'a> {
    /// What every element's id of this track starts with, so two tracks on one screen share none.
    pub scope: String,
    pub plan: &'a SessionPlan,
    /// He approved the plan: the track moves with the work.
    pub live: bool,
    /// Set on a pending version that changed the one before: the rows are marked against it.
    pub changes: Option<&'a PlanChanges>,
    /// What the track sits on, which the glyph slots take so the hairline passes behind them.
    pub ground: Token,
}

/// What a track asks of its place.
pub(super) struct Hooks<'a> {
    /// Whether the row of this key has been pressed to the other state than it starts in.
    pub pressed: &'a dyn Fn(&str) -> bool,
    /// A press on a row: its key.
    pub flip: Rc<dyn Fn(&mut JobView, &str, &mut Context<JobView>)>,
    /// What stands on a step's row before its count: the chip of the Judge's notes on it.
    pub beside: &'a dyn Fn(&SessionPlanGroup) -> Option<AnyElement>,
    /// What stands under a step whatever its state: the sketches drawn for it and the Judge's notes on it.
    pub under: &'a dyn Fn(&SessionPlanGroup) -> Option<AnyElement>,
    /// Each step row has its menu, Teach, as the Spine's bands had: on the Plan tab.
    pub menu: bool,
}

/// The first sentence of a text, for a plan recorded before it had a headline.
pub(super) fn first_sentence(text: &str) -> String {
    let text = text.trim();
    let end = text
        .char_indices()
        .find(|(at, one)| matches!(one, '.' | '!' | '?') && text[at + one.len_utf8()..].chars().next().is_none_or(char::is_whitespace))
        .map_or(text.len(), |(at, one)| at + one.len_utf8());
    text[..end].lines().next().unwrap_or_default().trim().to_string()
}

/// A step's progress as a 16 px ring: an outline, an arc of what is done, or the disc of a finished step.
pub(super) fn progress(look: &Look, share: f32, done: bool, ground: Token) -> AnyElement {
    progress_sized(look, look.length(token::SPACE_4), share, done, ground)
}

/// The same ring at another size: the mini track on a Job's row draws it at a glyph's.
pub(super) fn progress_sized(look: &Look, side: Pixels, share: f32, done: bool, ground: Token) -> AnyElement {
    if done {
        return div()
            .flex_none()
            .size(side)
            .rounded_full()
            .bg(look.color(token::STEP_ADVANCED))
            .flex()
            .items_center()
            .justify_center()
            .child(glyph(look, "check", Size::Small, look.color(ground)).size(side * 0.75))
            .into_any_element();
    }
    let (outline, arc): (Hsla, Hsla) = (look.color(token::FG_SUBTLE), look.color(token::STEP_RUNNING));
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window, _| {
            let scale = f32::from(side) / 16.;
            let centre = bounds.center();
            let radius = 6. * scale;
            let on = |turn: f32| {
                let angle = turn * std::f32::consts::TAU;
                point(centre.x + px(radius * angle.sin()), centre.y - px(radius * angle.cos()))
            };
            let circle = |stroke: f32| {
                let mut whole = PathBuilder::stroke(px(stroke * scale));
                whole.move_to(point(centre.x + px(radius), centre.y));
                whole.arc_to(point(px(radius), px(radius)), px(0.), false, true, point(centre.x - px(radius), centre.y));
                whole.arc_to(point(px(radius), px(radius)), px(0.), false, true, point(centre.x + px(radius), centre.y));
                whole.close();
                whole.build()
            };
            if let Ok(path) = circle(1.5) {
                window.paint_path(path, outline);
            }
            if share >= 0.999 {
                if let Ok(path) = circle(2.) {
                    window.paint_path(path, arc);
                }
            } else if share > 0. {
                let mut part = PathBuilder::stroke(px(2. * scale));
                part.move_to(on(0.));
                part.arc_to(point(px(radius), px(radius)), px(0.), share > 0.5, true, on(share));
                if let Ok(path) = part.build() {
                    window.paint_path(path, arc);
                }
            }
        },
    )
    .flex_none()
    .size(side)
    .into_any_element()
}

/// A press and the Enter or Space that does the same, on a row that takes the keys.
fn pressed(element: Stateful<gpui::Div>, look: &Look, cx: &Context<JobView>, act: impl Fn(&mut JobView, &mut Context<JobView>) + 'static) -> Stateful<gpui::Div> {
    let act = Rc::new(act);
    let by_key = act.clone();
    element
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .hover(|style| style.bg(look.color(token::BG_HOVER)))
        .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
        .on_click(cx.listener(move |this, _, _, cx| act(this, cx)))
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _: &mut Window, cx| {
            let key = &event.keystroke;
            if matches!(key.key.as_str(), "enter" | "space") && !key.modifiers.modified() {
                cx.stop_propagation();
                by_key(this, cx);
            }
        }))
}

impl JobView {
    /// The track, drawn.
    pub(super) fn plan_track(&self, track: Track<'_>, hooks: Hooks<'_>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let marked = track.changes.map(|changes| (revised(track.plan, changes), changes));
        let mut rows: Vec<AnyElement> = Vec::new();
        for row in rows_of(track.plan, track.live) {
            rows.push(match row {
                Row::Step { group, stand, done, total } => {
                    let against = marked.as_ref().and_then(|(all, _)| all.iter().find(|one| one.group.id == group.id));
                    self.step_row(&track, &hooks, group, stand, done, total, marked.is_some().then_some(against).flatten(), look, cx)
                }
                Row::Stop { group, kind, stand, before } => self.stop_row(&track, &hooks, group, kind, stand, before, marked.is_some(), look, cx),
                Row::Shield { group, tests } => self.shield_row(&track, &hooks, group, tests, look, cx),
                Row::Landed => self.landed_row(&track, look),
            });
        }
        if let Some((_, changes)) = &marked {
            for gone in changes.removed.iter().filter(|one| !track.plan.groups.iter().any(|group| group.id == one.group)) {
                rows.push(self.gone_row(&track, &gone.group, &gone.text, look));
            }
        }
        // The hairline runs through the middle of the glyph slots, behind them.
        let line = div().absolute().top(look.length(token::SPACE_3)).bottom(look.length(token::SPACE_3)).left(slot_centre(look)).w(look.length(token::BORDER_WIDTH)).bg(look.color(token::BORDER_DEFAULT));
        labelled(
            div().id(SharedString::from(format!("track:{}", track.scope))).relative().flex().flex_col().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).gap(look.length(token::BORDER_WIDTH)).child(line).children(rows),
            Role::List,
            "Plan",
        )
        .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn step_row(&self, track: &Track<'_>, hooks: &Hooks<'_>, group: &SessionPlanGroup, stand: Stand, done: usize, total: usize, against: Option<&Revised<'_>>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let id = format!("{}:step:{}", track.scope, group.id);
        let revising = track.changes.is_some();
        let changed = against.is_some_and(Revised::changed);
        // A group a new version changed shows what changed; any other opens on a press.
        let flipped = (hooks.pressed)(&id);
        let open = changed != flipped;
        let count = match stand {
            Stand::Open => total.to_string(),
            Stand::Now | Stand::Done => format!("{done} of {total}"),
        };
        let now = (stand == Stand::Now).then(|| group.tasks.iter().find(|task| task.state == PlanTaskState::Working)).flatten();
        let title_ink = if stand == Stand::Done { token::FG_MUTED } else { token::FG_DEFAULT };
        let slot = div()
            .id(SharedString::from(format!("{id}:ring")))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(slot_side(look))
            .rounded_full()
            .bg(look.color(track.ground))
            .tooltip(tip(match stand {
                Stand::Open => "Open",
                Stand::Now => "Working",
                Stand::Done => "Done",
            }))
            .child(progress(look, if total == 0 { 0. } else { done as f32 / total as f32 }, stand == Stand::Done, track.ground));
        let mark = against.and_then(|one| {
            if one.added_group {
                Some(("plus", token::STEP_ADVANCED, "Added"))
            } else if one.renamed_group.is_some() {
                Some(("pencil", token::STEP_RUNNING, "Renamed"))
            } else {
                None
            }
        });
        let title = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(div().text_color(look.color(title_ink)).child(SharedString::from(group.title.clone())))
            .children(against.and_then(|one| one.renamed_group).map(|from| div().text_color(look.color(token::FG_MUTED)).line_through().child(SharedString::from(from.to_string()))))
            .children(now.map(|task| {
                div()
                    .text_size(look.length(token::TEXT_2XS))
                    .line_height(look.length(token::LEADING_2XS))
                    .text_color(look.color(token::FG_MUTED))
                    .child(SharedString::from(format!("Now: {}", task.text)))
            }));
        let row = div()
            .id(SharedString::from(id.clone()))
            .relative()
            .border(look.length(token::BORDER_WIDTH))
            .border_color(gpui::transparent_black())
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .pl(look.length(token::SPACE_1))
            .pr(look.length(token::SPACE_2))
            .py(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_MD))
            .when(stand == Stand::Now, |row| row.bg(look.color(token::STEP_RUNNING).opacity(0.07)))
            .child(slot)
            .child(title)
            .children(mark.map(|(icon, ink, said)| {
                div().id(SharedString::from(format!("{id}:mark:{said}"))).flex_none().tooltip(tip(said)).child(glyph(look, icon, Size::Small, look.color(ink)))
            }))
            .children((hooks.beside)(group))
            .child(div().flex_none().whitespace_nowrap().text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(count)))
            .when(stand == Stand::Now, |row| row.child(ring_overlay(look, SharedString::from(format!("{id}:busy")), look.length(token::RADIUS_MD), look.color(token::STEP_RUNNING))));
        let row = if hooks.menu {
            let teach = match stand {
                Stand::Done => "done",
                Stand::Now => "now",
                Stand::Open => "next",
            };
            let title = SharedString::from(group.title.clone());
            self.row_menu(row, &id, Role::Button, title.clone(), title, teach, Offer::None, cx)
        } else {
            row
        };
        let flip = hooks.flip.clone();
        let key = id.clone();
        let row = pressed(row, look, cx, move |this, cx| flip(this, &key, cx));
        let row = labelled(row, Role::Button, group.title.clone());
        // The group's questions and decisions read under its goal: inside the body when it is open, under the row when it is shut.
        let phase = self.plan_phase(track, group, look, cx);
        let (body, phase) = if open {
            (Some(self.step_body(track, group, against, phase, look)), None)
        } else {
            (None, phase.map(|phase| div().pl(text_start(look)).pr(look.length(token::SPACE_2)).pb(look.length(token::SPACE_1)).child(phase)))
        };
        let under = (hooks.under)(group).map(|under| div().pl(text_start(look)).child(under));
        div()
            .flex()
            .flex_col()
            .when(revising && !changed, |column| column.opacity(0.55))
            .child(row)
            .children(body)
            .children(phase)
            .children(under)
            .into_any_element()
    }

    /// What a step opens to: what it gives, its questions and decisions, its tasks with their marks, and who does it and where
    /// it lands.
    fn step_body(&self, track: &Track<'_>, group: &SessionPlanGroup, against: Option<&Revised<'_>>, phase: Option<AnyElement>, look: &Look) -> AnyElement {
        let lands = match &group.lands_in.pull_request {
            Some(pr) => format!("{} #{}", group.lands_in.label, pr.number),
            None => group.lands_in.label.clone(),
        };
        let mut facts = vec![group.agent.clone()];
        if !group.paths.is_empty() {
            facts.push(group.paths.join(", "));
        }
        facts.push(lands);
        let marks = |id: &str| -> Option<(&'static str, Token, &'static str)> {
            let one = against?;
            if one.added.contains(&id) {
                Some(("plus", token::STEP_ADVANCED, "Added"))
            } else if one.renamed.iter().any(|(task, _)| *task == id) {
                Some(("pencil", token::STEP_RUNNING, "Renamed"))
            } else if one.moved.contains(&id) {
                Some(("move-right", token::STEP_RUNNING, "Moved"))
            } else {
                None
            }
        };
        let tasks = group.tasks.iter().map(|task| {
            let (icon, ink, said) = task_look(task.state);
            let mark = marks(&task.id);
            let from = against.and_then(|one| one.renamed.iter().find(|(id, _)| *id == task.id)).map(|(_, from)| *from);
            let quiet = against.is_some() && mark.is_none();
            div()
                .flex()
                .items_start()
                .gap(look.length(token::SPACE_2))
                .text_color(look.color(if quiet { token::FG_SUBTLE } else if against.is_some() { token::FG_DEFAULT } else { token::FG_MUTED }))
                .children((track.changes.is_some()).then(|| {
                    div().flex_none().size(look.length(token::SPACE_3)).children(mark.map(|(icon, ink, said)| {
                        div().id(SharedString::from(format!("{}:task-mark:{}", track.scope, task.id))).tooltip(tip(said)).child(glyph(look, icon, Size::Small, look.color(ink)))
                    }))
                }))
                .child(div().id(SharedString::from(format!("{}:task:{}", track.scope, task.id))).flex_none().tooltip(tip(said)).child(glyph(look, icon, Size::Small, look.color(ink))))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .children(from.map(|from| div().line_through().child(SharedString::from(from.to_string()))))
                        .child(SharedString::from(task.text.clone())),
                )
        });
        let gone = against.into_iter().flat_map(|one| one.gone.iter()).map(|text| {
            div()
                .flex()
                .items_start()
                .gap(look.length(token::SPACE_2))
                .text_color(look.color(token::FG_MUTED))
                .child(div().flex_none().size(look.length(token::SPACE_3)).child(
                    div().id(SharedString::from(format!("{}:gone:{}:{text}", track.scope, group.id))).tooltip(tip("Removed")).child(glyph(look, "trash", Size::Small, look.color(token::STEP_FAILED))),
                ))
                .child(div().line_through().child(SharedString::from(text.to_string())))
        });
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .pl(text_start(look))
            .pr(look.length(token::SPACE_2))
            .pb(look.length(token::SPACE_1))
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_XS))
            .children(group.gives.clone().filter(|_| track.changes.is_none()).map(|gives| div().text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(gives))))
            .children(phase)
            .children(tasks)
            .children(gone)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(look.length(token::SPACE_1))
                    .font_family(mono(look))
                    .text_size(look.length(token::TEXT_2XS))
                    .line_height(look.length(token::LEADING_2XS))
                    .text_color(look.color(token::FG_SUBTLE))
                    .children(facts.iter().enumerate().map(|(at, fact)| {
                        div().whitespace_nowrap().child(SharedString::from(if at + 1 < facts.len() { format!("{fact} \u{b7}") } else { fact.clone() }))
                    })),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn stop_row(&self, track: &Track<'_>, hooks: &Hooks<'_>, group: &SessionPlanGroup, kind: StopKind, stand: StopStand, before: bool, revising: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let id = format!("{}:{}:{}", track.scope, if before { "sketch" } else { "stop" }, group.id);
        let approved = stand == StopStand::Approved;
        let ink = if approved { token::STEP_ADVANCED } else { token::YOU };
        let open = (hooks.pressed)(&id);
        // The stop the Job is held on says for how long, where it would say it is next.
        let held = track.plan.held.as_ref().filter(|held| track.live && !before && held.group == group.id && group.gate_closed.is_none()).and_then(|held| super::now::since(look, &id, held.since.as_str(), "Held on you for"));
        let meta = if approved {
            Some(("Approved", token::STEP_ADVANCED))
        } else if held.is_some() {
            None
        } else if stand == StopStand::Next {
            Some(("next for you", token::YOU))
        } else {
            None
        };
        let round = (kind == StopKind::Preview && !approved).then(|| if group.rounds >= 2 { format!("\u{21bb} round {}", group.rounds) } else { "\u{21bb}".to_string() });
        let slot = div()
            .id(SharedString::from(format!("{id}:glyph")))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(slot_side(look))
            .rounded_full()
            .bg(look.color(track.ground))
            .tooltip(tip(if approved { format!("{}, approved", kind.word()) } else { kind.asks().to_string() }))
            .child(glyph(look, kind.glyph(), Size::Small, look.color(ink)));
        let meta_ink = meta.map_or(token::FG_SUBTLE, |(_, ink)| ink);
        let right = match (meta, round) {
            (Some((said, _)), Some(round)) if stand == StopStand::Next => Some(format!("{round}  {said}")),
            (Some((said, _)), _) => Some(said.to_string()),
            (None, round) => round,
        };
        let row = div()
            .id(SharedString::from(id.clone()))
            .relative()
            .border(look.length(token::BORDER_WIDTH))
            .border_color(gpui::transparent_black())
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .pl(look.length(token::SPACE_1))
            .pr(look.length(token::SPACE_2))
            .py(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_MD))
            .when(stand == StopStand::Next, |row| {
                // The tint breathes: its own layer, so the words over it stay as they are.
                let tint = look.color(token::YOU).opacity(0.12);
                row.child(div().absolute().inset_0().rounded(look.length(token::RADIUS_MD)).with_animation(
                    SharedString::from(format!("{id}:breathe")),
                    Animation::new(look.duration(token::DURATION_PULSE) * 2).repeat().with_easing(gpui::pulsating_between(0.3, 1.)).with_max_fps(20.),
                    move |layer, at| layer.bg(tint).opacity(at),
                ))
            })
            .child(slot)
            .child(div().flex_1().min_w_0().text_color(look.color(if approved { token::FG_MUTED } else { token::YOU })).child(kind.word()))
            .children(right.map(|said| div().flex_none().whitespace_nowrap().text_size(look.length(token::TEXT_2XS)).text_color(look.color(meta_ink)).child(SharedString::from(said))))
            .children(held);
        let flip = hooks.flip.clone();
        let key = id.clone();
        let named = format!("{}: {}", kind.word(), group.title);
        let looks = if before { None } else { group.look.clone() };
        let row = if looks.is_some() { labelled(pressed(row, look, cx, move |this, cx| flip(this, &key, cx)), Role::Button, named) } else { labelled(row, Role::ListItem, named) };
        let body = looks.filter(|_| open).map(|words| {
            div()
                .pl(text_start(look))
                .pr(look.length(token::SPACE_2))
                .pb(look.length(token::SPACE_1))
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_XS))
                .text_color(look.color(token::FG_MUTED))
                .child(SharedString::from(words))
        });
        let made = self.made_chips(track, group, kind, before, approved, &id, look, cx);
        div().flex().flex_col().when(revising, |column| column.opacity(0.55)).child(row).children(body).children(made).into_any_element()
    }

    /// What was made for a stop, as small chips under its row: each sketch a group names, or each walk shown for it. A press opens
    /// the thing in the Job. A stop with nothing made yet has none, and stays one line.
    #[allow(clippy::too_many_arguments)]
    fn made_chips(&self, track: &Track<'_>, group: &SessionPlanGroup, kind: StopKind, before: bool, approved: bool, id: &str, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let job = self.shown.clone()?;
        // Only the plan this Job holds: the sheet draws other Jobs' plans too, whose things this view does not hold.
        self.record(&job, cx)?.plan.as_ref().filter(|plan| std::ptr::eq(*plan, track.plan))?;
        let mut made: Vec<Made> = Vec::new();
        if before && kind == StopKind::Sketch {
            let first = track.plan.groups.iter().find(|one| !one.sketches.is_empty()).is_some_and(|one| one.id == group.id);
            let named = drawn_at(track.plan, Some(&group.id)).into_iter().chain(drawn_at(track.plan, None).into_iter().filter(|_| first));
            made.extend(named.map(|sketch| Made { glyph: "pencil", title: sketch.title.clone(), name: format!("Open sketch: {}", sketch.title), said: "Open the sketch", opens: Opens::Sketch(sketch.id.clone()) }));
        } else if !before && kind == StopKind::Walk {
            for row in self.thread_rows(&job, cx) {
                let SessionRow::Window { url, title, group: Some(of), .. } = row else { continue };
                if of != group.id {
                    continue;
                }
                let one = Made { glyph: "circle-play", name: format!("Open walk: {title}"), title, said: "Open the walk", opens: Opens::Walk(url.clone()) };
                match made.iter_mut().find(|held| matches!(&held.opens, Opens::Walk(other) if *other == url)) {
                    Some(held) => *held = one,
                    None => made.push(one),
                }
            }
        }
        if !before && kind == StopKind::Preview {
            // A Job has one open offer at a time. It stands on the stop that is next for him, else on the latest preview stop that has
            // had a round: the wire ties an offer to no group.
            let rows = rows_of(track.plan, track.live);
            let next = rows.iter().find_map(|row| match row {
                Row::Stop { group, kind: StopKind::Preview, stand: StopStand::Next, before: false } => Some(group.id.as_str()),
                _ => None,
            });
            let latest = || {
                rows.iter().rev().find_map(|row| match row {
                    Row::Stop { group, kind: StopKind::Preview, before: false, .. } if group.rounds > 0 => Some(group.id.as_str()),
                    _ => None,
                })
            };
            if next.or_else(latest) == Some(group.id.as_str()) {
                let offer = self.thread(&job, cx).and_then(|held| {
                    held.items.iter().rev().find_map(|item| match item {
                        ThreadItem::ReadyToTry(card) if card.state == ReadyState::Open => Some(card),
                        _ => None,
                    })
                });
                if let Some(card) = offer {
                    let title = Some(card.about.trim()).filter(|about| !about.is_empty()).unwrap_or(card.branch.as_str()).to_string();
                    made.push(Made { glyph: "app-window", name: format!("Open build: {title}"), title, said: "Open the build to try", opens: Opens::Ready(card.id.clone()) });
                }
            }
        }
        if made.is_empty() {
            return None;
        }
        let chips = made.into_iter().enumerate().map(|(at, one)| {
            let opens = one.opens;
            let act = Rc::new(move |this: &mut JobView, window: &mut Window, cx: &mut Context<JobView>| match &opens {
                Opens::Sketch(sketch) => {
                    let card = this.shown.clone().and_then(|job| {
                        this.thread(&job, cx).and_then(|held| {
                            held.items.iter().rev().find_map(|item| match item {
                                ThreadItem::Sketch(card) if card.sketch == *sketch => Some(card.id.clone()),
                                _ => None,
                            })
                        })
                    });
                    if let Some(card) = card {
                        if this.review_open() {
                            this.close_review(window, cx);
                        }
                        this.read_sketch(&card, &card, window, cx);
                    }
                }
                Opens::Walk(url) => {
                    if this.review_open() {
                        this.close_review(window, cx);
                    }
                    this.press_walk(url, window, cx);
                }
                Opens::Ready(card) => {
                    if this.review_open() {
                        this.close_review(window, cx);
                    }
                    if let Some(job) = this.shown.clone() {
                        this.open_ready_review(&job, card, window, cx);
                    }
                }
            });
            let by_key = act.clone();
            // A real chip in the stop's hue: its tint, its hairline and its ink.
            let ink = look.color(if approved { token::STEP_ADVANCED } else { token::YOU });
            let chip = div()
                .id(SharedString::from(format!("{id}:made:{at}")))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .min_w_0()
                .max_w_full()
                .px(look.length(token::SPACE_2))
                .rounded_full()
                .border(look.length(token::BORDER_WIDTH))
                .border_color(ink.opacity(0.4))
                .bg(ink.opacity(0.16))
                .text_size(look.length(token::TEXT_2XS))
                .line_height(look.length(token::LEADING_2XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .text_color(ink)
                .child(div().flex_none().child(glyph(look, one.glyph, Size::Small, ink)))
                .child(div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(SharedString::from(one.title)))
                .focusable()
                .tab_stop(true)
                .cursor_pointer()
                .hover(move |style| style.bg(ink.opacity(0.26)))
                .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                .tooltip(tip(one.said))
                .on_click(cx.listener(move |this, _, window, cx| act(this, window, cx)))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window: &mut Window, cx| {
                    let key = &event.keystroke;
                    if matches!(key.key.as_str(), "enter" | "space") && !key.modifiers.modified() {
                        cx.stop_propagation();
                        by_key(this, window, cx);
                    }
                }));
            labelled(chip, Role::Button, one.name).into_any_element()
        });
        Some(div().flex().flex_wrap().gap(look.length(token::SPACE_1)).pl(text_start(look)).pr(look.length(token::SPACE_2)).pb(look.length(token::SPACE_1)).children(chips).into_any_element())
    }

    /// The small shield row after a group whose gate is the tests going green. Failed, it opens on a
    /// press to the tests that hold the gate, as a step opens.
    fn shield_row(&self, track: &Track<'_>, hooks: &Hooks<'_>, group: &SessionPlanGroup, tests: Tests, look: &Look, cx: &Context<Self>) -> AnyElement {
        let id = format!("{}:tests:{}", track.scope, group.id);
        let (icon, ink, said) = tests.look();
        let row = div()
            .id(SharedString::from(id.clone()))
            .relative()
            .border(look.length(token::BORDER_WIDTH))
            .border_color(gpui::transparent_black())
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .pl(look.length(token::SPACE_1))
            .pr(look.length(token::SPACE_2))
            .py(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_MD))
            .child(
                div()
                    .id(SharedString::from(format!("{id}:glyph")))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(slot_side(look))
                    .rounded_full()
                    .bg(look.color(track.ground))
                    .tooltip(tip(said))
                    .child(glyph(look, icon, Size::Small, look.color(ink))),
            )
            .child(div().flex_1().text_size(look.length(token::TEXT_2XS)).text_color(look.color(ink)).child(said))
            .when(tests == Tests::Running, |row| row.child(ring_overlay(look, SharedString::from(format!("{id}:busy")), look.length(token::RADIUS_MD), look.color(token::STEP_RUNNING))));
        let Some(list) = (tests == Tests::Failed).then(|| JobView::failed_tests(group, &id, look)).flatten() else {
            return labelled(row, Role::ListItem, said).into_any_element();
        };
        let open = (hooks.pressed)(&id);
        let flip = hooks.flip.clone();
        let key = id.clone();
        let row = labelled(pressed(row, look, cx, move |this, cx| flip(this, &key, cx)), Role::Button, said);
        div().flex().flex_col().child(row).children(open.then(|| div().pl(text_start(look)).pr(look.length(token::SPACE_2)).child(list))).into_any_element()
    }

    /// The end of a track whose last pull request merged.
    fn landed_row(&self, track: &Track<'_>, look: &Look) -> AnyElement {
        let id = format!("{}:landed", track.scope);
        let row = div()
            .id(SharedString::from(id.clone()))
            .flex()
            .border(look.length(token::BORDER_WIDTH))
            .border_color(gpui::transparent_black())
            .items_center()
            .gap(look.length(token::SPACE_2))
            .pl(look.length(token::SPACE_1))
            .pr(look.length(token::SPACE_2))
            .py(look.length(token::SPACE_1))
            .child(
                div()
                    .id(SharedString::from(format!("{id}:glyph")))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(slot_side(look))
                    .rounded_full()
                    .bg(look.color(track.ground))
                    .tooltip(tip("Merged"))
                    .child(glyph(look, "git-merge", Size::Small, look.color(token::STEP_ADVANCED))),
            )
            .child(div().text_color(look.color(token::FG_MUTED)).child("Landed on main"));
        labelled(row, Role::ListItem, "Landed on main").into_any_element()
    }

    /// A group the new version took out, struck.
    fn gone_row(&self, track: &Track<'_>, group: &str, text: &str, look: &Look) -> AnyElement {
        let id = format!("{}:removed:{group}", track.scope);
        let row = div()
            .id(SharedString::from(id.clone()))
            .flex()
            .border(look.length(token::BORDER_WIDTH))
            .border_color(gpui::transparent_black())
            .items_center()
            .gap(look.length(token::SPACE_2))
            .pl(look.length(token::SPACE_1))
            .pr(look.length(token::SPACE_2))
            .py(look.length(token::SPACE_1))
            .text_color(look.color(token::FG_MUTED))
            .child(
                div()
                    .id(SharedString::from(format!("{id}:glyph")))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(slot_side(look))
                    .rounded_full()
                    .bg(look.color(track.ground))
                    .tooltip(tip("Removed"))
                    .child(glyph(look, "trash", Size::Small, look.color(token::STEP_FAILED))),
            )
            .child(div().line_through().child(SharedString::from(text.to_string())));
        labelled(row, Role::ListItem, format!("Removed: {text}")).into_any_element()
    }
}

/// One of a workflow's steps, as the track draws it for a Job with no plan.
pub(super) struct FlowRow {
    pub step: usize,
    pub name: String,
    pub stand: Stand,
    pub skipped: bool,
    /// Skip, or Undo on a skipped step: every step but the last, on a Job Fleet hosts.
    pub skip: bool,
    /// Jump here: a step to come, on a Job Fleet hosts.
    pub jump: bool,
}

impl JobView {
    /// A workflow's steps as the track, for a Job with no plan: the step it is at tinted and circled by the busy ring, a
    /// skipped step marked so. Each row's acts stand in fixed places at its end, Jump here then Skip or Undo, and take the
    /// keys in turn.
    pub(super) fn flow_track(&self, scope: &str, steps: &[FlowRow], ground: Token, look: &Look, cx: &Context<Self>) -> AnyElement {
        let rows = steps.iter().map(|one| {
            let id = format!("{scope}:flow:{}", one.step);
            let (said, ink) = match (one.skipped, one.stand) {
                (true, _) => ("Skipped", token::FG_SUBTLE),
                (false, Stand::Done) => ("Done", token::FG_MUTED),
                (false, Stand::Now) => ("Working", token::FG_DEFAULT),
                (false, Stand::Open) => ("Open", token::FG_DEFAULT),
            };
            let mark = if one.skipped { glyph(look, "skip-forward", Size::Small, look.color(token::FG_SUBTLE)).into_any_element() } else { progress(look, 0., one.stand == Stand::Done, ground) };
            let slot = div().id(SharedString::from(format!("{id}:ring"))).flex_none().flex().items_center().justify_center().size(slot_side(look)).rounded_full().bg(look.color(ground)).tooltip(tip(said)).child(mark);
            let jump = if one.jump { self.flow_act(&id, one.step, &one.name, Flow::Jump, look, cx) } else { act_place(look) };
            let skip = match (one.skip, one.skipped) {
                (true, true) => self.flow_act(&id, one.step, &one.name, Flow::Undo, look, cx),
                (true, false) => self.flow_act(&id, one.step, &one.name, Flow::Skip, look, cx),
                (false, _) => act_place(look),
            };
            let row = div()
                .id(SharedString::from(id.clone()))
                .relative()
                .border(look.length(token::BORDER_WIDTH))
                .border_color(gpui::transparent_black())
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .pl(look.length(token::SPACE_1))
                .pr(look.length(token::SPACE_1))
                .py(look.length(token::SPACE_1) / 2.)
                .rounded(look.length(token::RADIUS_MD))
                .when(one.stand == Stand::Now && !one.skipped, |row| row.bg(look.color(token::STEP_RUNNING).opacity(0.07)))
                .child(slot)
                .child(div().flex_1().min_w_0().truncate().text_color(look.color(ink)).child(SharedString::from(one.name.clone())))
                // Undo is worded, so Skip's place is as wide as Undo and the acts stay in their columns.
                .child(div().flex_none().flex().items_center().gap(look.length(token::SPACE_1)).child(jump).child(div().flex_none().w(look.length(token::SPACE_12) + look.length(token::SPACE_4)).flex().justify_end().child(skip)))
                .when(one.stand == Stand::Now && !one.skipped, |row| row.child(ring_overlay(look, SharedString::from(format!("{id}:busy")), look.length(token::RADIUS_MD), look.color(token::STEP_RUNNING))));
            let named = SharedString::from(format!("{}, {}", one.name, said.to_lowercase()));
            let teach = match one.stand {
                Stand::Done => "step-done",
                Stand::Now => "step-now",
                Stand::Open => "step-next",
            };
            let offer = if one.skip { Offer::Skip { step: one.step, skipped: one.skipped } } else { Offer::None };
            let row = self.row_menu(row, &id, Role::ListItem, named.clone(), SharedString::from(one.name.clone()), teach, offer, cx).focus_visible(|style| style.border_color(look.color(token::ACCENT)));
            labelled(row, Role::ListItem, named).into_any_element()
        });
        let line = div().absolute().top(look.length(token::SPACE_3)).bottom(look.length(token::SPACE_3)).left(slot_centre(look)).w(look.length(token::BORDER_WIDTH)).bg(look.color(token::BORDER_DEFAULT));
        labelled(
            div().id(SharedString::from(format!("track:{scope}"))).relative().flex().flex_col().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).gap(look.length(token::BORDER_WIDTH)).child(line).children(rows),
            Role::List,
            "Plan",
        )
        .into_any_element()
    }

    /// A plan's Job on a stepped workflow has no workflow rows to carry Skip, Undo and Jump here, so they stand on the
    /// head's line, after the picker: the step under way, tinted as the track tints it, then the acts for the next step to
    /// come by the track's own rules. A place held for each keeps the line from shifting, and the name is what gives way.
    pub(super) fn flow_head(&self, scope: &str, work: &Work, can: bool, look: &Look, cx: &Context<Self>) -> Vec<AnyElement> {
        let Some((at, name)) = work.at.and_then(|at| work.steps.get(at).map(|name| (at, name))) else { return Vec::new() };
        let id = format!("{scope}:head");
        let ring = look.color(token::STEP_RUNNING);
        let under = labelled(
            div()
                .id(SharedString::from(format!("{id}:step")))
                .flex()
                .flex_shrink(1.)
                .min_w_0()
                .px(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_MD))
                .bg(ring.opacity(0.07))
                .text_color(ring)
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .child(div().min_w_0().truncate().child(SharedString::from(name.clone()))),
            Role::Status,
            name.clone(),
        )
        .into_any_element();
        let next = at + 1;
        let last = work.steps.len().saturating_sub(1);
        let acts = work.steps.get(next).map(|to| {
            let skipped = work.skipped.contains(&next) && next != last;
            let jump = if can && !skipped { self.flow_act(&id, next, to, Flow::Jump, look, cx) } else { act_place(look) };
            let skip = match (can && next != last, skipped) {
                (true, true) => self.flow_act(&id, next, to, Flow::Undo, look, cx),
                (true, false) => self.flow_act(&id, next, to, Flow::Skip, look, cx),
                (false, _) => act_place(look),
            };
            div().flex_none().flex().items_center().gap(look.length(token::SPACE_1)).child(jump).child(div().flex_none().w(look.length(token::SPACE_12) + look.length(token::SPACE_4)).flex().justify_end().child(skip)).into_any_element()
        });
        std::iter::once(under).chain(acts).collect()
    }

    /// One of a step's acts, a small button a press, Enter or Space works. Skip is its glyph alone with the word in its
    /// tooltip; Undo is worded, so the way back reads without a hover.
    fn flow_act(&self, row: &str, step: usize, name: &str, act: Flow, look: &Look, cx: &Context<Self>) -> AnyElement {
        let (icon, said, word) = match act {
            Flow::Jump => ("corner-down-right", "Jump here", None),
            Flow::Skip => ("skip-forward", "Skip step", None),
            Flow::Undo => ("undo-2", "Undo skip", Some("Undo")),
        };
        let run = Rc::new(move |this: &mut JobView, window: &mut Window, cx: &mut Context<JobView>| match act {
            Flow::Jump => this.jump_step(step, window, cx),
            Flow::Skip => this.skip_step(step, true, window, cx),
            Flow::Undo => this.skip_step(step, false, window, cx),
        });
        let by_key = run.clone();
        let button = div()
            .id(SharedString::from(format!("{row}:{}", said.to_lowercase().replace(' ', "-"))))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .gap(look.length(token::SPACE_1))
            .h(look.length(token::H_CONTROL_SM))
            .min_w(look.length(token::H_CONTROL_SM))
            .when(word.is_some(), |button| button.px(look.length(token::SPACE_2)))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(gpui::transparent_black())
            .text_size(look.length(token::TEXT_XS))
            .text_color(look.color(token::FG_SUBTLE))
            .cursor_pointer()
            .focusable()
            .tab_stop(true)
            .hover(|style| style.bg(look.color(token::BG_HOVER)).text_color(look.color(token::FG_DEFAULT)))
            .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
            .tooltip(tip(said))
            .child(glyph(look, icon, Size::Small, look.color(token::FG_SUBTLE)))
            .children(word)
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                run(this, window, cx);
            }))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                let key = &event.keystroke;
                if matches!(key.key.as_str(), "enter" | "space") && !key.modifiers.modified() {
                    cx.stop_propagation();
                    by_key(this, window, cx);
                }
            }));
        labelled(button, Role::Button, format!("{said}: {name}")).into_any_element()
    }
}

/// A step's act, on the Plan tab's workflow track.
#[derive(Clone, Copy)]
enum Flow {
    Jump,
    Skip,
    Undo,
}

/// An act's place where the row offers none, so the acts line up down the track.
fn act_place(look: &Look) -> AnyElement {
    div().flex_none().w(look.length(token::H_CONTROL_SM)).into_any_element()
}

/// The side of the square a glyph sits in, a little over the 16 px ring so a row's text lines up.
fn slot_side(look: &Look) -> Pixels {
    look.length(token::SPACE_4) + look.length(token::SPACE_1)
}

/// Where a row's words start: past its border, padding, glyph slot and gap, so what opens under a row lines up with it.
pub(super) fn text_start(look: &Look) -> Pixels {
    look.length(token::SPACE_1) + look.length(token::BORDER_WIDTH) + slot_side(look) + look.length(token::SPACE_2)
}

/// Where the hairline runs: the middle of the glyph slots.
fn slot_centre(look: &Look) -> Pixels {
    look.length(token::SPACE_1) + look.length(token::BORDER_WIDTH) + slot_side(look) / 2.
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job_view::parts_fold::{drawn, drawn_like, redraw, rooted_job, rooted_job_with};
    use gpui::size;

    fn plan_of(job: &str) -> SessionPlan {
        crate::mock::jobs("plan-track").expect("the fixture decodes").into_iter().find(|one| one.id.as_str() == job).and_then(|one| one.plan).expect("the Job holds a plan")
    }

    /// Each row as one word: what it is, which group, where it stands.
    fn shape(plan: &SessionPlan, live: bool) -> Vec<String> {
        rows_of(plan, live)
            .into_iter()
            .map(|row| match row {
                Row::Step { group, stand, done, total } => format!("step:{}:{stand:?}:{done}/{total}", group.id),
                Row::Stop { group, kind, stand, before } => format!("{}:{kind:?}:{}:{stand:?}", if before { "before" } else { "stop" }, group.id),
                Row::Shield { group, tests } => format!("tests:{}:{tests:?}", group.id),
                Row::Landed => "landed".to_string(),
            })
            .collect()
    }

    fn press(cx: &mut gpui::VisualTestContext, role: Role, name: &str) {
        let at = cx
            .update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name).map(|one| one.bounds.center()))
            .unwrap_or_else(|| panic!("{name} was not drawn"));
        cx.simulate_click(at, gpui::Modifiers::none());
        redraw(cx);
    }

    fn open_sheet(view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext) {
        cx.update(|window, cx| view.update(cx, |view, cx| view.open_review(window, cx)));
        redraw(cx);
        assert!(view.read_with(cx, |view, _| view.review_open()), "the sheet is open");
    }

    /// Whether the window drew `name` with `role` inside the dialog `Review`.
    fn in_sheet(cx: &mut gpui::VisualTestContext, role: Role, name: &str) -> bool {
        cx.update(|window, cx| {
            let book = cx.global::<crate::labels::LabelBook>();
            let id = window.window_handle().window_id();
            let Some(sheet) = book.find(id, Role::Dialog, "Review").map(|one| one.bounds) else { return false };
            // Inside the sheet, not the Needs you card it covers.
            book.drawn(id).iter().any(|one| one.role == role && one.name.as_ref() == name && sheet.contains(&one.bounds.center()) && one.path.iter().any(|outer| outer == "Review"))
        })
    }

    #[test]
    fn a_groups_sketches_stand_as_a_stop_before_it_and_its_gate_as_a_stop_after() {
        assert_eq!(
            shape(&plan_of("plan-tr-1"), false),
            [
                "before:Sketch:g1:Waiting",
                "step:g1:Open:0/4",
                "stop:Walk:g1:Waiting",
                "step:g2:Open:0/3",
                "step:g3:Open:0/2",
                "stop:Preview:g3:Waiting",
            ],
            "the sketches ahead of their group, its walk gate after it, and no stop for a gate that waits on nobody"
        );
    }

    #[test]
    fn a_live_plan_rings_what_is_done_marks_the_step_under_way_and_names_the_next_stop_for_him() {
        assert_eq!(
            shape(&plan_of("plan-tr-2"), true),
            [
                "before:Sketch:g1:Approved",
                "step:g1:Done:4/4",
                "stop:Walk:g1:Approved",
                "step:g2:Now:2/3",
                "step:g3:Open:0/2",
                "stop:Preview:g3:Next",
            ],
            "a finished group is Done, the one with a task working is Now, and the first gate still open is next for him"
        );
        let shields = shape(&plan_of("plan-tr-3"), true);
        assert_eq!(shields.iter().filter(|row| row.starts_with("tests:")).count(), 2, "a Checks gate draws its tests: {shields:?}");
        assert_eq!(shape(&plan_of("plan-tr-4"), true).last().map(String::as_str), Some("landed"), "a merged pull request ends the track");
    }

    #[test]
    fn a_new_version_marks_the_groups_it_changed_and_leaves_the_rest_to_dim() {
        let plan = plan_of("plan-tr-5");
        let changes = plan.changes.clone().expect("the second version carries what changed");
        let all = revised(&plan, &changes);
        let by = |id: &str| all.iter().find(|one| one.group.id == id).unwrap_or_else(|| panic!("no group {id}"));
        assert!(by("g1").changed() && by("g2").changed(), "the groups with a renamed, removed or added task are marked");
        assert!(!by("g3").changed(), "a group it left alone is not, and so draws dimmed");
        assert_eq!(by("g2").added, ["t10"], "an added task");
        assert_eq!(by("g1").renamed, [("t2", "Add Resume to paused rows")], "a renamed task keeps what it was called");
        assert_eq!(by("g1").gone, ["Keep a paused row in its place"], "a removed task stands struck in its group");
    }

    #[gpui::test]
    fn a_group_the_new_version_took_out_stands_struck_in_the_track(cx: &mut gpui::TestAppContext) {
        let (view, cx) = rooted_job(cx, "plan-track", "plan-tr-5", size(px(1440.), px(900.)), |jobs| {
            let job = jobs.iter_mut().find(|one| one.id.as_str() == "plan-tr-5").expect("the fixture has it");
            let changes = job.plan.as_mut().and_then(|plan| plan.changes.as_mut()).expect("changes");
            changes.removed.push(ipc::PlanRemoved { group: "g9".into(), text: "Docs for the Paused list".into() });
        });
        open_plan(&view, cx);
        assert!(drawn(cx, Role::ListItem, "Removed: Docs for the Paused list"), "the removed group stands in the track: {:?}", drawn_like(cx, Role::ListItem, ""));
        assert!(drawn(cx, Role::Button, "Pause and Resume on the row"), "beside the groups that stay");
    }

    #[gpui::test]
    fn an_approved_plan_folds_to_one_line_whose_press_opens_the_plan_tab(cx: &mut gpui::TestAppContext) {
        let (view, cx) = rooted_job(cx, "plan-track", "plan-tr-2", size(px(1440.), px(900.)), |_| {});
        assert!(drawn(cx, Role::Button, "Open plan"), "the card is one line");
        assert!(!drawn(cx, Role::Button, "Approve") && !drawn(cx, Role::Button, "Suggest") && !drawn(cx, Role::Button, "Not yet"), "with no answer left on it");
        assert!(!drawn(cx, Role::Button, "Fleet keeps a paused Job's slot"), "and the steps are not drawn in the thread");
        press(cx, Role::Button, "Open plan");
        assert!(drawn(cx, Role::List, "Plan"), "the Plan tab holds the track");
        assert!(drawn(cx, Role::Button, "Fleet keeps a paused Job's slot"), "its steps are in it");
        assert!(view.read_with(cx, |view, cx| view.record("plan-tr-2", cx).and_then(|record| record.plan.as_ref().map(|plan| plan.approved))).unwrap_or(false));
    }

    /// Whether the window drew `name` with `role` inside the Plan tab.
    fn in_plan_tab(cx: &mut gpui::VisualTestContext, role: Role, name: &str) -> bool {
        cx.update(|window, cx| {
            let book = cx.global::<crate::labels::LabelBook>();
            let id = window.window_handle().window_id();
            let Some(tab) = book.find(id, Role::Region, "Plan").map(|one| one.bounds) else { return false };
            book.drawn(id).iter().any(|one| one.role == role && one.name.as_ref() == name && tab.contains(&one.bounds.center()))
        })
    }

    /// The thread's plan card is gone: a waiting plan is a line in the thread and stands on the Needs you card, and the Plan
    /// tab draws it whole with the card's answers.
    #[gpui::test]
    fn a_waiting_plan_answers_only_approve_suggest_and_not_yet_on_the_plan_tab_and_in_the_sheet(cx: &mut gpui::TestAppContext) {
        let (view, cx) = rooted_job(cx, "plan-track", "plan-tr-1", size(px(1440.), px(900.)), |_| {});
        open_plan(&view, cx);
        for answer in ["Approve", "Suggest", "Not yet", "Judge plan"] {
            assert!(in_plan_tab(cx, Role::Button, answer), "the Plan tab offers {answer}");
        }
        for gone in ["Ask for changes", "Read it", "Details", "Show less"] {
            assert!(!in_plan_tab(cx, Role::Button, gone), "the Plan tab has no {gone}");
        }
        open_sheet(&view, cx);
        for answer in ["Approve", "Suggest", "Not yet", "Judge plan"] {
            assert!(in_sheet(cx, Role::Button, answer), "the sheet offers {answer} on the plan");
        }
        for gone in ["Ask for changes", "Read it", "Details", "Show less"] {
            assert!(!in_sheet(cx, Role::Button, gone), "the sheet has no {gone} on the plan");
        }
        assert!(in_sheet(cx, Role::List, "Plan"), "and it draws the same track as the card");
    }

    #[gpui::test]
    fn a_stop_names_the_sketches_the_walks_and_the_open_build_made_for_it(cx: &mut gpui::TestAppContext) {
        // The waiting plan, drawn whole on its Plan tab: the sketch ahead of its group and the walk shown for it.
        let (view, cx) = rooted_job(cx, "plan-track", "plan-tr-1", size(px(1440.), px(900.)), |_| {});
        open_plan(&view, cx);
        assert!(drawn(cx, Role::Button, "Open sketch: Pause button on a row"), "a chip for the sketch the group names");
        assert!(drawn(cx, Role::Button, "Open walk: Paused row and the Paused list"), "a chip for the walk shown for the group");
        assert!(drawn_like(cx, Role::Button, "Open build:").is_empty(), "no build is open on a plan that waits");
    }

    #[gpui::test]
    fn the_open_ready_to_try_stands_on_the_preview_stop_next_for_him(cx: &mut gpui::TestAppContext) {
        let (_, cx) = rooted_job(cx, "plan-track", "plan-tr-2", size(px(1440.), px(900.)), |_| {});
        press(cx, Role::Button, "Open plan");
        assert!(drawn(cx, Role::Button, "Open build: Pause a running Job from its row and resume it from the Paused list"), "a chip for the offer on the stop next for him: {:?}", drawn_like(cx, Role::Button, "Open"));
    }

    #[gpui::test]
    fn a_preview_stop_has_no_chip_without_an_offer(cx: &mut gpui::TestAppContext) {
        let (_, cx) = rooted_job_with(
            cx,
            "plan-track",
            "plan-tr-2",
            size(px(1440.), px(900.)),
            |_| {},
            |threads| {
                if let Some(held) = threads.get_mut("plan-tr-2") {
                    held.items.retain(|item| !matches!(item, ThreadItem::ReadyToTry(_)));
                }
            },
        );
        press(cx, Role::Button, "Open plan");
        assert!(drawn(cx, Role::Button, "Preview: Tests for pause and resume"), "the stop itself stands");
        assert!(drawn_like(cx, Role::Button, "Open build:").is_empty(), "with no offer there is no chip");
    }

    /// The Job's Plan tab, opened as + opens it.
    fn open_plan(view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext) {
        cx.update(|window, cx| view.update(cx, |view, cx| view.add_tab("plan", window, cx)));
        redraw(cx);
        assert!(drawn(cx, Role::Region, "Plan"), "the Plan tab is drawn");
    }

    /// The plan-tab scenario's Job 1: an approved plan on the feature workflow, hosted by Fleet, a Checks gate that failed, and
    /// a Preview stop next for him.
    const TAB_JOB: &str = "plan-tab-1";

    #[gpui::test]
    fn the_failed_tests_row_opens_to_its_tests_on_the_plan_tab_and_folds_again(cx: &mut gpui::TestAppContext) {
        let (view, cx) = rooted_job(cx, "plan-tab", TAB_JOB, size(px(1440.), px(900.)), |_| {});
        open_plan(&view, cx);
        assert!(drawn(cx, Role::Button, "tests failed"), "the row says the tests failed and takes a press");
        assert!(!drawn(cx, Role::List, "Tests"), "shut, it names no test");
        press(cx, Role::Button, "tests failed");
        assert!(drawn(cx, Role::List, "Tests"), "a press opens it to the tests that hold the gate");
        press(cx, Role::Button, "tests failed");
        assert!(!drawn(cx, Role::List, "Tests"), "and a second press folds it");
    }

    #[gpui::test]
    fn a_stop_the_job_is_held_on_says_how_long_it_has_held_him(cx: &mut gpui::TestAppContext) {
        let since = (chrono::Utc::now() - chrono::Duration::minutes(135)).to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let (view, cx) = rooted_job(cx, "plan-tab", TAB_JOB, size(px(1440.), px(900.)), |jobs| {
            let job = jobs.iter_mut().find(|one| one.id.as_str() == TAB_JOB).expect("the fixture has it");
            job.plan.as_mut().expect("a plan").held = Some(ipc::GateHeld { group: "g3".into(), since: ipc::Instant::carried(since) });
        });
        open_plan(&view, cx);
        assert_eq!(drawn_like(cx, Role::Image, "Held on you for: "), ["Held on you for: 2h 15m"], "the stop it waits on says for how long");
        assert!(drawn(cx, Role::Button, "Preview: Tests for pause and resume"), "and it is the preview stop");
    }

    #[gpui::test]
    fn a_stop_with_no_call_held_at_it_says_no_time(cx: &mut gpui::TestAppContext) {
        let (view, cx) = rooted_job(cx, "plan-tab", TAB_JOB, size(px(1440.), px(900.)), |_| {});
        open_plan(&view, cx);
        assert!(drawn(cx, Role::Button, "Preview: Tests for pause and resume"), "the stop stands");
        assert!(drawn_like(cx, Role::Image, "Held on you for").is_empty(), "with nothing held at it there is no time to give");
    }

    #[gpui::test]
    fn each_step_row_on_the_plan_tab_has_teach_in_its_menu(cx: &mut gpui::TestAppContext) {
        let (view, cx) = rooted_job(cx, "plan-tab", TAB_JOB, size(px(1440.), px(900.)), |_| {});
        open_plan(&view, cx);
        assert!(!drawn(cx, Role::MenuItem, "Teach"), "no menu is open");
        let at = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), Role::Button, "Fleet keeps a paused Job's slot").map(|one| one.bounds.center())).expect("the step row is drawn");
        cx.simulate_mouse_down(at, gpui::MouseButton::Right, gpui::Modifiers::none());
        cx.simulate_mouse_up(at, gpui::MouseButton::Right, gpui::Modifiers::none());
        redraw(cx);
        assert!(drawn(cx, Role::MenuItem, "Teach"), "a right press on a step opens its menu with Teach: {:?}", drawn_like(cx, Role::MenuItem, ""));
    }

    #[gpui::test]
    fn the_brief_stands_folded_at_the_head_of_the_plan_tab_and_a_press_opens_it(cx: &mut gpui::TestAppContext) {
        let (view, cx) = rooted_job(cx, "plan-tab", TAB_JOB, size(px(1440.), px(900.)), |_| {});
        open_plan(&view, cx);
        assert!(drawn(cx, Role::Button, "Brief"), "the brief is one line over the headline");
        assert!(!drawn(cx, Role::Group, "How it started"), "folded, it says nothing of how the Job started");
        press(cx, Role::Button, "Brief");
        assert!(drawn(cx, Role::Group, "Brief") && drawn(cx, Role::List, "How it started"), "a press opens the whole brief and how the Job started");
        press(cx, Role::Button, "Brief");
        assert!(!drawn(cx, Role::List, "How it started"), "and a second press folds it");
    }

    #[gpui::test]
    fn everything_made_folds_at_the_foot_of_the_plan_tab(cx: &mut gpui::TestAppContext) {
        let (view, cx) = rooted_job(cx, "plan-tab", TAB_JOB, size(px(1440.), px(900.)), |_| {});
        open_plan(&view, cx);
        assert!(drawn(cx, Role::Button, "Everything made"), "the list of what the Job made is one line at the foot");
        assert!(!drawn(cx, Role::Group, "Everything made"), "shut");
        press(cx, Role::Button, "Everything made");
        assert!(drawn(cx, Role::Group, "Everything made"), "a press opens it");
    }

    #[gpui::test]
    fn a_plan_waiting_on_him_draws_on_the_plan_tab_with_the_cards_answers(cx: &mut gpui::TestAppContext) {
        let (view, cx) = rooted_job(cx, "plan-track", "plan-tr-1", size(px(1440.), px(900.)), |_| {});
        open_plan(&view, cx);
        let on_tab = cx.update(|window, cx| {
            let book = cx.global::<crate::labels::LabelBook>();
            let id = window.window_handle().window_id();
            let Some(tab) = book.find(id, Role::Region, "Plan").map(|one| one.bounds) else { return Vec::new() };
            book.drawn(id).iter().filter(|one| one.role == Role::Button && tab.contains(&one.bounds.center())).map(|one| one.name.to_string()).collect::<Vec<_>>()
        });
        for answer in ["Approve", "Suggest", "Not yet"] {
            assert!(on_tab.iter().any(|name| name == answer), "the Plan tab offers {answer}: {on_tab:?}");
        }
    }

    /// Steps of the feature workflow, as the plan-tab Job's head names them.
    fn head_status(cx: &mut gpui::VisualTestContext) -> Vec<String> {
        drawn_like(cx, Role::Status, "")
    }

    #[gpui::test]
    fn a_plan_on_a_stepped_workflow_has_the_step_under_way_on_its_head_with_jump_here_and_skip_for_the_next(cx: &mut gpui::TestAppContext) {
        let (view, cx) = rooted_job(cx, "plan-tab", TAB_JOB, size(px(1440.), px(900.)), |_| {});
        open_plan(&view, cx);
        assert_eq!(head_status(cx).len(), 1, "the step under way stands on the head as one pill: {:?}", head_status(cx));
        let jumps = drawn_like(cx, Role::Button, "Jump here: ");
        let skips = drawn_like(cx, Role::Button, "Skip step: ");
        assert_eq!((jumps.len(), skips.len()), (1, 1), "Jump here and Skip are for the next step only: {jumps:?} {skips:?}");
        assert!(drawn_like(cx, Role::Button, "Undo skip: ").is_empty(), "nothing is skipped to undo");
    }

    #[gpui::test]
    fn skipping_the_next_step_from_the_head_turns_skip_into_undo(cx: &mut gpui::TestAppContext) {
        let (view, cx) = rooted_job(cx, "plan-tab", TAB_JOB, size(px(1440.), px(900.)), |_| {});
        open_plan(&view, cx);
        let skip = drawn_like(cx, Role::Button, "Skip step: ").pop().expect("Skip is offered");
        press(cx, Role::Button, &skip);
        assert!(drawn_like(cx, Role::Button, "Skip step: ").is_empty(), "the step is skipped: Skip is gone");
        let undo = drawn_like(cx, Role::Button, "Undo skip: ");
        assert_eq!(undo.len(), 1, "Undo is in its place: {undo:?}");
        assert_eq!(undo[0].trim_start_matches("Undo skip: "), skip.trim_start_matches("Skip step: "), "and it is for the same step");
        assert!(drawn_like(cx, Role::Button, "Jump here: ").is_empty(), "a skipped step cannot be jumped to");
    }

    #[gpui::test]
    fn a_job_fleet_does_not_host_has_the_step_under_way_on_its_head_and_no_acts(cx: &mut gpui::TestAppContext) {
        let (view, cx) = rooted_job(cx, "plan-tab", TAB_JOB, size(px(1440.), px(900.)), |jobs| {
            jobs.iter_mut().find(|one| one.id.as_str() == TAB_JOB).expect("the fixture has it").hosted = None;
        });
        open_plan(&view, cx);
        assert_eq!(head_status(cx).len(), 1, "the step under way still stands on the head");
        for act in ["Jump here: ", "Skip step: ", "Undo skip: "] {
            assert!(drawn_like(cx, Role::Button, act).is_empty(), "an unhosted Job has no {act}");
        }
    }

    #[gpui::test]
    fn a_job_with_no_plan_keeps_its_acts_on_the_flow_track_rows_and_has_no_pill_on_the_head(cx: &mut gpui::TestAppContext) {
        let (view, cx) = rooted_job(cx, "plan-tab", "plan-tab-2", size(px(1440.), px(900.)), |_| {});
        open_plan(&view, cx);
        assert!(head_status(cx).is_empty(), "no plan: no step pill on the head: {:?}", head_status(cx));
        assert!(drawn_like(cx, Role::Button, "Skip step: ").len() > 1, "each step that can be skipped has its own Skip on its row: {:?}", drawn_like(cx, Role::Button, "Skip step: "));
        assert!(!drawn_like(cx, Role::Button, "Jump here: ").is_empty(), "and a step to come has its Jump here");
        assert_eq!(drawn_like(cx, Role::Button, "Undo skip: ").len(), 1, "the step the Job skipped has its Undo");
    }
}
