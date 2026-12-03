//! A first mate his other Mac keeps (Two Macs, 3 Dec 2026): the same pinned row on this Mac, grey while that Mac is out of
//! reach. Its switch saves through the copy, its Record is read through the link and says so in grey while the link is
//! down, and an Undo the link refuses says why on the line he pressed it on.

use super::first_mate_tests::{answer, bounds, drawn, redraw, thread};
use super::*;
use gpui::{Role, TestAppContext, VisualTestContext};

use crate::labels::LabelBook;
use crate::mock::FIRST_MATE;

const AWAY: &str = "Home can't be reached.";
const UNDO_REFUSED: &str = "Home can't be reached, so nothing was undone.";

/// The list and the Job view side by side, as the screen draws them, labels cleared before each frame.
struct Screen(gpui::Entity<JobsList>, gpui::Entity<crate::job_view::JobView>);

impl gpui::Render for Screen {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        use gpui::{ParentElement, Styled};
        crate::labels::label_root(gpui::div().size_full().flex().child(gpui::div().w(gpui::px(320.)).child(self.0.clone())).child(gpui::div().flex_1().child(self.1.clone())))
    }
}

/// Fleet's refusal, as it answers one.
fn refused(message: &str) -> String {
    format!(r#"{{"code":"fleet.other_mac_unreachable","message":"{message}","run_id":"r","fields":{{}},"chain":[]}}"#)
}

/// The first mate's record kept on Home: one act he can still undo.
fn acts() -> String {
    let act = ipc::FirstMateAct {
        id: "a1".into(),
        project: "armada".into(),
        at: "2026-12-03T13:50:00Z".into(),
        operation: "pause_session".into(),
        job: None,
        words: String::new(),
        detail: None,
        outcome: ipc::FirstMateActOutcome::Done,
        why: None,
        undone_at: None,
    };
    ipc::encode(&ipc::FirstMateActs { acts: vec![act] }).expect("the acts encode")
}

/// A stand-in for this Mac's Fleet with the first mate kept on Home: the contract it keeps, which a POST replaces; its Record
/// read through the link, or refused while `down`; and every Undo refused, as the link drops between the read and the press.
/// Each request's method and path, and a POST's body, go down `seen`.
fn fleet_of_the_copy(seen: std::sync::mpsc::Sender<String>, down: bool) -> u16 {
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("its address").port();
    let on = ipc::FirstMateContract { project: "armada".into(), on: true, ..Default::default() };
    let kept = std::sync::Arc::new(std::sync::Mutex::new(ipc::encode(&on).expect("the contract encodes")));
    let read = ipc::encode(&thread()).expect("the thread encodes");
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (seen, read, kept) = (seen.clone(), read.clone(), kept.clone());
            std::thread::spawn(move || {
                let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(1)));
                let mut reader = BufReader::new(stream.try_clone().expect("the stream"));
                let mut first = String::new();
                if reader.read_line(&mut first).is_err() || first.is_empty() {
                    return;
                }
                let mut length = 0usize;
                let mut line = String::new();
                while reader.read_line(&mut line).is_ok_and(|read| read > 2) {
                    if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap_or(0);
                    }
                    line.clear();
                }
                let mut sent = vec![0u8; length];
                let _ = reader.read_exact(&mut sent);
                let method = first.split_whitespace().next().unwrap_or_default().to_string();
                let path = first.split_whitespace().nth(1).unwrap_or_default().to_string();
                let sent = String::from_utf8_lossy(&sent).to_string();
                let contract = path.starts_with("/projects/project/") && path.ends_with("/first_mate");
                if contract && method == "POST" {
                    *kept.lock().expect("the contract") = sent.clone();
                }
                let (status, body) = match () {
                    _ if contract => (200, kept.lock().expect("the contract").clone()),
                    _ if path.ends_with("/first_mate/acts") && down => (503, refused(AWAY)),
                    _ if path.ends_with("/first_mate/acts") => (200, acts()),
                    _ if path.ends_with("/undo") => (503, refused(UNDO_REFUSED)),
                    _ => (200, answer(&path, read)),
                };
                let _ = seen.send(if method == "POST" { format!("POST {path} {sent}") } else { path });
                let mut stream = stream;
                let _ = write!(stream, "HTTP/1.1 {status} OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
            });
        }
    });
    port
}

