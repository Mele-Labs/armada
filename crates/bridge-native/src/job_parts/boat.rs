//! A Job's boat: who the Job is, at a glance. Each Job takes one of eight boats and one tint from its id and keeps
//! them for its life; its state glyph still says its state. A boat is painted from its own paths in a 24-unit box, as
//! the tool icons are, in the tint's ink on a square of the tint; portholes and windows are cut in the square's colour.
//! While the Job's agent is at work and the Job is in front, it bobs on the shared ticker.

use gpui::{canvas, div, point, prelude::*, px, AnyElement, Bounds, Hsla, PathBuilder, PathStyle, Pixels, Point, Role, SharedString, StrokeOptions, Window};
use lyon::tessellation::{LineCap, LineJoin};

use super::glyphs::tip;
use crate::labels::labelled;
use crate::look::{token, Look, Token};
use crate::parts::ticker::{moving, phase};

/// The eight boats a Job may take.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Boat {
    Sailboat,
    Tugboat,
    Submarine,
    Rowboat,
    Steamer,
    Kayak,
    Catamaran,
    FishingBoat,
}

const BOATS: [Boat; 8] = [Boat::Sailboat, Boat::Tugboat, Boat::Submarine, Boat::Rowboat, Boat::Steamer, Boat::Kayak, Boat::Catamaran, Boat::FishingBoat];

/// The tints a boat may take: the accent and the status hues that read apart, leaving out the failure reds.
const TINTS: [Token; 7] = [
    token::ACCENT,
    token::STATUS_RUNNING,
    token::STATUS_READY,
    token::STATUS_COMPLETED_SUCCESS,
    token::STATUS_HANDED_IN,
    token::STATUS_REJECTED,
    token::STATUS_AWAITING_REVIEW,
];

