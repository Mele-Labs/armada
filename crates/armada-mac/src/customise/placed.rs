//! Where each block of a set of slots stands, in order, worked out from what the slots ship and what the layout
//! kept, and moved one block at a time. Every move asks `blocks::accepts`, so a block goes only where its kind and
//! home let it. No window here.

use std::collections::BTreeMap;

use super::blocks::{accepts, Block};

/// A place a block can go: a slot, and its index there once the moved block has left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub slot: &'static str,
    pub at: usize,
}

/// What a set of slots ships: each slot by id, with its blocks in order.
pub type Shipped = [(&'static str, Vec<(&'static str, Block)>)];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    /// Each slot by id, with the blocks it holds in order.
    pub slots: Vec<(&'static str, Vec<&'static str>)>,
    blocks: Vec<(&'static str, Block)>,
    /// A block that never leaves the slot it ships in, such as the control that opens More.
    pinned: Option<&'static str>,
}

impl Placed {
    /// `shipped` as `kept` arranges it. A block a kept slot names stands there, in that order, where the slot
    /// takes it; one named nowhere, or somewhere it does not fit, keeps its shipped slot, after the ones named. A
    /// block the slots do not ship is left out.
    pub fn of(shipped: &Shipped, pinned: Option<&'static str>, kept: &BTreeMap<String, Vec<String>>) -> Placed {
        let blocks: Vec<(&'static str, Block)> = shipped.iter().flat_map(|(_, blocks)| blocks.iter().copied()).collect();
        let home_of = |id: &str| shipped.iter().find(|(_, blocks)| blocks.iter().any(|(one, _)| *one == id)).map(|(slot, _)| *slot);
        let placed = |slots: &[(&'static str, Vec<&'static str>)], id: &str| slots.iter().any(|(_, ids)| ids.iter().any(|one| *one == id));
        let mut slots: Vec<(&'static str, Vec<&'static str>)> = shipped.iter().map(|(slot, _)| (*slot, Vec::new())).collect();
        for at in 0..slots.len() {
            let slot = slots[at].0;
            for id in kept.get(slot).into_iter().flatten() {
                let Some((id, block)) = blocks.iter().find(|(one, _)| *one == id.as_str()).copied() else { continue };
                let fits = if Some(id) == pinned { home_of(id) == Some(slot) } else { accepts(slot, block) };
                if fits && !placed(&slots, id) {
                    slots[at].1.push(id);
                }
            }
        }
        for (slot, ships) in shipped {
            for (id, _) in ships {
                if !placed(&slots, id) {
                    if let Some((_, ids)) = slots.iter_mut().find(|(one, _)| one == slot) {
                        ids.push(id);
                    }
                }
            }
        }
        Placed { slots, blocks, pinned }
    }

    /// The blocks `slot` holds, in order: none where it is not one of these.
    pub fn slot(&self, slot: &str) -> &[&'static str] {
        self.slots.iter().find(|(one, _)| *one == slot).map_or(&[], |(_, ids)| ids.as_slice())
    }

    pub fn spot(&self, id: &str) -> Option<Spot> {
        self.slots.iter().find_map(|(slot, ids)| ids.iter().position(|one| *one == id).map(|at| Spot { slot, at }))
    }

    pub fn block(&self, id: &str) -> Option<Block> {
        self.blocks.iter().find(|(one, _)| *one == id).map(|(_, block)| *block)
    }

    pub fn movable(&self, id: &str) -> bool {
        Some(id) != self.pinned && self.spot(id).is_some()
    }

    /// Whether `id` may be put in `slot`: one of these slots, and one that takes it.
    pub fn fits(&self, id: &str, slot: &str) -> bool {
        self.movable(id) && self.slots.iter().any(|(one, _)| *one == slot) && self.block(id).is_some_and(|block| accepts(slot, block))
    }

    /// `id` taken from where it stands and put at `to`, or `None` where that changes nothing or is not a move it
    /// can make.
    pub fn moved(&self, id: &'static str, to: Spot) -> Option<Placed> {
        if !self.fits(id, to.slot) {
            return None;
        }
        let mut next = self.clone();
        next.slots.iter_mut().for_each(|(_, ids)| ids.retain(|one| *one != id));
        let (_, ids) = next.slots.iter_mut().find(|(slot, _)| *slot == to.slot)?;
        ids.insert(to.at.min(ids.len()), id);
        (next != *self).then_some(next)
    }

    /// `id` one step along its own slot: back where `by` is negative.
    pub fn stepped(&self, id: &'static str, by: isize) -> Option<Placed> {
        let from = self.spot(id)?;
        let at = from.at.checked_add_signed(by)?;
        self.moved(id, Spot { slot: from.slot, at })
    }

    /// `id` at the end of `slot`.
    pub fn to_end(&self, id: &'static str, slot: &'static str) -> Option<Placed> {
        self.moved(id, Spot { slot, at: usize::MAX })
    }

    /// `id` at the end of the next slot after its own that takes it, round to the first.
    pub fn to_next(&self, id: &'static str) -> Option<Placed> {
        let from = self.slots.iter().position(|(slot, _)| Some(*slot) == self.spot(id).map(|spot| spot.slot))?;
        let count = self.slots.len();
        (1..count).map(|step| self.slots[(from + step) % count].0).find(|slot| self.fits(id, slot)).and_then(|slot| self.to_end(id, slot))
    }

    /// What the layout keeps for these slots.
    pub fn kept(&self) -> BTreeMap<String, Vec<String>> {
        self.slots.iter().map(|(slot, ids)| (slot.to_string(), ids.iter().map(|id| id.to_string()).collect())).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUTTON: Block = Block { kind: "button", home: "ready" };
    const ROW: &str = "ready.answers";
    const MENU: &str = "ready.more";
    const MORE: Option<&str> = Some("more");

    fn shipped() -> Vec<(&'static str, Vec<(&'static str, Block)>)> {
        let of = |ids: &[&'static str]| ids.iter().map(|id| (*id, BUTTON)).collect();
        vec![(ROW, of(&["good", "changes", "more", "explain", "discuss"])), (MENU, of(&["how", "skip", "remind"]))]
    }

    fn placed() -> Placed {
        Placed::of(&shipped(), MORE, &BTreeMap::new())
    }

    #[test]
    fn button_row_a_button_dropped_on_more_goes_to_the_end_of_its_menu() {
        let placed = placed().to_end("explain", MENU).expect("a move");
        assert_eq!(placed.slot(ROW), ["good", "changes", "more", "discuss"]);
        assert_eq!(placed.slot(MENU), ["how", "skip", "remind", "explain"]);
        let placed = placed.to_next("discuss").expect("a move");
        assert_eq!(placed.slot(MENU), ["how", "skip", "remind", "explain", "discuss"]);
    }

    #[test]
    fn button_row_an_item_dragged_out_of_the_menu_stands_where_it_was_dropped() {
        let placed = placed().moved("skip", Spot { slot: ROW, at: 1 }).expect("a move");
        assert_eq!(placed.slot(ROW), ["good", "skip", "changes", "more", "explain", "discuss"]);
        assert_eq!(placed.slot(MENU), ["how", "remind"]);
    }

    #[test]
    fn button_row_reorders_along_the_row_and_in_the_menu() {
        let placed = placed().moved("discuss", Spot { slot: ROW, at: 0 }).expect("a move");
        assert_eq!(placed.slot(ROW), ["discuss", "good", "changes", "more", "explain"]);
        let placed = placed.stepped("remind", -1).expect("a step");
        assert_eq!(placed.slot(MENU), ["how", "remind", "skip"]);
        assert_eq!(placed.stepped("how", -1), None, "nothing is before the first");
        assert_eq!(placed.stepped("explain", 1), None, "nothing is after the last");
    }

    #[test]
    fn button_row_a_drop_that_changes_nothing_or_moves_more_is_no_move() {
        let placed = placed();
        assert_eq!(placed.moved("changes", Spot { slot: ROW, at: 1 }), None);
        assert_eq!(placed.to_end("more", MENU), None);
        assert_eq!(placed.moved("nowhere", Spot { slot: ROW, at: 0 }), None);
    }

    #[test]
    fn button_row_a_drop_on_a_slot_that_does_not_take_it_springs_back() {
        let mut slots = shipped();
        slots.push(("rail.buttons", vec![("rail.voyages", Block { kind: "button", home: "app" })]));
        let placed = Placed::of(&slots, MORE, &BTreeMap::new());
        assert!(!placed.fits("explain", "rail.buttons"), "a card's button stays in its card");
        assert_eq!(placed.to_end("explain", "rail.buttons"), None);
        assert_eq!(placed.to_end("rail.voyages", MENU), None, "and the app's button stays out of the card");
        assert_eq!(placed.to_next("rail.voyages"), None, "it has nowhere else to go");
        assert_eq!(placed.to_end("explain", "thread"), None, "a slot these are not");
    }

    #[test]
    fn button_row_kept_reads_back_as_it_was_left() {
        let placed = placed().to_end("explain", MENU).and_then(|placed| placed.moved("skip", Spot { slot: ROW, at: 0 })).expect("two moves");
        assert_eq!(Placed::of(&shipped(), MORE, &placed.kept()), placed);
    }

    #[test]
    fn button_row_a_hand_edit_moves_what_fits_and_leaves_the_rest_where_it_shipped() {
        let kept: BTreeMap<String, Vec<String>> = [
            (ROW.to_string(), vec!["explain".into(), "gone".into()]),
            (MENU.to_string(), vec!["good".into(), "more".into(), "good".into()]),
            ("rail.buttons".to_string(), vec!["discuss".into()]),
        ]
        .into();
        let placed = Placed::of(&shipped(), MORE, &kept);
        assert_eq!(placed.slot(ROW), ["explain", "changes", "more", "discuss"], "More stays on its row");
        assert_eq!(placed.slot(MENU), ["good", "how", "skip", "remind"]);
    }
}
