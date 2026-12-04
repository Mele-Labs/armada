//! What a place with nothing in it draws: a still line drawing from the harbour the boats sail from, in the accent at
//! reduced opacity, one stroke weight, with no caption. Each is painted from its own lines in a 48 by 40 box, as the
//! boats are, at about 120 points wide.

use gpui::{canvas, div, point, prelude::*, px, AnyElement, Bounds, Hsla, PathBuilder, PathStyle, Pixels, Point, Role, SharedString, StrokeOptions, Window};
use lyon::tessellation::{LineCap, LineJoin};

use crate::labels::labelled;
use crate::look::{token, Look};

/// The drawings, by the place they stand in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scene {
    /// No Jobs: a calm harbour with a boat moored at the quay.
    Harbour,
    /// No pull requests: an empty berth.
    Berth,
    /// Nothing waits on him: a lighthouse.
    Lighthouse,
    /// No artifacts: a message in a bottle.
    Bottle,
    /// No issues: a buoy on calm water.
    Buoy,
    /// Nothing on the home: an anchor.
    Anchor,
}

impl Scene {
    /// What VoiceOver reads for it. No words are drawn.
    fn name(self) -> &'static str {
        match self {
            Scene::Harbour => "A calm harbour",
            Scene::Berth => "An empty berth",
            Scene::Lighthouse => "A lighthouse",
            Scene::Bottle => "A message in a bottle",
            Scene::Buoy => "A buoy",
            Scene::Anchor => "An anchor",
        }
    }
}

const W: f32 = 48.;
const H: f32 = 40.;

/// Points along an arc about `(cx, cy)` of radius `r`, from `from` to `to` degrees, clockwise from three o'clock.
fn arc(cx: f32, cy: f32, r: f32, from: f32, to: f32) -> Vec<(f32, f32)> {
    (0..=16)
        .map(|at| {
            let turn = (from + (to - from) * at as f32 / 16.).to_radians();
            (cx + r * turn.cos(), cy + r * turn.sin())
        })
        .collect()
}

fn circle(cx: f32, cy: f32, r: f32) -> Vec<(f32, f32)> {
    arc(cx, cy, r, 0., 360.)
}

/// A gentle swell along `y` from `from` to `to`, a crest every 6 units.
fn swell(y: f32, from: f32, to: f32) -> Vec<(f32, f32)> {
    let steps = ((to - from) * 2.) as usize;
    (0..=steps)
        .map(|at| {
            let x = from + (to - from) * at as f32 / steps as f32;
            (x, y + 0.6 * (x / 6. * std::f32::consts::TAU).sin())
        })
        .collect()
}

