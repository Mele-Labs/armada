//! The Cockpit's home: the grid it draws, the layout it keeps on Fleet and reads back, and its place on the Cockpit's right side.

use std::time::Duration;

use gpui::{div, prelude::*, AnyView, Bounds, Context, Entity, Modifiers, Pixels, Render, Role, TestAppContext, VisualTestContext, Window};
use ipc::BoardLayout;

use super::super::layout::{plain, preset};
use super::{HomeScreen, SAVE_AFTER};
use crate::features::{mock, FeaturesScreen};
use crate::grid::View;
use crate::home::HomeBlockKind;
use crate::jobs::{JobsList, JobsScreen};
use crate::cockpit::CockpitScreen;

fn ready(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        crate::look::init(cx);
        crate::keymap::install(&crate::keymap::Rebinding::default(), cx);
        crate::titlebar::bind(cx);
        crate::hand_in_screens(cx);
    });
}

/// The window's outermost element, which clears the book of what was drawn each frame, as the app's own root does.
struct Rooted(AnyView);

impl Render for Rooted {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        crate::labels::label_root(div().size_full().child(self.0.clone()))
    }
}

fn redraw(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

fn find(cx: &mut VisualTestContext, role: Role, name: &str) -> Option<Bounds<Pixels>> {
    cx.update(|window, cx| cx.try_global::<crate::labels::LabelBook>().and_then(|book| book.find(window.window_handle().window_id(), role, name)).map(|one| one.bounds))
}

fn drawn(cx: &mut VisualTestContext, role: Role, name: &str) -> bool {
    find(cx, role, name).is_some()
}

fn press(cx: &mut VisualTestContext, role: Role, name: &str) {
    let at = find(cx, role, name).unwrap_or_else(|| panic!("{name} is drawn")).center();
    cx.simulate_click(at, Modifiers::none());
    redraw(cx);
}

/// The home alone on the mock Fleet, with the Jobs the walks use.
fn home_alone(cx: &mut TestAppContext) -> (Entity<HomeScreen>, &mut VisualTestContext) {
    ready(cx);
    let mut held = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let records = crate::mock::jobs("jobs-many").expect("the fixture decodes");
        let list = cx.new(|cx| JobsList::mock(&records, cx));
        let features = cx.new(|cx| FeaturesScreen::mock_holding(mock::floor_library(), window, cx));
        let home = cx.new(|cx| HomeScreen::mock(features, list, cx));
        held = Some(home.clone());
        Rooted(home.into())
    });
    cx.simulate_resize(gpui::size(gpui::px(1280.), gpui::px(1400.)));
    redraw(cx);
    (held.expect("the home was made"), cx)
}

fn kinds(home: &Entity<HomeScreen>, cx: &mut VisualTestContext) -> Vec<HomeBlockKind> {
    home.read_with(cx, |home, _| home.layout().blocks.iter().map(|placed| placed.kind).collect())
}

/// Wait out the save, as the clock runs.
fn kept_after_wait(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(SAVE_AFTER + Duration::from_millis(10));
    redraw(cx);
}

// -- the preset ----------------------------------------------------------------------------------

#[gpui::test]
fn with_nothing_kept_the_home_is_the_preset_and_nothing_is_saved_for_looking_at_it(cx: &mut TestAppContext) {
    let (home, cx) = home_alone(cx);
    assert_eq!(kinds(&home, cx), [HomeBlockKind::NeedsCards, HomeBlockKind::SystemOverview, HomeBlockKind::FloorPlan]);
    assert!(!home.read_with(cx, |home, _| home.is_edited()), "it is the preset, not a layout he kept");
    for title in ["Needs you", "Floor plan", "System overview"] {
        assert!(drawn(cx, Role::Region, title), "{title} is drawn");
    }
    assert!(!drawn(cx, Role::Region, "System stats"), "System stats is not on the preset");
    let first = home.read_with(cx, |home, _| home.layout().block(HomeBlockKind::NeedsCards).copied()).expect("needs block");
    assert_eq!((first.x, first.y, first.w), (0, 0, 6), "the Needs cards run the full width at the top");
    press(cx, Role::Button, "Edit");
    press(cx, Role::Button, "Done");
    kept_after_wait(cx);
    assert!(home.read_with(cx, |home, _| home.kept().is_none()), "Edit and Done change nothing, so nothing is sent");
}

// -- the empty state, add and hide -----------------------------------------------------------------

