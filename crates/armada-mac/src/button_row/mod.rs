//! A row of buttons with a More menu, which he rearranges by holding a button and dragging it: along the row, onto
//! More, or out of the open menu back onto the row. What he moved is kept per place through Customise's store, with
//! Customise on or off, so a restart keeps it. Each move has a key too, from the button's own menu.

mod gesture;
mod menu;
mod placed;
mod view;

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

/// A row as it ships: what stands on it, what its More menu holds, and the place its arrangement is kept under.
pub struct RowSpec {
    pub place: &'static str,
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

    fn shipped_row(&self) -> Vec<&'static str> {
        self.row.iter().map(|one| one.id).collect()
    }

    fn shipped_menu(&self) -> Vec<&'static str> {
        self.menu.iter().map(|one| one.id).collect()
    }
}
