//! The week against its pace, at the head of the plan card: how far spend is from the pace, when the week
//! runs out at this rate, and what Fleet holds for it. Two takes for the owner to pick from: a bar from reset
//! to reset, and a curve of the week. `docs/concepts/machine.md`, *Fleet paces the week*.
//!
//! **A view, drawn as it comes.** Every figure, place and sentence is in [`WeekPace`], and nothing here works
//! one out. The takes' scenes fill it (`pace_scenes.rs`) until Fleet sends it.

use gpui::{canvas, div, point, prelude::*, px, relative, size, AnyElement, Bounds, Corners, FontWeight, Hsla, PathBuilder, Pixels, Point, Role, SharedString};

use super::parts::{glyph, mono, small, tip};
use crate::labels::labelled;
use crate::look::{token, Look};

/// The furthest across the figure over the picture starts, so `+21% ahead` stays inside the card.
const LAST_FIGURE: f32 = 0.72;

/// Which take draws the week.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drawn {
    /// A bar from reset to reset, filled to spend, with the pace's mark.
    Bar,
    /// A small chart of the week: spend so far, the pace's diagonal, and the rate's projection to the reset.
    Curve,
}

/// The week as the card draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct WeekPace {
    pub drawn: Drawn,
    /// Spend so far and the pace by now, each a share of the weekly window from 0 to 1.
    pub spent: f32,
    pub pace: f32,
    /// Where now is in the week: 0 at the last reset, 1 at the next.
    pub now: f32,
    /// Where the pace reaches by the reset: the weekly share.
    pub share: f32,
    pub ahead: bool,
    /// How far spend is from the pace: `+21% ahead`, `10% under` or `on pace`.
    pub delta: SharedString,
    /// What the week's picture says to VoiceOver and in its tooltip.
    pub said: SharedString,
    /// Where each midnight falls on the week.
    pub midnights: Vec<f32>,
    /// Each day long enough to name: where it starts and ends on the week, and its name.
    pub days: Vec<(f32, f32, SharedString)>,
    /// Spend through the week so far, `(when, spent)`, from the reset to now.
    pub spend: Vec<(f32, f32)>,
    /// Where spend at this rate stops: the window's end before the reset, or where it stands at the reset.
    pub projected: (f32, f32),
    /// `At this rate: runs out Sun 00:20`, or `At this rate: lasts the week`.
    pub outlook: SharedString,
    /// `Holding 1 background Job until 16:00`, while Fleet holds any.
    pub holding: Option<SharedString>,
}

impl WeekPace {
    /// The projection reaches the window's end before the reset.
    fn runs_out(&self) -> bool {
        self.projected.1 >= 1. && self.projected.0 < 1.
    }
}

/// The week's block: the figure, the picture, the days under it, and the two lines.
pub fn week(week: &WeekPace, look: &Look) -> AnyElement {
    let amber = look.color(token::STATUS_AWAITING_REVIEW);
    let tone = if week.ahead { amber } else { look.color(token::FG_MUTED) };
    let (picture, high) = match week.drawn {
        Drawn::Bar => (bar(week, look).into_any_element(), look.length(token::SPACE_3)),
        Drawn::Curve => (curve(week, look).into_any_element(), look.length(token::SPACE_12) + look.length(token::SPACE_4)),
    };
    // The figure stands over where spend and the pace part: the pace's mark on the bar, the now rule on the curve.
    let at = match week.drawn {
        Drawn::Bar => week.spent.min(week.pace),
        Drawn::Curve => week.now,
    }
    .clamp(0., LAST_FIGURE);
    labelled(
        div()
            .id("week-pace")
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .child(
                div().relative().w_full().h(look.length(token::LEADING_2XS)).child(labelled(
                    small(look)
                        .id("week-pace-delta")
                        .absolute()
                        .top_0()
                        .left(relative(at))
                        .whitespace_nowrap()
                        .font_family(mono(look))
                        .text_color(tone)
                        .when(week.ahead, |figure| figure.font_weight(FontWeight(look.number(token::WEIGHT_HEADING))))
                        .tooltip(tip(week.said.clone()))
                        .child(week.delta.clone()),
                    Role::Label,
                    week.delta.clone(),
                )),
            )
            .child(labelled(
                div().id("week-pace-picture").w_full().h(high).tooltip(tip(week.said.clone())).child(picture),
                Role::Image,
                week.said.clone(),
            ))
            .child(day_names(week, look))
            .child(div().flex().flex_col().gap(look.length(token::SPACE_1)).pt(look.length(token::SPACE_1)).child(line(
                "week-pace-outlook",
                "hourglass",
                if week.runs_out() { amber } else { look.color(token::FG_MUTED) },
                week.outlook.clone(),
                look,
            ))
            .children(week.holding.clone().map(|holding| line("week-pace-holding", "battery-low", amber, holding, look)))),
        Role::Group,
        "This week",
    )
    .into_any_element()
}