/// FNV-1a over the id's bytes: the same id gives the same number on every run and every Mac.
fn hash(id: &str) -> u64 {
    id.bytes().fold(0xcbf2_9ce4_8422_2325, |at, byte| (at ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

/// The boat the Job `id` takes.
pub(crate) fn boat_of(id: &str) -> Boat {
    BOATS[(hash(id) % BOATS.len() as u64) as usize]
}

/// The tint the Job `id` takes, drawn from the hash's higher bits so it does not follow the boat.
pub(crate) fn tint_of(id: &str) -> Token {
    TINTS[((hash(id) >> 16) % TINTS.len() as u64) as usize]
}

/// Corners rounded by `r`, as points round a rectangle.
fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<(f32, f32)> {
    let corners = [(x + w - r, y + r, -0.25), (x + w - r, y + h - r, 0.), (x + r, y + h - r, 0.25), (x + r, y + r, 0.5)];
    corners
        .into_iter()
        .flat_map(|(cx, cy, start)| {
            (0..=6).map(move |at| {
                let turn = (start + 0.25 * at as f32 / 6.) * std::f32::consts::TAU;
                (cx + r * turn.cos(), cy + r * turn.sin())
            })
        })
        .collect()
}

fn circle(cx: f32, cy: f32, rx: f32, ry: f32) -> Vec<(f32, f32)> {
    (0..20)
        .map(|at| {
            let turn = at as f32 / 20. * std::f32::consts::TAU;
            (cx + rx * turn.cos(), cy + ry * turn.sin())
        })
        .collect()
}

/// A cubic curve from `from` through `c1` and `c2` to `to`, as points along it.
fn cubic(from: (f32, f32), c1: (f32, f32), c2: (f32, f32), to: (f32, f32)) -> Vec<(f32, f32)> {
    (0..=10)
        .map(|at| {
            let t = at as f32 / 10.;
            let u = 1. - t;
            let mix = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3. * u * u * t * b + 3. * u * t * t * c + t * t * t * d;
            (mix(from.0, c1.0, c2.0, to.0), mix(from.1, c1.1, c2.1, to.1))
        })
        .collect()
}

/// Paints in the 24-unit box at `at`, `unit` pixels to a unit, the whole drawing lifted by `lift` and tilted by `tilt`
/// radians about the waterline's middle.
struct Brush<'a> {
    at: Point<Pixels>,
    unit: f32,
    lift: f32,
    tilt: f32,
    ink: Hsla,
    cut: Hsla,
    window: &'a mut Window,
}

impl Brush<'_> {
    fn p(&self, (x, y): (f32, f32)) -> Point<Pixels> {
        let (sin, cos) = self.tilt.sin_cos();
        let (dx, dy) = (x - 12., y - 17.);
        let (x, y) = (12. + dx * cos - dy * sin, 17. + dx * sin + dy * cos - self.lift);
        point(self.at.x + px(x * self.unit), self.at.y + px(y * self.unit))
    }

    fn fill_in(&mut self, points: &[(f32, f32)], ink: Hsla) {
        let mut path = PathBuilder::fill();
        let points: Vec<Point<Pixels>> = points.iter().map(|&one| self.p(one)).collect();
        path.add_polygon(&points, true);
        if let Ok(path) = path.build() {
            self.window.paint_path(path, ink);
        }
    }

    fn fill(&mut self, points: &[(f32, f32)], alpha: f32) {
        self.fill_in(points, self.ink.opacity(alpha));
    }

    /// A porthole or a window: cut in the square's colour.
    fn cut(&mut self, points: &[(f32, f32)]) {
        self.fill_in(points, self.cut);
    }

    fn line(&mut self, points: &[(f32, f32)], width: f32, alpha: f32) {
        let options = StrokeOptions::default().with_line_width(width * self.unit).with_line_cap(LineCap::Round).with_line_join(LineJoin::Round);
        let mut path = PathBuilder::stroke(px(width * self.unit)).with_style(PathStyle::Stroke(options));
        let points: Vec<Point<Pixels>> = points.iter().map(|&one| self.p(one)).collect();
        path.add_polygon(&points, false);
        if let Ok(path) = path.build() {
            self.window.paint_path(path, self.ink.opacity(alpha));
        }
    }
}

fn paint(boat: Boat, brush: &mut Brush<'_>) {
    match boat {
        Boat::Sailboat => {
            brush.fill(&[(3., 16.), (21., 16.), (18.4, 19.8), (5.6, 19.8)], 1.);
            brush.fill(&[(12., 3.5), (12., 14.5), (5.2, 14.5)], 1.);
            brush.fill(&[(13.2, 6.), (18.2, 14.5), (13.2, 14.5)], 0.6);
            brush.line(&[(12., 3.5), (12., 15.5)], 1.2, 1.);
        }
        Boat::Tugboat => {
            brush.fill(&[(2.5, 14.5), (21.5, 14.5), (19.1, 19.), (5., 19.)], 1.);
            brush.fill(&rounded(7., 9.5, 8., 5., 1.), 1.);
            brush.fill(&[(9., 5.5), (11.6, 5.5), (11.6, 10.), (9., 10.)], 1.);
            brush.cut(&circle(12.8, 12., 0.9, 0.9));
            brush.line(&cubic((10.3, 4.2), (10.9, 3.4), (11.9, 3.4), (12.5, 2.6)), 1.2, 1.);
        }
        Boat::Submarine => {
            brush.fill(&rounded(3., 10., 16.5, 7.5, 3.75), 1.);
            brush.fill(&[(10., 10.), (10., 7.5), (13.2, 7.5), (13.2, 10.)], 1.);
            brush.line(&[(11.6, 7.5), (11.6, 5.), (14., 5.)], 1.2, 1.);
            brush.cut(&circle(8., 13.75, 1.2, 1.2));
            brush.cut(&circle(12., 13.75, 1.2, 1.2));
            brush.fill(&[(19.5, 13.75), (21.8, 11.55), (21.8, 15.95)], 1.);
        }
        Boat::Rowboat => {
            // Two oars from the gunwales down to their blades, under a hull with a curved keel.
            brush.line(&[(7.5, 9.5), (4.5, 20.)], 1.2, 1.);
            brush.line(&[(16.5, 9.5), (19.5, 20.)], 1.2, 1.);
            brush.fill(&circle(4.3, 20.6, 0.9, 1.5), 1.);
            brush.fill(&circle(19.7, 20.6, 0.9, 1.5), 1.);
            let mut hull = vec![(3., 13.5), (21., 13.5)];
            hull.extend(cubic((21., 13.5), (19.5, 19.), (4.5, 19.), (3., 13.5)).into_iter().skip(1));
            brush.fill(&hull, 1.);
            brush.cut(&[(10., 14.6), (14., 14.6), (14., 15.6), (10., 15.6)]);
        }
        Boat::Steamer => {
            brush.fill(&[(2., 15.), (22., 15.), (19.5, 19.5), (4.5, 19.5)], 1.);
            brush.fill(&rounded(5., 11., 12., 4.5, 0.8), 1.);
            for x in [7.5, 10.5, 13.5] {
                brush.cut(&circle(x, 13.1, 0.8, 0.8));
            }
            brush.fill(&[(14.2, 6.), (17.4, 6.), (17.4, 11.), (14.2, 11.)], 1.);
            brush.fill(&circle(16.6, 4., 1.1, 1.1), 0.6);
            brush.fill(&circle(18.8, 2.7, 0.8, 0.8), 0.4);
        }
        Boat::Kayak => {
            // A long hull pointed at both ends, a paddler, and the paddle across.
            brush.line(&[(6.5, 9.), (17.5, 20.)], 1.2, 1.);
            brush.fill(&circle(6., 8.5, 1.4, 1.4), 1.);
            brush.fill(&circle(18., 20.5, 1.4, 1.4), 1.);
            brush.fill(&circle(12., 10.6, 1.4, 1.4), 1.);
            brush.fill(&[(1.5, 15.), (6., 13.2), (18., 13.2), (22.5, 15.), (18., 16.8), (6., 16.8)], 1.);
            brush.cut(&circle(12., 14.6, 2.4, 0.7));
        }
        Boat::Catamaran => {
            brush.fill(&rounded(2.5, 16., 8., 2.8, 1.4), 1.);
            brush.fill(&rounded(13.5, 16., 8., 2.8, 1.4), 1.);
            brush.fill(&[(4., 14.4), (20., 14.4), (20., 15.9), (4., 15.9)], 1.);
            brush.fill(&[(12., 4.), (12., 13.4), (5.5, 13.4)], 1.);
            brush.fill(&[(13., 5.5), (18., 13.4), (13., 13.4)], 0.6);
            brush.line(&[(12., 3.5), (12., 14.4)], 1.2, 1.);
        }
        Boat::FishingBoat => {
            brush.fill(&[(2.5, 14.5), (21.5, 14.5), (19., 19.), (5., 19.)], 1.);
            brush.fill(&rounded(12.5, 8.5, 6., 6., 0.8), 1.);
            brush.cut(&[(13.7, 9.8), (17.3, 9.8), (17.3, 11.8), (13.7, 11.8)]);
            // The mast and its rod, the line hanging from the rod's tip.
            brush.line(&[(8., 4.5), (8., 14.5)], 1.2, 1.);
            brush.line(&[(8., 6.), (3., 9.5)], 1., 1.);
            brush.line(&[(3., 9.5), (3., 13.)], 0.6, 0.8);
        }
    }
}

/// How far the boat lifts and how far it tilts, at `seconds` on the clock, or still.
fn bob(at: Option<f32>) -> (f32, f32) {
    at.map_or((0., 0.), |seconds| {
        let turn = phase(seconds, 2.4) * std::f32::consts::TAU;
        (0.7 * turn.sin(), 0.05 * (turn + 0.8).sin())
    })
}

/// The Job `id`'s boat on a `side` square, titled `title` in its tooltip. It bobs while `bobbing`, which the caller says
/// only for the Job in front whose agent is at work; the ticker keeps it still behind another window or with reduced motion.
pub(crate) fn boat(look: &Look, id: &str, title: &str, bobbing: bool, side: Pixels) -> AnyElement {
    let hue = look.color(tint_of(id));
    // The square is the tint over the base ground, made solid so a cut shows the square and not the ink under it.
    let ground = look.color(token::BG_BASE).blend(hue.opacity(0.18));
    let ink = hue;
    let kind = boat_of(id);
    let glyph = side * (20. / 24.);
    let drawn = move |at: Option<f32>| {
        let (lift, tilt) = bob(at);
        canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, _| {
                let unit = f32::from(glyph) / 24.;
                let at = point(bounds.origin.x + (bounds.size.width - glyph) / 2., bounds.origin.y + (bounds.size.height - glyph) / 2.);
                paint(kind, &mut Brush { at, unit, lift, tilt, ink, cut: ground, window });
            },
        )
        .size_full()
    };
    let title = SharedString::from(title.to_string());
    labelled(
        div()
            .id(SharedString::from(format!("boat:{id}")))
            .flex_none()
            .size(side)
            .rounded(look.length(token::RADIUS_SM))
            .bg(ground)
            .child(moving(bobbing, drawn))
            .tooltip(tip(title.clone())),
        Role::Image,
        title,
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn a_job_keeps_its_boat_and_tint() {
        for id in ["s-1f2e", "orch-1", "tool-read", ""] {
            assert_eq!(boat_of(id), boat_of(id));
            assert_eq!(tint_of(id), tint_of(id));
        }
    }

    #[test]
    fn jobs_spread_across_every_boat_and_every_tint() {
        let ids: Vec<String> = (0..200).map(|at| format!("s-{at:04x}")).collect();
        let boats: HashSet<Boat> = ids.iter().map(|id| boat_of(id)).collect();
        let tints: HashSet<Token> = ids.iter().map(|id| tint_of(id)).collect();
        assert_eq!(boats.len(), BOATS.len(), "every boat is taken");
        assert_eq!(tints.len(), TINTS.len(), "every tint is taken");
        // No boat takes more than a quarter of the Jobs.
        for kind in BOATS {
            assert!(ids.iter().filter(|id| boat_of(id) == kind).count() < ids.len() / 4, "{kind:?}");
        }
    }

    #[test]
    fn a_still_boat_neither_lifts_nor_tilts() {
        assert_eq!(bob(None), (0., 0.));
        let (lift, tilt) = bob(Some(0.6));
        assert!(lift.abs() <= 0.7 && tilt.abs() <= 0.05 && (lift, tilt) != (0., 0.));
    }
}
