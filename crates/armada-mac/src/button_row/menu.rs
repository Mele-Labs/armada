//! The row's two menus, drawn as Classic's dropdown: More, and a control's own menu of moves.

use gpui::{div, prelude::*, Div, FontWeight, SharedString, Stateful};

use super::gesture::Slots;
use crate::customise::placed::Placed;
use crate::customise::kit::icon;
use crate::look::{token, Look};

/// The box a menu's items stand in.
pub fn menu_box(look: &Look, id: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .flex_col()
        .w(look.length(token::W_MENU))
        .p(look.length(token::SPACE_1))
        .mt(look.length(token::SPACE_1))
        .rounded(look.length(token::RADIUS_LG))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_DEFAULT))
        .bg(look.color(token::BG_OVERLAY))
        .shadow(look.shadows(token::SHADOW_OVERLAY))
        // A press on an item stops here, never reaching what the menu is drawn over.
        .occlude()
}

/// One item: its glyph's slot, then its word. `active` is the one the arrow keys are on.
pub fn item(look: &Look, id: impl Into<SharedString>, word: impl Into<SharedString>, glyph: Option<&'static str>, active: bool) -> Stateful<Div> {
    let ink = look.color(if active { token::FG_DEFAULT } else { token::FG_MUTED });
    let hover = look.color(token::BG_HOVER);
    div()
        .id(id.into())
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_3))
        .h(look.length(token::H_MENU_ITEM))
        .px(look.length(token::SPACE_2))
        .rounded(look.length(token::RADIUS_MD))
        .text_size(look.length(token::TEXT_SM))
        .line_height(look.length(token::LEADING_SM))
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
        .text_color(ink)
        .cursor_pointer()
        .when(active, |one| one.bg(hover))
        .hover(move |style| style.bg(hover))
        .child(div().flex_none().size(look.length(token::SPACE_4)).children(glyph.map(|name| icon(look, name, ink))))
        .child(word.into())
}

/// The moves `id` can make from where it stands, each with its word and the row it leaves: to the end of the other
/// slot, then one step back and one on. A move that changes nothing, or that a slot refuses, is left out.
pub fn moves(placed: &Placed, id: &'static str, slots: Slots) -> Vec<(&'static str, Placed)> {
    let Some(spot) = placed.spot(id) else { return Vec::new() };
    let (other, words) = match spot.slot == slots.row {
        true => (slots.menu, ["button_row.to_more", "button_row.left", "button_row.right"]),
        false => (slots.row, ["button_row.to_row", "button_row.up", "button_row.down"]),
    };
    [placed.to_end(id, other), placed.stepped(id, -1), placed.stepped(id, 1)].into_iter().zip(words).filter_map(|(next, word)| next.map(|next| (word, next))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    use crate::customise::blocks::Block;

    #[test]
    fn button_row_each_control_offers_the_moves_it_can_make() {
        let slots = Slots { row: "ready.answers", menu: "ready.more" };
        let button = Block { kind: "button", home: "ready" };
        let of = |ids: &[&'static str]| ids.iter().map(|id| (*id, button)).collect::<Vec<_>>();
        let shipped = [(slots.row, of(&["good", "more", "explain"])), (slots.menu, of(&["how", "skip"]))];
        let placed = Placed::of(&shipped, Some("more"), &BTreeMap::new());
        let said = |id| moves(&placed, id, slots).into_iter().map(|(word, _)| word).collect::<Vec<_>>();
        assert_eq!(said("good"), ["button_row.to_more", "button_row.right"]);
        assert_eq!(said("explain"), ["button_row.to_more", "button_row.left"]);
        assert_eq!(said("skip"), ["button_row.to_row", "button_row.up"]);
        assert!(said("more").is_empty(), "More stays on the row");
    }
}
