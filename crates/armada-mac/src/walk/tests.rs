use gpui::{prelude::*, Context, Entity, Modifiers, Role, TestAppContext, VisualTestContext, Window};

use crate::{home_fixture::HomeFixture, labels::LabelBook};

struct Root(Entity<HomeFixture>);

impl Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.0.clone()
    }
}

fn action(cx: &mut VisualTestContext, name: &str) -> gpui::Point<gpui::Pixels> {
    cx.update(|window, cx| cx.global::<LabelBook>()
        .find(window.window_handle().window_id(), Role::Button, name)
        .unwrap_or_else(|| panic!("No button named {name}")).bounds.center())
}

#[gpui::test]
fn mac_home_accepts_direct_pointer_and_keyboard_input(cx: &mut TestAppContext) {
    let home = cx.update(|cx| HomeFixture::create(cx).expect("the Home fixture"));
    let view = home.clone();
    let (_, cx) = cx.add_window_view(move |window, cx| {
        view.read(cx).focus.clone().focus(window, cx);
        Root(view)
    });
    cx.run_until_parked();
    let open = action(cx, "Open sitting");
    cx.simulate_mouse_move(open, None, Modifiers::none());
    cx.simulate_click(open, Modifiers::none());
    cx.run_until_parked();
    let back = action(cx, "Back to Home");
    cx.simulate_click(back, Modifiers::none());
    cx.run_until_parked();
    action(cx, "Open sitting");
    cx.simulate_keystrokes("tab enter");
    cx.run_until_parked();
    action(cx, "Back to Home");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    action(cx, "Open sitting");
    cx.simulate_keystrokes("cmd-]");
    cx.run_until_parked();
    action(cx, "Back to Home");
    cx.simulate_keystrokes("cmd-[");
    cx.run_until_parked();
    action(cx, "Open sitting");
}
