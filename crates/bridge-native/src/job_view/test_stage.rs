//! A Job view showing a live Job over a stand-in Fleet, with a slot over it for the bar a test draws, for the tests of what a
//! Job's thread offers.

use std::io::{BufRead, BufReader, Write};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use gpui::{div, prelude::*, AnyElement, Context, Entity, Render, TestAppContext, VisualTestContext, Window};

use super::parts_fold::redraw;
use super::JobView;
use crate::fleet::FleetConnection;

/// The Job the view shows, whose record is a live one.
pub(super) const JOB: &str = "mock-01";

/// The window's root: the Job view, and over it the bar a test asks the view to draw.
pub(super) struct Stage {
    job: Entity<JobView>,
    pub bar: Option<Rc<dyn Fn(&mut JobView, &mut Context<JobView>) -> Option<AnyElement>>>,
}

impl Render for Stage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bar: Option<AnyElement> = self.bar.clone().and_then(|draw| self.job.update(cx, |job, cx| draw(job, cx)));
        div().size_full().child(self.job.clone()).children(bar)
    }
}

/// The Job view with `JOB` open.
pub(super) fn staged(cx: &mut TestAppContext) -> (Entity<JobView>, Entity<Stage>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        crate::look::init(cx);
        crate::features::chosen::forget_all(cx);
    });
    let jobs = crate::data_source::get().jobs("job-for-you").expect("the fixture decodes");
    let threads = crate::data_source::get().threads("job-for-you").expect("the threads decode");
    let fleet = cx.new(FleetConnection::idle);
    fleet.update(cx, |fleet, _| fleet.hold_threads(threads.into_values()));
    let list = cx.new(|cx| crate::jobs::JobsList::mock_over(&jobs, fleet, cx));
    let (stage, cx) = cx.add_window_view({
        let list = list.clone();
        move |window, cx| Stage { job: cx.new(|cx| JobView::new(list, None, window, cx)), bar: None }
    });
    let view = stage.read_with(cx, |stage, _| stage.job.clone());
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(900.)));
    list.update(cx, |list, cx| list.open(JOB.to_string().into(), cx));
    redraw(cx);
    (view, stage, cx)
}

/// A stand-in Fleet whose one model carries the version held here, read afresh on each `GET /models`.
pub(crate) fn models_fleet(version: &str) -> (u16, Arc<Mutex<String>>) {
    let now = Arc::new(Mutex::new(version.to_string()));
    let held = now.clone();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("its address").port();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let held = held.clone();
            std::thread::spawn(move || {
                let mut reader = BufReader::new(stream.try_clone().expect("the stream"));
                let mut first = String::new();
                if reader.read_line(&mut first).is_err() {
                    return;
                }
                let mut line = String::new();
                while reader.read_line(&mut line).is_ok_and(|read| read > 2) {
                    line.clear();
                }
                let session = first.split("session_id=").nth(1).and_then(|rest| rest.split(['&', ' ']).next()).unwrap_or(JOB).to_string();
                let answer = match first.split_whitespace().nth(1).unwrap_or_default().split('?').next().unwrap_or_default() {
                    "/models" => {
                        let version = held.lock().expect("the version").clone();
                        format!(r#"{{"models":["a-model"],"default":"a-model","session":"a-model","offered":[{{"name":"a-model","display":"{version}","on":true}}],"read":{{"what":"read"}}}}"#)
                    }
                    "/watches" => format!(r#"{{"session_id":"{session}","watches":[]}}"#),
                    "/sessions/graphs" => format!(r#"{{"session_id":"{session}","graphs":[],"feeds":[]}}"#),
                    "/settings" => r#"{"path":"/tmp/settings.json","refused":null,"settings":[]}"#.to_string(),
                    _ => "{}".to_string(),
                };
                let _ = write!(stream, "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}", answer.len());
            });
        }
    });
    (port, now)
}

/// Fleet says its settings changed, which is how it says its models did.
pub(crate) fn settings_changed(fleet: &Entity<FleetConnection>, cx: &mut VisualTestContext) {
    let list = ipc::SettingsList { path: "/tmp/settings.json".into(), refused: None, settings: Vec::new() };
    fleet.update(cx, |fleet, cx| fleet.fold_events(vec![ipc::Event::SettingsChanged(list)], cx));
}

/// Waits up to two seconds for `shown` to answer `wanted`, and answers what it last said.
pub(crate) fn shown_within(cx: &mut VisualTestContext, wanted: &str, shown: impl Fn(&mut VisualTestContext) -> Option<String>) -> Option<String> {
    for _ in 0..100 {
        cx.run_until_parked();
        if shown(cx).as_deref() == Some(wanted) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    shown(cx)
}
