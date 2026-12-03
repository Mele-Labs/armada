//! A first mate his other Mac keeps (Two Macs, 3 Dec 2026): the same pinned row on this Mac, grey while that Mac is out of
//! reach, and a switch that only reads, since this Mac's copy of the project takes no save of the contract yet.

use super::first_mate_tests::{bounds, drawn, redraw, stand_in_fleet};
use super::*;
use gpui::{Role, TestAppContext, VisualTestContext};

use crate::mock::FIRST_MATE;

/// The list and the Job view side by side, as the screen draws them, labels cleared before each frame.
struct Screen(gpui::Entity<JobsList>, gpui::Entity<crate::job_view::JobView>);

impl gpui::Render for Screen {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        use gpui::{ParentElement, Styled};
        crate::labels::label_root(gpui::div().size_full().flex().child(gpui::div().w(gpui::px(320.)).child(self.0.clone())).child(gpui::div().flex_1().child(self.1.clone())))
    }
}

/// Armada's first mate kept on Air, opened against a stand-in Fleet whose contract has it on, with the Macs `macs`.
fn opened_on_air(cx: &mut TestAppContext, macs: Vec<ipc::Mac>) -> (&mut VisualTestContext, std::sync::mpsc::Receiver<String>) {
    cx.update(|cx| {
        gpui_component::init(cx);
        crate::look::init(cx);
        crate::pairing::hold(macs, cx);
    });
    let (seen, asked) = std::sync::mpsc::channel();
    let on = ipc::FirstMateContract { project: "armada".into(), on: true, ..Default::default() };
    let port = stand_in_fleet(seen, std::sync::Arc::new(std::sync::Mutex::new(ipc::encode(&on).expect("the contract encodes"))));
    let fleet = cx.new(crate::fleet::FleetConnection::idle);
    fleet.update(cx, |fleet, cx| fleet.connect_at(port, cx));
    let mut records = crate::mock::jobs("first-mate").expect("the fixture decodes");
    if let Some(mate) = records.iter_mut().find(|record| record.id.as_str() == FIRST_MATE) {
        mate.mac = Some("air".into());
    }
    let list = cx.new(|cx| JobsList::mock_over(&records, fleet.clone(), cx));
    let (_, cx) = cx.add_window_view({
        let list = list.clone();
        move |window, cx| Screen(list.clone(), cx.new(|cx| crate::job_view::JobView::new(list, None, window, cx)))
    });
    cx.simulate_resize(gpui::size(gpui::px(1600.), gpui::px(900.)));
    list.update(cx, |list, cx| list.keep_to_project(Some("armada".into()), cx));
    cx.update(|window, cx| list.update(cx, |list, cx| list.open_mate(window, cx)));
    redraw(cx);
    (cx, asked)
}

/// Air, linked: its Jobs can be reached.
fn air_linked() -> Vec<ipc::Mac> {
    let mut macs = crate::pairing::mock_macs(true);
    if let Some(air) = macs.iter_mut().find(|one| one.id == "air") {
        air.link = Some(ipc::MacLink::Linked);
    }
    macs
}

#[gpui::test]
fn the_row_of_a_first_mate_kept_on_a_mac_out_of_reach_is_grey_and_says_so(cx: &mut TestAppContext) {
    // Air asleep.
    let (cx, _) = opened_on_air(cx, crate::pairing::mock_macs(true));
    assert_eq!(drawn(cx, Role::Image, "Kept on Air, out of reach"), 1, "the row says where it is kept and that it is out of reach");
}

#[gpui::test]
fn the_row_of_a_first_mate_kept_on_a_mac_in_reach_is_drawn_as_its_own(cx: &mut TestAppContext) {
    let (cx, _) = opened_on_air(cx, air_linked());
    assert_eq!(drawn(cx, Role::Image, "Kept on Air, out of reach"), 0, "nothing marks it while Air answers");
    assert_eq!(drawn(cx, Role::Tab, "First mate: Record"), 1, "and it opens as this Mac's own does");
}

#[gpui::test]
fn the_switch_of_a_first_mate_kept_on_another_mac_reads_and_sends_nothing(cx: &mut TestAppContext) {
    let (cx, asked) = opened_on_air(cx, air_linked());
    let switch = bounds(cx, Role::Switch, "First mate: on").expect("the switch reads On");
    let _ = asked.try_iter().count();
    cx.simulate_click(switch.center(), gpui::Modifiers::none());
    redraw(cx);
    let posts: Vec<String> = asked.try_iter().filter(|one| one.starts_with("POST /projects/project/")).collect();
    assert!(posts.is_empty(), "pressed, it sends no contract: {posts:?}");
    assert_eq!(drawn(cx, Role::Switch, "First mate: on"), 1, "and still reads On");
}
