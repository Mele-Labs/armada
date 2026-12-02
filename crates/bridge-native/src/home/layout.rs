//! Where the home's blocks stand when Fleet kept no layout, and how a Needs block's old scope word is read from the one it did.
//!
//! **A Needs block saved before 1 Dec 2026 may carry a scope in its `view` word**, as `<view>:<scope>`, such as `cards:all`.
//! The block has no scope now (the owner: the window is always on one project), so the word is dropped as the layout is read
//! and the block shows the window's project; the next save writes the view alone.

use ipc::BoardLayout;

use super::HomeBlockKind;
use crate::grid::{Layout, Placed, View};

pub type HomeLayout = Layout<HomeBlockKind>;
pub type HomePlaced = Placed<HomeBlockKind>;

/// What the home draws until Fleet has one he saved: the Needs cards across the top, then the System overview and the floor
/// plan each across the whole width. The System overview keeps its panel beside its graph only where it has the room, as on
/// the Project board, where it is full width too.
pub fn preset() -> HomeLayout {
    let mut layout = Layout {
        blocks: vec![
            Placed::new(HomeBlockKind::NeedsCards, 0, 0, 6, 2, View::Cards),
            Placed::new(HomeBlockKind::SystemOverview, 0, 2, 6, 4, View::Graph),
            Placed::new(HomeBlockKind::FloorPlan, 0, 6, 6, 4, View::Picture),
        ],
    };
    layout.settle(None);
    layout
}

/// The layout Fleet kept with any scope word taken off each Needs block's `view`. Other words stay as written, so
/// `Layout::from_wire` treats them as it treats any.
pub fn plain(kept: &BoardLayout) -> BoardLayout {
    let mut plain = kept.clone();
    for block in plain.blocks.iter_mut().filter(|block| block.kind == HomeBlockKind::NeedsCards.slug()) {
        if let Some((view, _)) = block.view.split_once(':') {
            block.view = view.to_string();
        }
    }
    plain
}
