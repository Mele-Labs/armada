//! The plan's two small forms: the line over the message box, and the mini track on the Job's row in the list.
//! Both read the rows [`rows_of`] works out for the Plan tab's track, so neither works out a state of its own.

use gpui::{div, prelude::*, AnyElement, Context, KeyDownEvent, Role, SharedString};
use ipc::SessionPlan;

use super::plan_track::{progress, progress_sized, rows_of, Row, Stand, StopKind, StopStand, Tests};
use super::rows::{glyph, tip, Size};
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look};
use crate::parts::ring::ring_overlay;

/// The most marks a row's track draws before it folds around the step under way.
const SHOWN: usize = 7;

/// The row the plan is at: the step being worked, tests that hold a gate, the end, or else the first step to come.
fn under_way(rows: &[Row<'_>]) -> Option<usize> {
    let first = |hit: fn(&Row<'_>) -> bool| rows.iter().position(hit);
    first(|row| matches!(row, Row::Step { stand: Stand::Now, .. }))
        .or_else(|| first(|row| matches!(row, Row::Shield { tests: Tests::Running | Tests::Failed, .. })))
        .or_else(|| first(|row| matches!(row, Row::Landed)))
        .or_else(|| first(|row| matches!(row, Row::Step { stand: Stand::Open, .. })))
}

/// What one mark of the mini track is.
#[derive(Clone, Debug, PartialEq)]
enum Shape {
    /// A step, and the share of its tasks done.
    Step(Stand, f32),
    Stop(StopKind, StopStand),
    Tests(Tests),
    Landed,
}

/// One mark, with the words its tooltip and a reader of the screen say: the step or stop, then its state.
#[derive(Clone, Debug, PartialEq)]
struct Mark {
    shape: Shape,
    said: SharedString,
}

impl Mark {
    fn of(row: &Row<'_>) -> Mark {
        let (shape, said) = match row {
            Row::Step { group, stand, done, total } => {
                let state = match stand {
                    Stand::Open => "not started",
                    Stand::Now => "working",
                    Stand::Done => "done",
                };
                let share = if *total == 0 { 0. } else { *done as f32 / *total as f32 };
                (Shape::Step(*stand, share), format!("{}: {state}", group.title))
            }
            Row::Stop { group, kind, stand, .. } => {
                let state = match stand {
                    StopStand::Waiting => "waiting",
                    StopStand::Next => "next for you",
                    StopStand::Approved => "approved",
                };
                (Shape::Stop(*kind, *stand), format!("{} for {}: {state}", kind.word(), group.title))
            }
            Row::Shield { group, tests } => (Shape::Tests(*tests), format!("{}: {}", group.title, tests.look().2)),
            Row::Landed => (Shape::Landed, "Landed on main".to_string()),
        };
        Mark { shape, said: said.into() }
    }
}

/// A plan as its Job's row draws it: a mark for each row of its track, and the one it is at.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Mini {
    marks: Vec<Mark>,
    at: usize,
}

impl Mini {
    /// The row's track for this plan, or none where the plan was put away or holds no step.
    pub(crate) fn of(plan: &SessionPlan) -> Option<Mini> {
        if plan.set_aside_at.is_some() || plan.groups.is_empty() {
            return None;
        }
        let rows = rows_of(plan, plan.approved);
        Some(Mini { at: under_way(&rows).unwrap_or(0), marks: rows.iter().map(Mark::of).collect() })
    }
}

/// Which marks a row draws: all of them, or as many as fit around the one the plan is at, with a fold either side.
fn shown(len: usize, at: usize) -> (usize, usize) {
    if len <= SHOWN {
        return (0, len);
    }
    let keep = SHOWN - 2;
    let start = at.saturating_sub(keep / 2).min(len - keep);
    (start, start + keep)
}

/// The mini track, as the page's figure draws it: each step the track's ring at a glyph's size, done, open or filling
/// with its tasks, and each stop its glyph, in the colour of its state, joined by short lines. The step under way and
/// tests that run carry the busy ring. A long plan folds around the step under way, so the row stays one line. `stalled`
/// is Fleet's cause where the step has not moved for longer than its usual time: the step under way says it after its state.
pub(crate) fn mini_track(look: &Look, id: &str, mini: &Mini, stalled: Option<&str>) -> AnyElement {
    let (start, end) = shown(mini.marks.len(), mini.at);
    let side = look.length(token::SPACE_3);
    let slot = |key: String, said: &SharedString| div().id(SharedString::from(key)).flex_none().flex().items_center().justify_center().tooltip(tip(said.clone()));
    // The busy ring turns round a slot a little wider than the glyph, so it clears the glyph's own ring.
    let ringed = |slot: gpui::Stateful<gpui::Div>, key: &str| {
        let round = look.length(token::SPACE_4);
        slot.relative().size(round).rounded_full().child(ring_overlay(look, SharedString::from(format!("{key}:busy")), round / 2., look.color(token::STEP_RUNNING)))
    };
    let folded = |key: String, marks: &[Mark]| {
        let said: SharedString = marks.iter().map(|mark| mark.said.as_ref()).collect::<Vec<_>>().join("\n").into();
        labelled(slot(key, &said).child(glyph(look, "ellipsis", Size::Small, look.color(token::FG_SUBTLE))), Role::Image, said).into_any_element()
    };
    let mut parts: Vec<AnyElement> = Vec::new();
    if start > 0 {
        parts.push(folded(format!("{id}:before"), &mini.marks[..start]));
    }
    for (at, mark) in mini.marks.iter().enumerate().take(end).skip(start) {
        let key = format!("{id}:{at}");
        let said: SharedString = match stalled {
            Some(cause) if at == mini.at => format!("{}\n{cause}", mark.said).into(),
            _ => mark.said.clone(),
        };
        let mark = &Mark { shape: mark.shape.clone(), said };
        let drawn = match mark.shape {
            Shape::Step(stand, share) => {
                let ring = progress_sized(look, side, if stand == Stand::Open { 0. } else { share }, stand == Stand::Done, token::BG_SUNKEN);
                let slot = slot(key.clone(), &mark.said).child(ring);
                if stand == Stand::Now { ringed(slot, &key) } else { slot }
            }
            Shape::Stop(kind, stand) => {
                let hue = if stand == StopStand::Approved { token::STEP_ADVANCED } else { token::YOU };
                slot(key, &mark.said).child(glyph(look, kind.glyph(), Size::Small, look.color(hue)))
            }
            Shape::Tests(tests) => {
                let (icon, hue, _) = tests.look();
                let slot = slot(key.clone(), &mark.said).child(glyph(look, icon, Size::Small, look.color(hue)));
                if tests == Tests::Running { ringed(slot, &key) } else { slot }
            }
            Shape::Landed => slot(key, &mark.said).child(glyph(look, "git-merge", Size::Small, look.color(token::STEP_ADVANCED))),
        };
        parts.push(labelled(drawn, Role::Image, mark.said.clone()).into_any_element());
    }
    if end < mini.marks.len() {
        parts.push(folded(format!("{id}:after"), &mini.marks[end..]));
    }
    // A short line between each two marks, as the track's hairline joins its rows, in the row's own ink so it holds on a selected row's accent.
    let mut joined: Vec<AnyElement> = Vec::new();
    for (at, part) in parts.into_iter().enumerate() {
        if at > 0 {
            joined.push(div().flex_none().w(look.length(token::SPACE_1) * 1.5).h(look.length(token::BORDER_WIDTH)).bg(look.color(token::FG_DEFAULT).opacity(0.3)).into_any_element());
        }
        joined.push(part);
    }
    labelled(div().id(SharedString::from(id.to_string())).flex_none().flex().items_center().gap(look.length(token::SPACE_1) / 2.).children(joined), Role::Group, "Plan").into_any_element()
}

impl JobView {
    /// The line over the message box once he approved the plan: the step under way, then the next stop that waits on
    /// him. A press, Enter or Space opens the Plan tab. It sets no type size, so it reads in the size of where it stands.
    pub(super) fn plan_line(&self, id: &str, cx: &Context<Self>) -> Option<AnyElement> {
        let plan = self.record(id, cx)?.plan.as_ref().filter(|plan| plan.approved && plan.set_aside_at.is_none())?;
        let look = cx.look();
        let rows = rows_of(plan, true);
        let now = under_way(&rows).and_then(|at| match &rows[at] {
            Row::Step { group, done, total, .. } => {
                let share = if *total == 0 { 0. } else { *done as f32 / *total as f32 };
                Some((progress(look, share, false, token::BG_BASE), group.title.clone()))
            }
            Row::Shield { tests, .. } => {
                let (icon, ink, said) = tests.look();
                let mut words = said.to_string();
                words[..1].make_ascii_uppercase();
                Some((glyph(look, icon, Size::Small, look.color(ink)).into_any_element(), words))
            }
            Row::Landed => Some((glyph(look, "git-merge", Size::Small, look.color(token::STEP_ADVANCED)).into_any_element(), "Landed on main".to_string())),
            Row::Stop { .. } => None,
        });
        let next = rows.iter().find_map(|row| match row {
            Row::Stop { kind, stand: StopStand::Next, .. } => Some(*kind),
            _ => None,
        });
        if now.is_none() && next.is_none() {
            return None;
        }
        let name = match (&now, next) {
            (Some((_, words)), Some(kind)) => format!("Plan: {words}, next for you: {}", kind.word()),
            (Some((_, words)), None) => format!("Plan: {words}"),
            (None, Some(kind)) => format!("Plan: next for you: {}", kind.word()),
            (None, None) => return None,
        };
        let both = now.is_some() && next.is_some();
        let you = look.color(token::YOU);
        let line = div()
            .id("plan-line")
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .min_w_0()
            .px(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(gpui::transparent_black())
            .text_color(look.color(token::FG_MUTED))
            .cursor_pointer()
            .focusable()
            .tab_stop(true)
            .hover(|style| style.bg(look.color(token::BG_HOVER)))
            .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
            .tooltip(tip("Open plan"))
            .children(now.map(|(mark, words)| div().flex().items_center().gap(look.length(token::SPACE_1) * 1.5).min_w_0().child(mark).child(div().min_w_0().truncate().child(SharedString::from(words)))))
            .when(both, |line| line.child(div().flex_none().text_color(look.color(token::FG_SUBTLE)).child("\u{b7}")))
            .children(next.map(|kind| {
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .whitespace_nowrap()
                    .text_color(you)
                    .child(glyph(look, kind.glyph(), Size::Small, you))
                    .child(SharedString::from(format!("Next for you: {}", kind.word())))
            }))
            .on_click(cx.listener(|this, _, window, cx| this.add_tab("plan", window, cx)))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let key = &event.keystroke;
                if matches!(key.key.as_str(), "enter" | "space") && !key.modifiers.modified() {
                    cx.stop_propagation();
                    this.add_tab("plan", window, cx);
                }
            }));
        Some(labelled(line, Role::Button, name).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job_view::parts_fold::{drawn, drawn_like, redraw, rooted_job};
    use gpui::{px, size};

    fn plan_of(job: &str) -> SessionPlan {
        crate::mock::jobs("plan-track").expect("the fixture decodes").into_iter().find(|one| one.id.as_str() == job).and_then(|one| one.plan).expect("the Job holds a plan")
    }

    #[test]
    fn a_plan_put_away_or_with_no_step_has_no_mini_track() {
        let mut plan = plan_of("plan-tr-2");
        assert!(Mini::of(&plan).is_some(), "an approved plan has one");
        plan.set_aside_at = Some(ipc::Instant::carried("2026-11-30T10:30:00.000Z"));
        assert_eq!(Mini::of(&plan), None, "a plan put away has none");
        let mut empty = plan_of("plan-tr-2");
        empty.groups.clear();
        assert_eq!(Mini::of(&empty), None, "a plan with no step has none");
    }

    #[test]
    fn the_mini_track_has_a_mark_for_each_row_of_the_track_and_is_at_the_step_under_way() {
        let plan = plan_of("plan-tr-2");
        let mini = Mini::of(&plan).expect("a mini track");
        assert_eq!(mini.marks.len(), rows_of(&plan, true).len(), "one mark for each row the Plan tab's track draws");
        assert!(matches!(mini.marks[mini.at].shape, Shape::Step(Stand::Now, _)), "it is at the step with a task working: {:?}", mini.marks[mini.at]);
        assert!(mini.marks.iter().any(|mark| mark.shape == Shape::Stop(StopKind::Preview, StopStand::Next)), "and a stop next for him is a mark of its own");
    }

    #[test]
    fn a_long_track_folds_around_the_step_under_way_so_a_row_stays_one_line() {
        assert_eq!(shown(SHOWN, 3), (0, SHOWN), "a track that fits draws every mark");
        assert_eq!(shown(10, 0), (0, SHOWN - 2), "at the start the fold is at the end");
        assert_eq!(shown(10, 5), (3, 8), "in the middle there is a fold each side");
        assert_eq!(shown(10, 9), (5, 10), "at the end the fold is at the start");
    }

    #[gpui::test]
    fn the_line_over_the_message_box_names_the_step_under_way_and_his_next_stop_and_a_press_opens_plan(cx: &mut gpui::TestAppContext) {
        let (_, cx) = rooted_job(cx, "plan-track", "plan-tr-2", size(px(1440.), px(900.)), |_| {});
        assert_eq!(drawn_like(cx, gpui::Role::Button, "Plan: "), ["Plan: Fleet keeps a paused Job's slot, next for you: Preview"], "the step under way, then the next stop that waits on him");
        assert!(!drawn(cx, gpui::Role::Region, "Plan"), "the Plan tab is not open yet");
        let at = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), gpui::Role::Button, "Plan: Fleet keeps a paused Job's slot, next for you: Preview").map(|one| one.bounds.center())).expect("the line is drawn");
        cx.simulate_click(at, gpui::Modifiers::none());
        redraw(cx);
        assert!(drawn(cx, gpui::Role::Region, "Plan") && drawn(cx, gpui::Role::List, "Plan"), "a press opens the Plan tab with the track");
    }

    #[gpui::test]
    fn the_line_says_where_a_landed_plan_stands(cx: &mut gpui::TestAppContext) {
        let (_, cx) = rooted_job(cx, "plan-track", "plan-tr-4", size(px(1440.), px(900.)), |_| {});
        assert_eq!(drawn_like(cx, gpui::Role::Button, "Plan: "), ["Plan: Landed on main"], "a merged pull request ends the track, and the line says so");
    }

    #[gpui::test]
    fn a_plan_waiting_on_him_has_no_line_over_the_box(cx: &mut gpui::TestAppContext) {
        let (_, cx) = rooted_job(cx, "plan-track", "plan-tr-1", size(px(1440.), px(900.)), |_| {});
        assert!(drawn_like(cx, gpui::Role::Button, "Plan: ").is_empty(), "a plan he has not approved stands on the Needs you card, not as a track line");
    }
}