#[gpui::test]
fn hiding_every_block_shows_nothing_here_yet_with_add_block(cx: &mut TestAppContext) {
    let (home, cx) = home_alone(cx);
    press(cx, Role::Button, "Edit");
    for title in ["Needs you", "Floor plan", "System overview"] {
        press(cx, Role::Button, &format!("Hide {title}"));
    }
    assert!(kinds(&home, cx).is_empty());
    assert!(drawn(cx, Role::Status, "Nothing here yet"), "the empty state says so");
    assert!(drawn(cx, Role::Button, "Add block"), "and offers the way back");
    assert!(!drawn(cx, Role::Region, "Floor plan"));
}

#[test]
fn a_block_is_hidden_only_where_the_preset_draws_it_and_his_layout_does_not() {
    let mut layout = preset();
    assert!(super::left_off(&layout).is_empty());
    layout.hide(HomeBlockKind::FloorPlan);
    assert_eq!(super::left_off(&layout), [HomeBlockKind::FloorPlan], "System stats ships off, so it is no hide of his");
}

#[gpui::test]
fn add_block_lists_the_kinds_that_are_off_the_grid_and_a_pick_puts_it_on(cx: &mut TestAppContext) {
    let (home, cx) = home_alone(cx);
    press(cx, Role::Button, "Edit");
    press(cx, Role::Button, "Hide Floor plan");
    assert!(!drawn(cx, Role::Region, "Floor plan"));
    press(cx, Role::Button, "Add block");
    assert!(drawn(cx, Role::Menu, "Blocks to add"));
    assert!(drawn(cx, Role::MenuItem, "Floor plan") && drawn(cx, Role::MenuItem, "System stats"), "the kinds that are off");
    assert!(!drawn(cx, Role::MenuItem, "Needs you"), "a kind on the grid is not offered");
    press(cx, Role::MenuItem, "Floor plan");
    assert!(kinds(&home, cx).contains(&HomeBlockKind::FloorPlan));
    assert!(drawn(cx, Role::Region, "Floor plan"));
    assert!(!drawn(cx, Role::Menu, "Blocks to add"), "the menu shuts on a pick");
}

#[gpui::test]
fn the_grid_stands_as_far_from_the_right_edge_as_from_the_left(cx: &mut TestAppContext) {
    let (_, cx) = home_alone(cx);
    let home = find(cx, Role::Group, "Home").expect("the home is drawn");
    let needs = find(cx, Role::Region, "Needs you").expect("the Needs block runs the full width");
    let left = needs.left() - home.left();
    let right = home.right() - needs.right();
    assert!((right - left).abs() < gpui::px(1.), "the grid's right margin {right:?} is its left margin {left:?}");
}

#[gpui::test]
fn the_add_block_menu_shuts_on_a_press_outside_it(cx: &mut TestAppContext) {
    let (home, cx) = home_alone(cx);
    press(cx, Role::Button, "Edit");
    press(cx, Role::Button, "Hide Floor plan");
    press(cx, Role::Button, "Add block");
    assert!(drawn(cx, Role::Menu, "Blocks to add"));
    let below = find(cx, Role::Group, "Home").expect("the home is drawn").bottom_left() + gpui::point(gpui::px(40.), gpui::px(-40.));
    cx.simulate_click(below, Modifiers::none());
    redraw(cx);
    assert!(!drawn(cx, Role::Menu, "Blocks to add"), "a press outside the menu shuts it");
    assert!(!kinds(&home, cx).contains(&HomeBlockKind::FloorPlan), "and puts nothing on the grid");
}

#[gpui::test]
fn from_the_empty_state_add_block_brings_a_block_back(cx: &mut TestAppContext) {
    let (home, cx) = home_alone(cx);
    home.update(cx, |home, cx| home.edit_layout(|layout| layout.blocks.clear(), cx));
    redraw(cx);
    assert!(drawn(cx, Role::Status, "Nothing here yet"));
    press(cx, Role::Button, "Add block");
    press(cx, Role::MenuItem, "System stats");
    assert_eq!(kinds(&home, cx), [HomeBlockKind::SystemStats]);
    assert!(!drawn(cx, Role::Status, "Nothing here yet"));
    assert!(drawn(cx, Role::Region, "System stats"));
}