/// Every line of `scene`: each a run of points, and whether it closes on itself.
fn lines(scene: Scene) -> Vec<(Vec<(f32, f32)>, bool)> {
    let open = |points: Vec<(f32, f32)>| (points, false);
    let shut = |points: Vec<(f32, f32)>| (points, true);
    match scene {
        Scene::Harbour => vec![
            open(vec![(2., 22.), (15., 22.), (15., 30.)]),
            shut(vec![(11., 19.), (13., 19.), (13., 22.), (11., 22.)]),
            open(vec![(12., 20.), (16., 22.5), (21., 24.)]),
            shut(vec![(20., 24.), (34., 24.), (32., 28.), (22., 28.)]),
            open(vec![(27., 24.), (27., 9.)]),
            shut(vec![(27., 10.), (27., 21.5), (34., 21.5)]),
            shut(circle(40., 8., 3.)),
            open(swell(31., 15., 46.)),
            open(swell(35., 20., 40.)),
        ],
        Scene::Berth => vec![
            open(vec![(4., 18.), (44., 18.)]),
            open(vec![(4., 21.), (44., 21.)]),
            open(vec![(8., 21.), (8., 35.)]),
            open(vec![(20., 21.), (20., 35.)]),
            open(vec![(32., 21.), (32., 35.)]),
            open(vec![(44., 21.), (44., 35.)]),
            shut(vec![(21., 15.), (23., 15.), (23., 18.), (21., 18.)]),
            shut(vec![(29., 15.), (31., 15.), (31., 18.), (29., 18.)]),
            open(arc(26., 13., 4., 30., 150.)),
            open(swell(30., 2., 46.)),
        ],
        Scene::Lighthouse => vec![
            shut(vec![(20., 34.), (28., 34.), (26.5, 13.), (21.5, 13.)]),
            open(vec![(19., 13.), (29., 13.)]),
            shut(vec![(21.5, 7.), (26.5, 7.), (26.5, 13.), (21.5, 13.)]),
            shut(vec![(21., 7.), (24., 3.5), (27., 7.)]),
            open(vec![(29., 9.), (40., 6.)]),
            open(vec![(29., 11.), (40., 14.)]),
            open(vec![(22.5, 22.), (25.5, 22.)]),
            open(arc(24., 44., 10., 210., 330.)),
            open(swell(37., 2., 46.)),
        ],
        Scene::Bottle => vec![
            shut(vec![(13., 19.), (33., 19.), (35., 21.), (35., 27.), (33., 29.), (13., 29.), (11., 27.), (11., 21.)]),
            shut(vec![(35., 22.), (41., 22.5), (41., 25.5), (35., 26.)]),
            shut(vec![(41., 22.), (43.5, 22.), (43.5, 26.), (41., 26.)]),
            open(vec![(17., 22.), (28., 22.)]),
            open(vec![(17., 26.), (28., 26.)]),
            open(arc(17., 24., 2., 90., 270.)),
            open(arc(28., 24., 2., -90., 90.)),
            open(swell(33., 2., 46.)),
            open(swell(37., 10., 38.)),
        ],
        Scene::Buoy => vec![
            shut(vec![(19., 30.), (29., 30.), (27., 18.), (21., 18.)]),
            open(vec![(24., 18.), (24., 11.)]),
            open(vec![(21., 13.), (27., 13.)]),
            shut(circle(24., 8.5, 2.2)),
            open(vec![(24., 30.), (24., 33.)]),
            open(swell(30., 2., 46.)),
            open(swell(35., 8., 40.)),
        ],
        Scene::Anchor => vec![
            shut(circle(24., 6., 2.6)),
            open(vec![(24., 8.6), (24., 35.)]),
            open(vec![(18., 13.), (30., 13.)]),
            open(arc(24., 23., 12., 30., 150.)),
            open(vec![(13.6, 29.), (12., 25.)]),
            open(vec![(34.4, 29.), (36., 25.)]),
            open(swell(38., 4., 44.)),
        ],
    }
}

fn stroke(points: &[(f32, f32)], closed: bool, at: Point<Pixels>, unit: f32, width: Pixels, ink: Hsla, window: &mut Window) {
    if points.len() < 2 {
        return;
    }
    let options = StrokeOptions::default().with_line_width(f32::from(width)).with_line_cap(LineCap::Round).with_line_join(LineJoin::Round);
    let mut path = PathBuilder::stroke(width).with_style(PathStyle::Stroke(options));
    let points: Vec<Point<Pixels>> = points.iter().map(|&(x, y)| point(at.x + px(x * unit), at.y + px(y * unit))).collect();
    path.add_polygon(&points, closed);
    if let Ok(path) = path.build() {
        window.paint_path(path, ink);
    }
}

/// The drawing for `scene`, still, about 120 points wide, centred in the place it stands in.
pub(crate) fn empty_place(look: &Look, scene: Scene) -> AnyElement {
    let width = look.length(token::SPACE_12) * 2.5;
    let height = width * (H / W);
    let ink = look.color(token::ACCENT).opacity(0.45);
    let weight = look.length(token::BORDER_WIDTH) * 1.5;
    let drawing = canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window, _| {
            let unit = f32::from(bounds.size.width) / W;
            for (points, closed) in lines(scene) {
                stroke(&points, closed, bounds.origin, unit, weight, ink, window);
            }
        },
    )
    .w(width)
    .h(height);
    labelled(
        div().id(SharedString::from(format!("empty-place:{scene:?}"))).flex_none().flex().justify_center().py(look.length(token::SPACE_6)).child(drawing),
        Role::Image,
        scene.name(),
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Scene; 6] = [Scene::Harbour, Scene::Berth, Scene::Lighthouse, Scene::Bottle, Scene::Buoy, Scene::Anchor];

    #[test]
    fn every_drawing_stays_inside_its_box() {
        for scene in ALL {
            for (points, _) in lines(scene) {
                for (x, y) in points {
                    assert!((0. ..=W).contains(&x) && (0. ..=H).contains(&y), "{scene:?} reaches ({x}, {y})");
                }
            }
        }
    }

    #[test]
    fn every_drawing_has_a_name_and_no_two_share_one() {
        let names: std::collections::HashSet<&str> = ALL.iter().map(|scene| scene.name()).collect();
        assert_eq!(names.len(), ALL.len());
    }
}