/// Armada's first mate kept on Air, opened against a stand-in Fleet, with the Macs `macs` and its Record's link `down` or not.
fn opened_on_air(cx: &mut TestAppContext, macs: Vec<ipc::Mac>, down: bool) -> (&mut VisualTestContext, std::sync::mpsc::Receiver<String>) {
    cx.update(|cx| {
        gpui_component::init(cx);
        crate::look::init(cx);
        crate::pairing::hold(macs, cx);
    });
    let (seen, asked) = std::sync::mpsc::channel();
    let port = fleet_of_the_copy(seen, down);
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

/// Where the window drew the first element of `role` whose name starts with `start`.
fn starting(cx: &mut VisualTestContext, role: Role, start: &str) -> Option<gpui::Bounds<gpui::Pixels>> {
    cx.update(|window, cx| cx.try_global::<LabelBook>()?.drawn(window.window_handle().window_id()).iter().find(|one| one.role == role && one.name.starts_with(start)).map(|one| one.bounds))
}

#[gpui::test]
fn the_row_of_a_first_mate_kept_on_a_mac_out_of_reach_is_grey_and_says_so(cx: &mut TestAppContext) {
    // Air asleep.
    let (cx, _) = opened_on_air(cx, crate::pairing::mock_macs(true), true);
    assert_eq!(drawn(cx, Role::Image, "Kept on Air, out of reach"), 1, "the row says where it is kept and that it is out of reach");
}

#[gpui::test]
fn the_row_of_a_first_mate_kept_on_a_mac_in_reach_is_drawn_as_its_own(cx: &mut TestAppContext) {
    let (cx, _) = opened_on_air(cx, air_linked(), false);
    assert_eq!(drawn(cx, Role::Image, "Kept on Air, out of reach"), 0, "nothing marks it while Air answers");
    assert_eq!(drawn(cx, Role::Tab, "First mate: Record"), 1, "and it opens as this Mac's own does");
}

#[gpui::test]
fn the_switch_of_a_first_mate_kept_on_another_mac_saves_through_the_copy(cx: &mut TestAppContext) {
    let (cx, asked) = opened_on_air(cx, air_linked(), false);
    let switch = bounds(cx, Role::Switch, "First mate: on").expect("the switch reads On");
    let _ = asked.try_iter().count();
    cx.simulate_click(switch.center(), gpui::Modifiers::none());
    redraw(cx);
    let posts: Vec<String> = asked.try_iter().filter(|one| one.starts_with("POST /projects/project/")).collect();
    assert_eq!(posts.len(), 1, "pressed, it sends the contract once: {posts:?}");
    assert!(!posts[0].contains(r#""on":true"#), "switched off: {posts:?}");
    assert_eq!(drawn(cx, Role::Switch, "First mate: off"), 1, "and reads Off as the copy answers");
}

#[gpui::test]
fn the_record_kept_on_a_mac_whose_link_is_down_says_so_in_grey(cx: &mut TestAppContext) {
    let (cx, _) = opened_on_air(cx, crate::pairing::mock_macs(true), true);
    assert_eq!(drawn(cx, Role::Status, AWAY), 1, "the Record says, in Fleet's words, that the Mac keeping it is out of reach");
}

#[gpui::test]
fn an_undo_the_link_refuses_says_why_on_the_line_it_was_pressed_on(cx: &mut TestAppContext) {
    let (cx, _) = opened_on_air(cx, air_linked(), false);
    let undo = starting(cx, Role::Button, "Undo: ").expect("the act's Undo");
    cx.simulate_click(undo.center(), gpui::Modifiers::none());
    redraw(cx);
    let said = bounds(cx, Role::Alert, UNDO_REFUSED).expect("Fleet's words where the Undo did not take");
    let row = starting(cx, Role::Button, "Undo: ").expect("the Undo, still there");
    assert!((said.top() - row.bottom()).abs() < gpui::px(80.), "on the act's line, under its Undo: {said:?} {row:?}");
}