#[gpui::test]
fn the_needs_block_switches_between_cards_and_lines(cx: &mut TestAppContext) {
    let (home, cx) = home_alone(cx);
    assert!(drawn(cx, Role::Group, "View of Needs you"), "the Needs block has a view switch");
    assert!(!drawn(cx, Role::Group, "View of Floor plan"), "a block with one view has none");
    press(cx, Role::Button, "List view of Needs you");
    let view = home.read_with(cx, |home, _| home.layout().block(HomeBlockKind::NeedsCards).map(|one| one.view));
    assert_eq!(view, Some(View::List));
}

// -- the layout on Fleet ---------------------------------------------------------------------------------

#[gpui::test]
fn a_change_is_sent_whole_once_the_grid_has_stood_still_and_read_back_as_it_was(cx: &mut TestAppContext) {
    let (home, cx) = home_alone(cx);
    press(cx, Role::Button, "Edit");
    press(cx, Role::Button, "Hide Floor plan");
    cx.executor().advance_clock(SAVE_AFTER / 3);
    assert!(home.read_with(cx, |home, _| home.kept().is_none()), "not sent while the grid may still move");
    kept_after_wait(cx);
    let kept = home.read_with(cx, |home, _| home.kept().cloned()).expect("Fleet kept the layout");
    let sent: Vec<&str> = kept.blocks.iter().map(|block| block.kind.as_str()).collect();
    assert_eq!(sent, ["needs-cards", "system-overview"]);
    // Another window's read of it: the same layout comes back.
    home.update(cx, |home, cx| {
        home.stored.layout = preset();
        home.reread_layout(cx);
    });
    assert_eq!(kinds(&home, cx), [HomeBlockKind::NeedsCards, HomeBlockKind::SystemOverview]);
    assert!(home.read_with(cx, |home, _| home.is_edited()));
}

#[gpui::test]
fn a_read_that_comes_while_a_change_is_unsent_leaves_the_change(cx: &mut TestAppContext) {
    let (home, cx) = home_alone(cx);
    press(cx, Role::Button, "Edit");
    press(cx, Role::Button, "Hide Floor plan");
    home.update(cx, |home, cx| home.apply_kept(None, cx));
    assert!(!kinds(&home, cx).contains(&HomeBlockKind::FloorPlan), "his change stands over Fleet's answer");
}

#[gpui::test]
fn a_layout_with_blocks_this_build_does_not_know_sends_them_back_as_they_came(cx: &mut TestAppContext) {
    let (home, cx) = home_alone(cx);
    let block = |kind: &str, y: u8, view: &str| ipc::BoardBlock { kind: kind.into(), x: 0, y, w: 3, h: 2, view: view.into() };
    let kept = BoardLayout { blocks: vec![block("needs-cards", 0, "cards"), block("weather", 2, "graph")] };
    home.update(cx, |home, cx| home.apply_kept(Some(kept), cx));
    redraw(cx);
    assert_eq!(kinds(&home, cx), [HomeBlockKind::NeedsCards]);
    press(cx, Role::Button, "Edit");
    press(cx, Role::Button, "Add block");
    press(cx, Role::MenuItem, "Floor plan");
    kept_after_wait(cx);
    let sent = home.read_with(cx, |home, _| home.kept().cloned()).expect("kept");
    assert!(sent.blocks.iter().any(|block| block.kind == "weather"), "the stranger goes back");
}

// -- the Needs block's old scope -------------------------------------------------------------------------

#[gpui::test]
fn a_layout_saved_with_the_all_scope_still_loads_and_the_next_save_drops_the_word(cx: &mut TestAppContext) {
    let (home, cx) = home_alone(cx);
    let block = |kind: &str, y: u8, view: &str| ipc::BoardBlock { kind: kind.into(), x: 0, y, w: 6, h: 2, view: view.into() };
    let kept = BoardLayout { blocks: vec![block("needs-cards", 0, "list:all"), block("floor-plan", 2, "picture")] };
    home.update(cx, |home, cx| home.apply_kept(Some(kept), cx));
    redraw(cx);
    assert_eq!(home.read_with(cx, |home, _| home.layout().block(HomeBlockKind::NeedsCards).map(|placed| placed.view)), Some(View::List), "read as its view, on the window's project");
    assert!(!drawn(cx, Role::Group, "Scope of Needs you"), "the header has no scope control");
    press(cx, Role::Button, "Edit");
    press(cx, Role::Button, "Hide Floor plan");
    kept_after_wait(cx);
    let after = home.read_with(cx, |home, _| home.kept().cloned()).expect("kept");
    assert_eq!(after.blocks.iter().find(|block| block.kind == "needs-cards").map(|block| block.view.as_str()), Some("list"));
}

