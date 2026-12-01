//! A plan as one track: a hairline down the left, a step row for each group and a stop row where a group's
//! gate waits on him. The card he approves, the Plan tab it goes live in and a new version marked against the
//! last one all draw this track, so the plan reads the same before and after Approve.
//!
//! [`rows_of`] works out which rows the track holds and where each stands, from the plan Fleet served and
//! nothing else; the drawing only reads them.

use gpui::{canvas, div, prelude::*, Animation, AnimationExt, AnyElement, Bounds, Context, FontWeight, Hsla, KeyDownEvent, PathBuilder, Pixels, Role, SharedString, Stateful, Window};
use gpui::{point, px};
use ipc::{PlanChanges, PlanGate, PlanTaskState, SessionPlan, SessionPlanGroup};

use std::rc::Rc;

use super::plan::task_look;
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
        let body = open.then(|| self.step_body(track, group, against, look));
        let under = (hooks.under)(group).map(|under| div().pl(text_start(look)).child(under));
        div()
            .flex()
            .flex_col()
            .when(revising && !changed, |column| column.opacity(0.55))
            .child(row)
            .children(body)
            .children(under)
            .into_any_element()
    }

    /// What a step opens to: what it gives, its tasks with their marks, and who does it and where it lands.
    fn step_body(&self, track: &Track<'_>, group: &SessionPlanGroup, against: Option<&Revised<'_>>, look: &Look) -> AnyElement {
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
        let looks = if before { Some(group.sketches.iter().map(|sketch| sketch.title.as_str()).collect::<Vec<_>>().join(", ")) } else { group.look.clone() };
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
        div().flex().flex_col().when(revising, |column| column.opacity(0.55)).child(row).children(body).into_any_element()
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
fn text_start(look: &Look) -> Pixels {
    look.length(token::SPACE_1) + look.length(token::BORDER_WIDTH) + slot_side(look) + look.length(token::SPACE_2)
}

/// Where the hairline runs: the middle of the glyph slots.
fn slot_centre(look: &Look) -> Pixels {
    look.length(token::SPACE_1) + look.length(token::BORDER_WIDTH) + slot_side(look) / 2.
}
