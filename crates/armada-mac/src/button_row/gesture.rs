//! Where a carried control would land, read from where each control was drawn last frame, and the line that shows
//! it. No window here: the view hands in the bounds it measured.

use gpui::{point, size, Bounds, Pixels, Point};

use super::placed::{Placed, Side, Spot};

/// Where the row's parts were drawn, in window points.
#[derive(Clone, Debug, Default)]
pub struct Spots {
    pub row: Vec<(&'static str, Bounds<Pixels>)>,
    pub row_area: Option<Bounds<Pixels>>,
    pub more: Option<Bounds<Pixels>>,
    pub menu: Vec<(&'static str, Bounds<Pixels>)>,
    pub menu_area: Option<Bounds<Pixels>>,
}

impl Spots {
    pub fn clear(&mut self) {
        *self = Spots::default();
    }

    pub fn of(&self, id: &str) -> Option<Bounds<Pixels>> {
        self.row.iter().chain(&self.menu).find(|(one, _)| *one == id).map(|(_, bounds)| *bounds)
    }
}

/// A control picked up and carried.
#[derive(Clone, Debug)]
pub struct Lift {
    pub id: &'static str,
    /// The pointer, less the control's top left when it was picked up: the ghost keeps that grip.
    pub grip: Point<Pixels>,
    pub pointer: Point<Pixels>,
    pub target: Option<Spot>,
    /// Whether More was open when it was picked up, so putting it back leaves it so.
    pub menu_was_open: bool,
}

impl Lift {
    /// What the row is once it is let go: `None` where it goes back where it was.
    pub fn drop(&self, placed: &Placed) -> Option<Placed> {
        self.target.and_then(|to| placed.moved(self.id, to))
    }
}

/// Where `moved` lands with the pointer at `pointer`: into the open menu by height, onto More at the menu's end, or
/// along the row by width. The row reaches `slack` past its own top and bottom. `None` anywhere else.
pub fn target(pointer: Point<Pixels>, moved: &str, spots: &Spots, slack: Pixels) -> Option<Spot> {
    let others = |side: &[(&'static str, Bounds<Pixels>)]| side.iter().filter(|(id, _)| *id != moved).map(|(_, bounds)| *bounds).collect::<Vec<_>>();
    if spots.menu_area.is_some_and(|area| area.contains(&pointer)) {
        let at = others(&spots.menu).iter().filter(|bounds| bounds.center().y < pointer.y).count();
        return Some(Spot { side: Side::Menu, at });
    }
    if spots.more.is_some_and(|more| more.contains(&pointer)) {
        return Some(Spot { side: Side::Menu, at: others(&spots.menu).len() });
    }
    let row = spots.row_area.map(|area| Bounds { origin: point(area.origin.x, area.origin.y - slack), size: size(area.size.width, area.size.height + slack * 2.) });
    if row.is_some_and(|area| area.contains(&pointer)) {
        let at = others(&spots.row).iter().filter(|bounds| bounds.center().x < pointer.x).count();
        return Some(Spot { side: Side::Row, at });
    }
    None
}

/// The line drawn where a carried control would land, `thick` across: upright between two of the row's controls,
/// level between two of the menu's items. None where the landing is More with its menu shut.
pub fn marker(to: Spot, moved: &str, spots: &Spots, thick: Pixels) -> Option<Bounds<Pixels>> {
    let side = match to.side {
        Side::Row => &spots.row,
        Side::Menu if spots.menu_area.is_some() => &spots.menu,
        Side::Menu => return None,
    };
    let others: Vec<Bounds<Pixels>> = side.iter().filter(|(id, _)| *id != moved).map(|(_, bounds)| *bounds).collect();
    let half = thick * 0.5;
    match to.side {
        Side::Row => {
            let (x, of) = match (others.get(to.at), others.get(to.at.wrapping_sub(1))) {
                (Some(next), Some(prev)) => ((prev.right() + next.left()) * 0.5, *next),
                (Some(next), None) => (next.left() - thick, *next),
                (None, Some(prev)) => (prev.right() + thick, *prev),
                (None, None) => return None,
            };
            Some(Bounds { origin: point(x - half, of.top()), size: size(thick, of.size.height) })
        }
        Side::Menu => {
            let area = spots.menu_area?;
            let y = match (others.get(to.at), others.get(to.at.wrapping_sub(1))) {
                (Some(next), Some(prev)) => (prev.bottom() + next.top()) * 0.5,
                (Some(next), None) => next.top(),
                (None, Some(prev)) => prev.bottom(),
                (None, None) => area.top() + half,
            };
            let pad = others.first().map_or(Pixels::default(), |one| one.left() - area.left());
            Some(Bounds { origin: point(area.left() + pad, y - half), size: size(area.size.width - pad * 2., thick) })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    fn at(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds { origin: point(px(x), px(y)), size: size(px(w), px(h)) }
    }

    /// Three controls along a row at y 100, More the second; a menu of two under More.
    fn spots(menu_open: bool) -> Spots {
        Spots {
            row: vec![("good", at(0., 100., 80., 28.)), ("more", at(90., 100., 60., 28.)), ("explain", at(160., 100., 70., 28.))],
            row_area: Some(at(0., 100., 230., 28.)),
            more: Some(at(90., 100., 60., 28.)),
            menu: if menu_open { vec![("how", at(90., 132., 200., 28.)), ("skip", at(90., 160., 200., 28.))] } else { Vec::new() },
            menu_area: menu_open.then(|| at(86., 128., 208., 64.)),
        }
    }

    #[test]
    fn button_row_the_pointer_over_more_lands_at_the_end_of_its_menu() {
        let to = target(point(px(120.), px(110.)), "explain", &spots(false), px(8.)).expect("a landing");
        assert_eq!(to.side, Side::Menu);
        assert_eq!(marker(to, "explain", &spots(false), px(2.)), None, "More shut shows no line: More lights instead");
    }

    #[test]
    fn button_row_the_pointer_along_the_row_lands_between_the_two_it_is_between() {
        let to = target(point(px(200.), px(96.)), "good", &spots(false), px(8.));
        assert_eq!(to, Some(Spot { side: Side::Row, at: 2 }), "past More's middle, with good itself left out");
        let to = target(point(px(5.), px(110.)), "explain", &spots(false), px(8.));
        assert_eq!(to, Some(Spot { side: Side::Row, at: 0 }));
        let line = marker(Spot { side: Side::Row, at: 0 }, "explain", &spots(false), px(2.)).expect("a line");
        assert!(line.right() <= px(0.) && line.size.height == px(28.), "{line:?}");
    }

    #[test]
    fn button_row_the_pointer_in_the_open_menu_lands_by_height() {
        let to = target(point(px(150.), px(170.)), "explain", &spots(true), px(8.));
        assert_eq!(to, Some(Spot { side: Side::Menu, at: 1 }));
        let line = marker(Spot { side: Side::Menu, at: 1 }, "explain", &spots(true), px(2.)).expect("a line");
        assert_eq!(line.center().y, px(160.));
    }

    #[test]
    fn button_row_the_pointer_anywhere_else_puts_it_back() {
        assert_eq!(target(point(px(400.), px(400.)), "good", &spots(true), px(8.)), None);
        assert_eq!(target(point(px(100.), px(60.)), "good", &spots(false), px(8.)), None, "above the row's slack");
        let lift = Lift { id: "good", grip: Point::default(), pointer: Point::default(), target: None, menu_was_open: false };
        assert_eq!(lift.drop(&Placed::of(&["good", "more"], &["how"], "more", None)), None);
    }
}