#[test]
fn the_old_scope_word_is_taken_off_the_view_and_nothing_else_is() {
    let block = |kind: &str, view: &str| ipc::BoardBlock { kind: kind.into(), x: 0, y: 0, w: 6, h: 2, view: view.into() };
    let read = plain(&BoardLayout { blocks: vec![block("needs-cards", "cards:all"), block("needs-cards", "list:selected"), block("needs-cards", "cards"), block("floor-plan", "picture:all")] });
    let views: Vec<&str> = read.blocks.iter().map(|block| block.view.as_str()).collect();
    assert_eq!(views, ["cards", "list", "cards", "picture:all"], "only a Needs block's word goes");
}

// -- the Cockpit -----------------------------------------------------------------------------------------

/// A window that draws the screen as the app does.
struct Hosted(Entity<CockpitScreen>);

impl Render for Hosted {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        crate::labels::label_root(div().size_full().child(self.0.clone()))
    }
}

fn cockpit(cx: &mut TestAppContext) -> (Entity<CockpitScreen>, &mut VisualTestContext) {
    ready(cx);
    let (host, cx) = cx.add_window_view(|window, cx| {
        let records = crate::mock::jobs("jobs-many").expect("the fixture decodes");
        let list = cx.new(|cx| JobsList::mock(&records, cx));
        let threads = crate::mock::threads("job-view").expect("the threads decode");
        let jobs = cx.new(|cx| JobsScreen::new(list, Some(threads), window, cx));
        Hosted(cx.new(|cx| CockpitScreen::mock_cockpit_holding(jobs, mock::floor_library(), window, cx)))
    });
    cx.simulate_resize(gpui::size(gpui::px(1600.), gpui::px(1200.)));
    let screen = host.read_with(cx, |host, _| host.0.clone());
    redraw(cx);
    (screen, cx)
}

#[gpui::test]
fn the_right_side_is_the_home_under_a_slim_strip_with_edit(cx: &mut TestAppContext) {
    let (screen, cx) = cockpit(cx);
    assert!(screen.read_with(cx, |screen, cx| screen.home_shown(cx)));
    assert!(drawn(cx, Role::Group, "Home"), "the home stands at the right");
    for title in ["Needs you", "Floor plan", "System overview"] {
        assert!(drawn(cx, Role::Region, title), "{title} is a block");
    }
    assert!(drawn(cx, Role::Button, "Edit"));
    assert!(!drawn(cx, Role::Region, "Floor"), "the old Floor view is gone");
    assert!(drawn(cx, Role::Region, "Feature map"), "the floor plan block draws the map");
}

#[gpui::test]
fn close_on_the_cockpit_shuts_the_add_block_menu_and_leaves_the_home(cx: &mut TestAppContext) {
    let (screen, cx) = cockpit(cx);
    press(cx, Role::Button, "Edit");
    press(cx, Role::Button, "Hide Floor plan");
    press(cx, Role::Button, "Add block");
    assert!(drawn(cx, Role::Menu, "Blocks to add"));
    // Esc is bound to Close everywhere, and a Close taken above the home never reaches its keys.
    cx.update(|window, cx| window.dispatch_action(Box::new(crate::keymap::Act { id: "close", slot: 0, digit: None }), cx));
    redraw(cx);
    assert!(!drawn(cx, Role::Menu, "Blocks to add"), "Close shuts the menu");
    assert!(screen.read_with(cx, |screen, cx| screen.home_shown(cx)), "and the home stays");
    assert!(drawn(cx, Role::Button, "Done"), "still in edit");
}

#[gpui::test]
fn a_job_open_takes_the_right_side_from_the_home(cx: &mut TestAppContext) {
    let (screen, cx) = cockpit(cx);
    press(cx, Role::Row, "Fix the merge line freshness chip");
    assert!(!screen.read_with(cx, |screen, cx| screen.home_shown(cx)), "the press opened the Job");
    assert!(!drawn(cx, Role::Group, "Home"), "an open Job fills the right side");
}

#[gpui::test]
fn a_press_on_a_jobs_chip_in_the_floor_plan_opens_that_job(cx: &mut TestAppContext) {
    let (screen, cx) = cockpit(cx);
    press(cx, Role::Button, "Native Bridge foundation, Working");
    assert!(!screen.read_with(cx, |screen, cx| screen.home_shown(cx)));
}
