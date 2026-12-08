//! A row of buttons with a More menu, which he rearranges by holding a button and dragging it: along the row, onto
//! More, or out of the open menu back onto the row. The row and the menu are two slots of `blocks.json`, so a move
//! goes only where `accepts` lets it, and what he moved is kept in the layout's slots, with Customise on or off.
//! Each move has a key too, from the button's own menu.

mod gesture;
pub mod menu;
mod view;

use crate::customise::blocks::Block;
use gesture::Slots;

pub use view::{bind, ButtonRow, Pressed};

/// How a control is drawn: Classic's answer buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Approve,
    Secondary,
}

/// One control of a row, by id. Its word has the same id, and its tooltip's word is `tip`.
pub struct Control {
    pub id: &'static str,
    pub tip: &'static str,
    pub icon: Option<&'static str>,
    pub kind: Kind,
}

/// A row as it ships: what stands on it and what its More menu holds. `place` is the row's slot id, and More's id
/// is its menu's.
pub struct RowSpec {
    pub place: &'static str,
    /// The home its buttons belong to, which confines them to its slots.
    pub home: &'static str,
    /// The word id of what the row is, which VoiceOver reads.
    pub name: &'static str,
    /// The control that opens the menu. It stays on the row, and is never carried.
    pub more: &'static str,
    pub row: &'static [Control],
    pub menu: &'static [Control],
}

impl RowSpec {
    pub fn control(&'static self, id: &str) -> Option<&'static Control> {
        self.row.iter().chain(self.menu).find(|one| one.id == id)
    }

    fn slots(&self) -> Slots {
        Slots { row: self.place, menu: self.more }
    }

    /// The row's two slots as they ship, each button a block of kind `button` from the row's home.
    fn shipped(&self) -> Vec<(&'static str, Vec<(&'static str, Block)>)> {
        let block = Block { kind: "button", home: self.home };
        let of = |controls: &'static [Control]| controls.iter().map(|one| (one.id, block)).collect();
        vec![(self.place, of(self.row)), (self.more, of(self.menu))]
    }
}