/// Each day's name under the span it covers.
fn day_names(week: &WeekPace, look: &Look) -> impl IntoElement {
    div().relative().w_full().h(look.length(token::LEADING_2XS)).children(week.days.iter().enumerate().map(|(at, (from, to, name))| {
        labelled(
            small(look)
                .id(("week-day", at))
                .absolute()
                .top_0()
                .left(relative(*from))
                .w(relative(to - from))
                .flex()
                .justify_center()
                .text_color(look.color(token::FG_SUBTLE))
                .child(name.clone()),
            Role::Label,
            name.clone(),
        )
    }))
}

/// One sentence under the picture, behind its glyph.
fn line(id: &'static str, icon: &'static str, ink: Hsla, said: SharedString, look: &Look) -> impl IntoElement {
    labelled(
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_XS))
            .child(glyph(icon, look.length(token::SPACE_3), ink))
            .child(said.clone()),
        Role::Label,
        said,
    )
}

/// Take A: the week from reset to reset, filled to spend, a gap at each midnight, and the pace's mark across it.
/// Past the mark the fill is amber while the week is ahead.
fn bar(week: &WeekPace, look: &Look) -> impl IntoElement {
    let track = look.color(token::BG_HOVER);
    let spent_ink = look.color(token::FG_MUTED);
    let ahead_ink = look.color(token::STATUS_AWAITING_REVIEW);
    let mark_ink = look.color(token::FG_DEFAULT);
    let gap_ink = look.color(token::BG_OVERLAY);
    let thick = look.length(token::SPACE_2);
    let hair = look.length(token::BORDER_WIDTH);
    let round = look.length(token::RADIUS_SM);
    let (spent, pace, ahead) = (week.spent.clamp(0., 1.), week.pace.clamp(0., 1.), week.ahead);
    let midnights = week.midnights.clone();
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window, _| {
            let x = |at: f32| bounds.origin.x + bounds.size.width * at;
            let top = bounds.origin.y + (bounds.size.height - thick) / 2.;
            let span = |from: f32, to: f32| Bounds::new(point(x(from), top), size(bounds.size.width * (to - from), thick));
            let left_round = Corners { top_left: round, bottom_left: round, top_right: px(0.), bottom_right: px(0.) };
            window.paint_quad(gpui::fill(span(0., 1.), track).corner_radii(round));
            let on_pace = if ahead { spent.min(pace) } else { spent };
            if on_pace > 0. {
                window.paint_quad(gpui::fill(span(0., on_pace), spent_ink).corner_radii(left_round));
            }
            if ahead && spent > pace {
                window.paint_quad(gpui::fill(span(pace, spent), ahead_ink));
            }
            for midnight in &midnights {
                window.paint_quad(gpui::fill(Bounds::new(point(x(*midnight) - hair / 2., top), size(hair, thick)), gap_ink));
            }
            window.paint_quad(gpui::fill(Bounds::new(point(x(pace) - hair, bounds.origin.y), size(hair * 2., bounds.size.height)), mark_ink));
        },
    )
    .size_full()
}

