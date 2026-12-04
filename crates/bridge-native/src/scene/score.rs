//! A score vote's marks on one take's picture: his keep or drop on each named part, drawn over every element of the mock's
//! page that carries the name (`data-part`), and the part a press lands on. A mark is by name, so every `cards` of the take
//! wears the mark one press on any of them made.

use std::collections::BTreeMap;

use gpui::{point, px, quad, size, BorderStyle, Bounds, DispatchPhase, MouseMoveEvent, Pixels, Point, Role, TransformationMatrix, Window};

use super::notes::{probe, Placed};
use super::Ink;
use crate::look::token;

/// What a score vote draws over one take's picture.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Score {
    /// The take's title, which each part's name is read under.
    pub take: String,
    /// The names a press marks: the vote's `parts`.
    pub names: Vec<String>,
    /// His mark on each name: keep (true) or drop.
    pub marks: BTreeMap<String, bool>,
    /// The name Tab is on, ringed.
    pub focus: Option<String>,
    /// Sent: the picture stands back under his marks, and nothing takes a press.
    pub sent: bool,
}

/// The `data-part` an element of a mock's page carries, where it carries one: its key is the name, or the name and its place
/// among the same name (`cards[2]`). An element named by its words or its path has none.
fn name_of(one: &Placed) -> Option<&str> {
    let (_, key) = one.part.id.split_once('#')?;
    let label = one.part.label.as_str();
    let named = key == label || key.strip_prefix(label).is_some_and(|rest| rest.starts_with('[') && rest.ends_with(']'));
    named.then_some(label)
}

/// The elements carrying one of `names`, with the name and where each stands in the window, innermost last.
fn boxes(placed: &[Placed], view: super::View, names: &[String]) -> Vec<(String, Bounds<Pixels>, u32, f32)> {
    let mut found: Vec<(String, Bounds<Pixels>, u32, f32)> = placed
        .iter()
        .filter(|one| !one.node)
        .filter_map(|one| name_of(one).filter(|name| names.iter().any(|wanted| wanted == name)).map(|name| (name.to_string(), view.rect(one.rect), one.depth, one.rect.w * one.rect.h)))
        .collect();
    found.sort_by(|a, b| a.2.cmp(&b.2).then(b.3.total_cmp(&a.3)));
    found
}

/// The innermost of `boxes` under `at`; of two as deep, the smaller.
fn under(boxes: &[(String, Bounds<Pixels>, u32, f32)], at: Point<Pixels>) -> Option<String> {
    boxes.iter().rev().find(|(_, bounds, _, _)| bounds.contains(&at)).map(|(name, ..)| name.clone())
}

/// The name a press at `at` marks on the picture drawn under `key`: the innermost element carrying one of `names`. None off
/// them, or before the picture's page has come.
pub(crate) fn named_at(key: &str, at: Point<Pixels>, names: &[String]) -> Option<String> {
    let probe = probe(key)?;
    under(&boxes(&probe.placed, probe.view, names), at)
}

/// Each element carrying a name: keep a tint and a full hairline in the passed hue with a check, drop the same in the failed
/// hue with an x, no mark nothing but a faint outline under the pointer. The name Tab is on is ringed. Each is named for
/// VoiceOver and the walks, a button while it can be marked.
pub(super) fn paint(ink: &Ink, placed: &[Placed], score: &Score, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut gpui::App) {
    let (look, view) = (ink.look, ink.view);
    if score.sent {
        let veil = look.color(token::BG_SUNKEN);
        window.paint_quad(quad(bounds, px(0.), veil.opacity(0.55), px(0.), gpui::transparent_black(), BorderStyle::Solid));
    }
    let found = boxes(placed, view, &score.names);
    let hovered = if score.sent { None } else { under(&found, window.mouse_position()).filter(|_| bounds.contains(&window.mouse_position())) };
    let (edge, radius) = (look.length(token::BORDER_WIDTH), look.length(token::RADIUS_SM));
    for (name, at, ..) in &found {
        let mark = score.marks.get(name).copied();
        match mark {
            Some(keep) => {
                let hue = look.color(if keep { token::RUN_PASSED } else { token::RUN_FAILED });
                window.paint_quad(quad(*at, radius, hue.opacity(0.16), edge, hue, BorderStyle::Solid));
                let chip = look.length(token::SPACE_4);
                let corner = Bounds::new(point(at.right() - chip - look.length(token::SPACE_1), at.top() + look.length(token::SPACE_1)), size(chip, chip));
                window.paint_quad(quad(corner, chip / 2., look.color(token::BG_RAISED), edge, hue, BorderStyle::Solid));
                let inset = look.length(token::SPACE_1) / 2.;
                let glyph = Bounds::new(point(corner.left() + inset, corner.top() + inset), size(chip - inset * 2., chip - inset * 2.));
                let _ = window.paint_svg(glyph, crate::assets::icon_path(if keep { "check" } else { "x" }), None, TransformationMatrix::unit(), hue, cx);
            }
            None if hovered.as_deref() == Some(name.as_str()) => {
                window.paint_quad(quad(*at, radius, gpui::transparent_black(), edge, look.color(token::BORDER_STRONG), BorderStyle::Solid));
            }
            None => {}
        }
        if score.focus.as_deref() == Some(name.as_str()) {
            let two = edge * 2.;
            let ring = Bounds::new(point(at.left() - two, at.top() - two), size(at.size.width + two * 2., at.size.height + two * 2.));
            window.paint_quad(quad(ring, radius + two, gpui::transparent_black(), two, look.color(token::EDGE_FOCUS), BorderStyle::Solid));
        }
        let said = match mark {
            Some(true) => format!("{}: {name}, kept", score.take),
            Some(false) => format!("{}: {name}, dropped", score.take),
            None => format!("{}: {name}", score.take),
        };
        crate::labels::note(if score.sent { Role::Group } else { Role::Button }, said, *at, Some(radius), window, cx);
    }
    // The pointer moving onto another part, or off them, draws the faint outline again.
    if !score.sent && !found.is_empty() {
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, _| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            let now = under(&found, event.position).filter(|_| bounds.contains(&event.position));
            if now != hovered {
                window.refresh();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::geometry::Rect;
    use crate::scene::Part;

    fn placed(id: &str, label: &str, depth: u32) -> Placed {
        Placed { part: Part { id: id.into(), label: label.into() }, rect: Rect { x: 0., y: 0., w: 10., h: 10. }, depth, node: false }
    }

    #[test]
    fn an_element_is_named_by_its_data_part_and_never_by_its_words() {
        assert_eq!(name_of(&placed("m#cards", "cards", 2)), Some("cards"));
        assert_eq!(name_of(&placed("m#cards[2]", "cards", 2)), Some("cards"), "a repeated name keeps its place apart");
        assert_eq!(name_of(&placed("m#body > p:nth-child(1)", "Weekly status", 2)), None, "words are no name");
    }
}
