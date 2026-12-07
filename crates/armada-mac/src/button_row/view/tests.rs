//! The row in a window: where its menus open.

use gpui::{div, prelude::*, Bounds, Context, Entity, Modifiers, Pixels, Role, TestAppContext, VisualTestContext, Window};

use crate::customise::{Customise, Setup, Store, Unread};
use crate::labels::{label_root, LabelBook};
use crate::ready::ReadyCard;
use crate::words;

struct Root(Entity<ReadyCard>);

impl Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        label_root(div().size_full().child(self.0.clone()))
    }
}

fn found(role: Role, name: &str, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    cx.update(|window, cx| cx.try_global::<LabelBook>()?.find(window.window_handle().window_id(), role, name).map(|drawn| drawn.bounds))
}

#[gpui::test]
fn button_row_more_opens_below_and_aligned_to_its_button(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        crate::look::init(cx);
    });
    let dir = std::env::temp_dir().join(format!("armada-mac-row-more-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let customise = cx.new(|cx| Customise::new(Some(Store::in_folder(dir)), Setup::shipped(), None, Unread::new(), cx));
    let (_, cx) = cx.add_window_view(move |_, cx| Root(cx.new(|cx| ReadyCard::new(customise, cx))));
    cx.run_until_parked();
    let name = words::get("ready.more");
    let more = found(Role::Button, name, cx).expect("More is drawn");
    assert!(found(Role::Menu, name, cx).is_none(), "the menu is shut");

    cx.simulate_click(more.center(), Modifiers::none());
    cx.run_until_parked();
    let menu = found(Role::Menu, name, cx).expect("the menu opens");
    assert!(more.origin.x > Pixels::ZERO && more.origin.y > Pixels::ZERO, "More stands away from the window's corner: {more:?}");
    assert!(menu.origin.y >= more.bottom_left().y, "under More: {menu:?} {more:?}");
    assert!(menu.origin.y - more.bottom_left().y < more.size.height, "just under it: {menu:?} {more:?}");
    assert_eq!(menu.origin.x, more.origin.x, "lined up with its left edge");
}