/// Take B: the week as a chart, the window's floor to its end. Spend so far is solid, the pace a diagonal to the
/// share, the rate's projection dotted from now; where spend is over the diagonal the area between is tinted amber.
fn curve(week: &WeekPace, look: &Look) -> impl IntoElement {
    let rule = look.color(token::BORDER_SUBTLE);
    let floor = look.color(token::BORDER_DEFAULT);
    let pace_ink = look.color(token::FG_SUBTLE);
    let spend_ink = look.color(token::FG_DEFAULT);
    let projection_ink = if week.runs_out() { look.color(token::STATUS_AWAITING_REVIEW) } else { look.color(token::FG_MUTED) };
    let now_ink = look.color(token::FG_MUTED);
    let tint = look.color(token::STATUS_AWAITING_REVIEW_BG);
    let amber = look.color(token::STATUS_AWAITING_REVIEW);
    let hair = look.length(token::BORDER_WIDTH);
    let dot = look.length(token::SPACE_1) + hair;
    let (share, now, spent, projected, runs_out) = (week.share, week.now, week.spent, week.projected, week.runs_out());
    let spend = week.spend.clone();
    let midnights = week.midnights.clone();
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window, _| {
            let at = |(when, used): (f32, f32)| -> Point<Pixels> {
                point(bounds.origin.x + bounds.size.width * when.clamp(0., 1.), bounds.origin.y + bounds.size.height * (1. - used.clamp(0., 1.)))
            };
            let across = |used: f32, ink: Hsla, window: &mut gpui::Window| {
                let from = at((0., used));
                window.paint_quad(gpui::fill(Bounds::new(point(from.x, from.y - hair / 2.), size(bounds.size.width, hair)), ink));
            };
            let down = |when: f32, ink: Hsla, window: &mut gpui::Window| {
                let from = at((when, 1.));
                window.paint_quad(gpui::fill(Bounds::new(point(from.x - hair / 2., from.y), size(hair, bounds.size.height)), ink));
            };
            for midnight in &midnights {
                down(*midnight, rule, window);
            }
            across(1., rule, window);
            across(0., floor, window);
            for pair in spend.windows(2) {
                if let Some(corners) = past_pace(pair[0], pair[1], share) {
                    let mut path = PathBuilder::fill();
                    path.add_polygon(&corners.into_iter().map(at).collect::<Vec<_>>(), true);
                    if let Ok(path) = path.build() {
                        window.paint_path(path, tint);
                    }
                }
            }
            let stroke = |points: &[(f32, f32)], path: PathBuilder| -> Option<gpui::Path<Pixels>> {
                let mut path = path;
                let mut points = points.iter().copied().map(at);
                path.move_to(points.next()?);
                points.for_each(|one| path.line_to(one));
                path.build().ok()
            };
            if let Some(path) = stroke(&[(0., 0.), (1., share)], PathBuilder::stroke(hair)) {
                window.paint_path(path, pace_ink);
            }
            if let Some(path) = stroke(&[(now, spent), projected], PathBuilder::stroke(hair * 1.5).dash_array(&[hair * 2., hair * 3.])) {
                window.paint_path(path, projection_ink);
            }
            if let Some(path) = stroke(&spend[..], PathBuilder::stroke(hair * 1.5)) {
                window.paint_path(path, spend_ink);
            }
            down(now, now_ink, window);
            let spot = |centre: Point<Pixels>, ink: Hsla, window: &mut gpui::Window| {
                window.paint_quad(gpui::fill(Bounds::new(point(centre.x - dot / 2., centre.y - dot / 2.), size(dot, dot)), ink).corner_radii(dot / 2.));
            };
            if runs_out {
                spot(at(projected), amber, window);
            }
            spot(at((now, spent)), spend_ink, window);
        },
    )
    .size_full()
}

/// The part of one stretch of spend that is over the pace's diagonal, as the corners of the area between them.
fn past_pace(from: (f32, f32), to: (f32, f32), share: f32) -> Option<Vec<(f32, f32)>> {
    let over = |(when, used): (f32, f32)| used - share * when;
    let on_pace = |(when, _): (f32, f32)| (when, share * when);
    let (a, b) = (over(from), over(to));
    let crossing = || {
        let t = a / (a - b);
        (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t)
    };
    match (a > 0., b > 0.) {
        (false, false) => None,
        (true, true) => Some(vec![from, to, on_pace(to), on_pace(from)]),
        (false, true) => Some(vec![crossing(), to, on_pace(to)]),
        (true, false) => Some(vec![from, crossing(), on_pace(from)]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spend_under_the_pace_tints_nothing() {
        assert_eq!(past_pace((0., 0.), (0.25, 0.1), 1.), None);
    }

    #[test]
    fn spend_over_the_pace_tints_the_stretch_between_them() {
        assert_eq!(past_pace((0.25, 0.3), (0.5, 0.7), 1.), Some(vec![(0.25, 0.3), (0.5, 0.7), (0.5, 0.5), (0.25, 0.25)]));
    }

    #[test]
    fn spend_crossing_the_pace_tints_from_where_it_crosses() {
        let corners = past_pace((0.2, 0.1), (0.4, 0.5), 1.).expect("past the pace");
        let (when, used) = corners[0];
        assert!((when - 0.3).abs() < 1e-5 && (used - 0.3).abs() < 1e-5, "{corners:?}");
    }
}
