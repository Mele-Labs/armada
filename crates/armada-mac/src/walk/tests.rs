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
    let home = cx.update(|cx| crate::home_fixture::create(cx).expect("the Home fixture"));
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

#[gpui::test]
fn mac_home_splitter_moves_the_rail_and_stops_on_release(cx: &mut TestAppContext) {
    let home = cx.update(|cx| crate::home_fixture::create(cx).expect("the Home fixture"));
    let (_, cx) = cx.add_window_view(move |_, _| Root(home));
    cx.run_until_parked();
    let splitter = |cx: &mut VisualTestContext| cx.update(|window, cx| {
        cx.global::<LabelBook>().find(window.window_handle().window_id(), Role::Splitter, "Resize")
            .expect("the rail splitter").bounds.center()
    });
    let start = splitter(cx);
    let end = gpui::point(start.x + gpui::px(40.), start.y);
    cx.simulate_mouse_down(start, gpui::MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(end, gpui::MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(end, gpui::MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(splitter(cx), end);
    cx.simulate_mouse_move(start, None, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(splitter(cx), end);
}

#[gpui::test]
fn mac_home_drag_handle_inserts_at_a_gap(cx: &mut TestAppContext) {
    let home = cx.update(|cx| crate::home_fixture::create(cx).expect("the Home fixture"));
    let (_, cx) = cx.add_window_view(move |_, _| Root(home));
    cx.run_until_parked();
    let posts = action(cx, "Move Posts");
    let sitting = action(cx, "Move Next sitting");
    let target = cx.update(|window, cx| cx.global::<LabelBook>()
        .find(window.window_handle().window_id(), Role::Group, "Drop block here 1")
        .expect("the gap above Posts").bounds.center());
    assert!(posts.y < sitting.y);
    cx.simulate_mouse_move(sitting, None, Modifiers::none());
    cx.simulate_mouse_down(sitting, gpui::MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(target, gpui::MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_move(target, gpui::MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(target, gpui::MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert!(action(cx, "Move Next sitting").y < action(cx, "Move Posts").y);
}

#[gpui::test]
fn mac_home_can_inspect_rename_and_resize_a_block(cx: &mut TestAppContext) {
    let path = std::env::temp_dir().join(format!("armada-home-layout-{}.json", std::process::id()));
    let home = cx.update(|cx| {
        cx.set_reduce_motion(true);
        gpui_component::init(cx);
        crate::home_fixture::with_layout(cx, Some(path.clone())).expect("the Home fixture")
    });
    let (_, cx) = cx.add_window_view(move |window, cx| {
        home.read(cx).focus.clone().focus(window, cx);
        Root(home)
    });
    cx.run_until_parked();
    let bounds = |cx: &mut VisualTestContext, role, name| cx.update(|window, cx| {
        cx.global::<LabelBook>().find(window.window_handle().window_id(), role, name)
            .unwrap_or_else(|| panic!("Missing {name}")).bounds
    });
    let posts = bounds(cx, Role::Group, "Posts");
    let grip = bounds(cx, Role::Splitter, "Resize Posts").center();
    let end = gpui::point(grip.x, grip.y + gpui::px(40.));
    cx.simulate_mouse_down(grip, gpui::MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(end, gpui::MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(end, gpui::MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert!(bounds(cx, Role::Group, "Posts").size.height > posts.size.height);
    let center = bounds(cx, Role::Group, "Posts").center();
    cx.simulate_mouse_down(center, gpui::MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(center, gpui::MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
    let text = action(cx, "Text");
    cx.simulate_click(text, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_keystrokes("cmd-a");
    cx.simulate_input("Crew posts");
    let apply = action(cx, "Apply");
    cx.simulate_click(apply, Modifiers::none());
    cx.run_until_parked();
    bounds(cx, Role::Group, "Crew posts");
    let defaults = armada_mac_home::Layout::new(vec!["fixture.home.posts".to_owned()]);
    let saved = armada_mac_home::Layout::read(&path, &defaults).expect("reopen the saved arrangement");
    assert_eq!(saved.title("fixture.home.posts"), Some("Crew posts"));
    std::fs::remove_file(path).expect("remove the fixture layout");
}

#[gpui::test]
fn mac_home_can_hide_and_restore_a_block(cx: &mut TestAppContext) {
    let home = cx.update(|cx| {
        gpui_component::init(cx);
        crate::home_fixture::create(cx).expect("the Home fixture")
    });
    let (_, cx) = cx.add_window_view(move |window, cx| {
        home.read(cx).focus.clone().focus(window, cx);
        Root(home)
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("cmd-shift-i");
    cx.run_until_parked();
    let hide = action(cx, crate::words::get("inspector.visible"));
    cx.simulate_click(hide, Modifiers::none());
    cx.run_until_parked();
    assert!(!cx.update(|window, cx| cx.global::<LabelBook>()
        .find(window.window_handle().window_id(), Role::Group, "Posts").is_some()));
    let show = action(cx, crate::words::get("inspector.hidden"));
    cx.simulate_click(show, Modifiers::none());
    cx.run_until_parked();
    assert!(cx.update(|window, cx| cx.global::<LabelBook>()
        .find(window.window_handle().window_id(), Role::Group, "Posts").is_some()));
}

#[gpui::test]
fn mac_home_slash_picker_inserts_a_block_and_saves_its_slot(cx: &mut TestAppContext) {
    let path = std::env::temp_dir().join(format!("armada-home-picker-{}.json", std::process::id()));
    let home = cx.update(|cx| {
        gpui_component::init(cx);
        crate::home_fixture::with_layout(cx, Some(path.clone())).expect("the Home fixture")
    });
    let (_, cx) = cx.add_window_view(move |window, cx| {
        home.read(cx).focus.clone().focus(window, cx);
        Root(home)
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("/");
    cx.run_until_parked();
    let add = action(cx, "Add weekly budget");
    cx.simulate_click(add, Modifiers::none());
    cx.run_until_parked();
    assert!(cx.update(|window, cx| cx.global::<LabelBook>()
        .find(window.window_handle().window_id(), Role::Group, "Weekly budget").is_some()));

    let defaults = armada_mac_home::Layout::with_options(
        vec!["fixture.home.posts".to_owned()],
        ["fixture.home.posts", "fixture.home.budget"].into_iter().map(str::to_owned).collect(),
    );
    let saved = armada_mac_home::Layout::read(&path, &defaults).expect("reopen the saved arrangement");
    assert!(saved.order().iter().any(|id| id == "fixture.home.budget"));
    assert!(!saved.can_insert("fixture.home.budget"));
    std::fs::remove_file(path).expect("remove the fixture layout");
}
