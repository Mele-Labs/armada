//! Where each control of a row stands: on the row or in More, in order. Worked out from what the row ships and what
//! the layout kept, and moved one control at a time. No window here.

use crate::customise::layout::Buttons;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Row,
    Menu,
}

/// A place a control can go: a side, and its index there once the moved control has left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub side: Side,
    pub at: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub row: Vec<&'static str>,
    pub menu: Vec<&'static str>,
    /// The control that opens the menu, which never goes into it.
    more: &'static str,
}

impl Placed {
    /// The shipped `row` and `menu` as `kept` arranges them. An id in its `more` list is in the menu, one in its
    /// `order` is on the row, and one it names nowhere keeps its shipped side, after the ones it names. An id the
    /// row does not ship is left out.
    pub fn of(row: &[&'static str], menu: &[&'static str], more: &'static str, kept: Option<&Buttons>) -> Placed {
        let shipped: Vec<&'static str> = row.iter().chain(menu).copied().collect();
        let known = |id: &String| shipped.iter().find(|one| **one == id.as_str()).copied();
        let (mut on_row, mut in_menu) = (Vec::new(), Vec::new());
        if let Some(kept) = kept {
            for id in kept.more.iter().filter_map(known) {
                if id != more && !in_menu.contains(&id) {
                    in_menu.push(id);
                }
            }
            for id in kept.order.iter().filter_map(known) {
                if !in_menu.contains(&id) && !on_row.contains(&id) {
                    on_row.push(id);
                }
            }
        }
        for id in row {
            if !on_row.contains(id) && !in_menu.contains(id) {
                on_row.push(id);
            }
        }
        for id in menu {
            if !on_row.contains(id) && !in_menu.contains(id) {
                in_menu.push(id);
            }
        }
        Placed { row: on_row, menu: in_menu, more }
    }

    pub fn spot(&self, id: &str) -> Option<Spot> {
        if let Some(at) = self.row.iter().position(|one| *one == id) {
            return Some(Spot { side: Side::Row, at });
        }
        self.menu.iter().position(|one| *one == id).map(|at| Spot { side: Side::Menu, at })
    }

    pub fn movable(&self, id: &str) -> bool {
        id != self.more && self.spot(id).is_some()
    }

    /// `id` taken from where it stands and put at `to`, or `None` where that changes nothing or is not a move it
    /// can make.
    pub fn moved(&self, id: &'static str, to: Spot) -> Option<Placed> {
        if !self.movable(id) {
            return None;
        }
        let mut next = self.clone();
        next.row.retain(|one| *one != id);
        next.menu.retain(|one| *one != id);
        let side = match to.side {
            Side::Row => &mut next.row,
            Side::Menu => &mut next.menu,
        };
        side.insert(to.at.min(side.len()), id);
        (next != *self).then_some(next)
    }

    /// `id` one step along its own side: back where `by` is negative.
    pub fn stepped(&self, id: &'static str, by: isize) -> Option<Placed> {
        let from = self.spot(id)?;
        let at = from.at.checked_add_signed(by)?;
        self.moved(id, Spot { side: from.side, at })
    }

    /// `id` to the other side, at its end.
    pub fn crossed(&self, id: &'static str) -> Option<Placed> {
        let side = match self.spot(id)?.side {
            Side::Row => Side::Menu,
            Side::Menu => Side::Row,
        };
        self.moved(id, Spot { side, at: usize::MAX })
    }

    /// What the layout keeps: the row's order and the menu's, with what `before` hid still hidden.
    pub fn kept(&self, before: Option<&Buttons>) -> Buttons {
        Buttons {
            order: self.row.iter().map(|id| id.to_string()).collect(),
            hidden: before.map(|before| before.hidden.clone()).unwrap_or_default(),
            more: self.menu.iter().map(|id| id.to_string()).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW: [&str; 5] = ["good", "changes", "more", "explain", "discuss"];
    const MENU: [&str; 3] = ["how", "skip", "remind"];

    fn shipped() -> Placed {
        Placed::of(&ROW, &MENU, "more", None)
    }

    #[test]
    fn button_row_a_button_dropped_on_more_goes_to_the_end_of_its_menu() {
        let placed = shipped().moved("explain", Spot { side: Side::Menu, at: usize::MAX }).expect("a move");
        assert_eq!(placed.row, ["good", "changes", "more", "discuss"]);
        assert_eq!(placed.menu, ["how", "skip", "remind", "explain"]);
        let placed = placed.crossed("discuss").expect("a move");
        assert_eq!(placed.menu, ["how", "skip", "remind", "explain", "discuss"]);
    }

    #[test]
    fn button_row_an_item_dragged_out_of_the_menu_stands_where_it_was_dropped() {
        let placed = shipped().moved("skip", Spot { side: Side::Row, at: 1 }).expect("a move");
        assert_eq!(placed.row, ["good", "skip", "changes", "more", "explain", "discuss"]);
        assert_eq!(placed.menu, ["how", "remind"]);
    }

    #[test]
    fn button_row_reorders_along_the_row_and_in_the_menu() {
        let placed = shipped().moved("discuss", Spot { side: Side::Row, at: 0 }).expect("a move");
        assert_eq!(placed.row, ["discuss", "good", "changes", "more", "explain"]);
        let placed = placed.stepped("good", 1).expect("a step");
        assert_eq!(placed.row, ["discuss", "changes", "good", "more", "explain"]);
        let placed = placed.stepped("remind", -1).expect("a step");
        assert_eq!(placed.menu, ["how", "remind", "skip"]);
        assert_eq!(placed.stepped("how", -1), None, "nothing is before the first");
        assert_eq!(placed.stepped("explain", 1), None, "nothing is after the last");
    }

    #[test]
    fn button_row_a_drop_that_changes_nothing_or_moves_more_is_no_move() {
        let placed = shipped();
        assert_eq!(placed.moved("changes", Spot { side: Side::Row, at: 1 }), None);
        assert_eq!(placed.moved("more", Spot { side: Side::Menu, at: 0 }), None);
        assert_eq!(placed.moved("more", Spot { side: Side::Row, at: 0 }), None);
        assert_eq!(placed.moved("nowhere", Spot { side: Side::Row, at: 0 }), None);
    }

    #[test]
    fn button_row_kept_reads_back_as_it_was_left() {
        let placed = shipped().crossed("explain").and_then(|placed| placed.moved("skip", Spot { side: Side::Row, at: 0 })).expect("two moves");
        let before = Buttons { hidden: vec!["discuss".into()], ..Buttons::default() };
        let kept = placed.kept(Some(&before));
        assert_eq!(kept.hidden, ["discuss"]);
        assert_eq!(Placed::of(&ROW, &MENU, "more", Some(&kept)), placed);
    }

    #[test]
    fn button_row_what_the_kept_lists_leave_out_keeps_its_shipped_side() {
        let kept = Buttons { order: vec!["explain".into(), "gone".into()], more: vec!["good".into(), "more".into(), "good".into()], ..Buttons::default() };
        let placed = Placed::of(&ROW, &MENU, "more", Some(&kept));
        assert_eq!(placed.row, ["explain", "changes", "more", "discuss"]);
        assert_eq!(placed.menu, ["good", "how", "skip", "remind"]);
    }
}
