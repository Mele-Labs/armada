//! The first mate's Talk is the Job view on its session (his ruling of 3 Dec 2026: a message he sent showed nothing, as the
//! old view never had Fleet read its thread). Opening it reads the thread from Fleet, a reply Fleet streams after is drawn, and
//! the item it brings stands as the first mate's card over the message box.

use super::*;
use gpui::{Role, TestAppContext, VisualTestContext};
use ipc::{Event, JobThread, JobThreadTail, ThreadItem};

use crate::labels::LabelBook;
use crate::mock::FIRST_MATE;

const CLASH: &str = "Two Jobs change the merge line. Which lands first?";

/// The first mate's thread as Fleet serves it: his question and its reply.
fn thread() -> JobThread {
    let wire = format!(
        r#"{{"session_id":"{FIRST_MATE}","head":{{"trail":{{"started":"2026-12-03T13:49:31Z"}}}},"items":[
          {{"kind":"row","row":{{"kind":"message","id":"fm-1","at":"2026-12-03T13:51:20Z","from":{{"kind":"you"}},"text":"What Jobs are running?"}}}},
          {{"kind":"row","row":{{"kind":"message","id":"fm-2","at":"2026-12-03T13:51:44Z","from":{{"kind":"agent"}},"text":"Six are running.","talk":""}}}}
        ]}}"#
    );
    ipc::decode::<JobThread>("thread", wire.as_bytes()).expect("the thread decodes")
}

/// A stand-in Fleet that answers a read of the first mate's thread with [`thread`], anything else with `{}`, and sends each
/// request's path down `seen`.
fn stand_in_fleet(seen: std::sync::mpsc::Sender<String>) -> u16 {
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("its address").port();
    let read = ipc::encode(&thread()).expect("the thread encodes");
    std::thread::spawn(move || {
        // Each connection on its own thread, and a read that waits no more than a second, so one that sends nothing holds
        // up no other.
        for stream in listener.incoming().flatten() {
            let (seen, read) = (seen.clone(), read.clone());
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
                let path = first.split_whitespace().nth(1).unwrap_or_default().to_string();
                let body = answer(&path, read);
                let _ = seen.send(path);
                let mut stream = stream;
                let _ = write!(stream, "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
            });
        }
    });
    port
}

/// What the stand-in answers `path`. A read that does not decode is asked again on the next frame, so each read the view
/// makes gets an empty answer of its own type; the rest get `{}`.
fn answer(path: &str, thread: String) -> String {
    let route = path.split('?').next().unwrap_or_default();
    match route {
        "/sessions/thread" if path.ends_with(FIRST_MATE) => thread,
        "/watches" => format!(r#"{{"session_id":"{FIRST_MATE}","watches":[]}}"#),
        "/sessions/graphs" => format!(r#"{{"session_id":"{FIRST_MATE}","graphs":[],"feeds":[]}}"#),
        "/sessions/quick" => r#"{"asked":[],"learnt":[]}"#.to_string(),
        "/settings" => include_str!("../settings/mock-settings.json").to_string(),
        _ => "{}".to_string(),
    }
}

/// A window that draws the Job view as the app does: its root clears the labels before each frame, so a count is one frame's.
struct Hosted(gpui::Entity<crate::job_view::JobView>);

impl gpui::Render for Hosted {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        use gpui::{ParentElement, Styled};
        crate::labels::label_root(gpui::div().size_full().child(self.0.clone()))
    }
}

fn redraw(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

/// How many of `role` named `name` the window drew.
fn drawn(cx: &mut VisualTestContext, role: Role, name: &str) -> usize {
    cx.update(|window, cx| cx.try_global::<LabelBook>().map_or(0, |book| book.drawn(window.window_handle().window_id()).iter().filter(|one| one.role == role && one.name.as_ref() == name).count()))
}

#[gpui::test]
fn opening_the_first_mate_reads_its_thread_draws_a_streamed_reply_and_its_item_on_the_card(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        crate::look::init(cx);
    });
    let (seen, asked) = std::sync::mpsc::channel();
    let port = stand_in_fleet(seen);
    let fleet = cx.new(crate::fleet::FleetConnection::idle);
    fleet.update(cx, |fleet, cx| fleet.connect_at(port, cx));
    let records = crate::mock::jobs("first-mate").expect("the fixture decodes");
    let list = cx.new(|cx| JobsList::mock_over(&records, fleet.clone(), cx));
    // The Job view stands where the screen draws it, over the same list.
    let (_, cx) = cx.add_window_view({
        let list = list.clone();
        move |window, cx| Hosted(cx.new(|cx| crate::job_view::JobView::new(list, None, window, cx)))
    });
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(900.)));
    list.update(cx, |list, cx| list.keep_to_project(Some("armada".into()), cx));
    cx.update(|window, cx| list.update(cx, |list, cx| list.open_mate(window, cx)));
    redraw(cx);

    // Fleet was asked for its thread, as for any Job opened, and holds it.
    let paths: Vec<String> = asked.try_iter().collect();
    assert!(paths.iter().any(|path| path == &format!("/sessions/thread?session_id={FIRST_MATE}")), "the first mate's thread is read: {paths:?}");
    assert!(fleet.read_with(cx, |fleet, _| fleet.held().threads.contains_key(FIRST_MATE)), "and held");
    assert_eq!(drawn(cx, Role::Group, "Agent message"), 1, "its reply is drawn");

    // A reply Fleet streams after is appended to what is held and drawn.
    let head = thread().head;
    let reply: ThreadItem = ipc::decode("row", br#"{"kind":"row","row":{"kind":"message","id":"fm-3","at":"2026-12-03T13:52:10Z","from":{"kind":"agent"},"text":"One has finished since.","talk":""}}"#).expect("the row decodes");
    let tail = JobThreadTail { session_id: ipc::SessionId::carried(FIRST_MATE), from: None, items: vec![reply], head };
    fleet.update(cx, |fleet, cx| fleet.fold_events(vec![Event::JobThreadTail(tail)], cx));
    redraw(cx);
    assert_eq!(fleet.read_with(cx, |fleet, _| fleet.held().threads.get(FIRST_MATE).map(|held| held.items.len())), Some(3), "the streamed reply is held");
    assert_eq!(drawn(cx, Role::Group, "Agent message"), 2, "and drawn");

    // The item it brings stands as its card over the box, its pick marked.
    assert_eq!(drawn(cx, Role::Article, CLASH), 1, "the first mate's card");
    assert_eq!(drawn(cx, Role::RadioButton, "Freshness chip first, thread rows rebase, my pick"), 1, "its pick, the first mate pointing at it");
    assert_eq!(drawn(cx, Role::RadioButton, "Your own answer"), 1, "his own answer last");

    // It is laid out as a Job with its own tabs to the right, Record in front, and none of a Job's.
    assert_eq!(drawn(cx, Role::Tab, "First mate: Record"), 1, "Record");
    assert_eq!(drawn(cx, Role::Tab, "First mate: Does on its own"), 1, "Does on its own");
    assert_eq!(drawn(cx, Role::Group, "Areas"), 1, "the area chips at Record's head");
    assert_eq!(drawn(cx, Role::Tab, "Job column: Artifacts"), 0, "no tab of a Job's");
}
