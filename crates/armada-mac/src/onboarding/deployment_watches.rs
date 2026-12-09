//! Read a selected proof Voyage from Debug without sharing Classic's connection.
use std::{io::{BufRead, BufReader, Read, Write}, os::unix::net::UnixStream, path::PathBuf, time::Duration};

use gpui::prelude::*;
use serde::Deserialize;

use super::{div, words, Context, Div, Onboarding};

#[derive(Default)]
pub(super) struct Panel {
    source: Option<(PathBuf, String)>,
    loading: bool,
    reading: Option<Result<Snapshot, String>>,
}

#[derive(Deserialize)]
struct Snapshot {
    voyage: String,
    title: String,
    watches: Vec<Watch>,
}

#[derive(Deserialize)]
struct Watch {
    pr: String,
    commit: String,
    environment: String,
    state: String,
    evidence: Option<String>,
}

impl Panel {
    pub(super) fn configured() -> Self {
        let source = std::env::var_os("ARMADA_VOYAGE_PROOF_DIR").zip(std::env::var("ARMADA_VOYAGE_PROOF_ID").ok())
            .map(|(dir, id)| (PathBuf::from(dir).join("fleet.sock"), id));
        Self { source, ..Self::default() }
    }
}

fn read_snapshot(path: PathBuf, voyage: String) -> Result<Snapshot, String> {
    #[derive(Deserialize)]
    struct Reply { ok: Option<Snapshot>, error: Option<String> }
    let io_error = |why: std::io::Error| why.to_string();
    let mut stream = UnixStream::connect(path).map_err(io_error)?;
    let timeout = Some(Duration::from_secs(3));
    stream.set_read_timeout(timeout).and_then(|()| stream.set_write_timeout(timeout)).map_err(io_error)?;
    writeln!(stream, "{}", serde_json::json!({"op": "debug", "voyage": voyage})).map_err(io_error)?;
    let mut bytes = Vec::new();
    BufReader::new(stream.take(4 * 1024 * 1024)).read_until(b'\n', &mut bytes).map_err(io_error)?;
    let reply: Reply = ipc::decode("Voyage debug snapshot", &bytes).map_err(|why| why.to_string())?;
    reply.ok.filter(|snapshot| snapshot.voyage == voyage)
        .ok_or_else(|| reply.error.unwrap_or_else(|| words::get("report.unexpected_voyage").to_owned()))
}

impl Onboarding {
    pub(super) fn debug_sessions(&self, cx: &mut Context<Self>) -> Div {
        let panel = &self.deployment_watches;
        let Some((path, voyage)) = panel.source.clone() else {
            return self.card().child(words::get("report.sessions_fixture"));
        };
        let mut card = self.card().child(self.action("report.read_watches", !panel.loading, false, cx, move |this, _, cx| {
            this.deployment_watches.loading = true;
            let task = cx.background_executor().spawn({
                let path = path.clone();
                let voyage = voyage.clone();
                async move { read_snapshot(path, voyage) }
            });
            cx.spawn(async move |view, cx| {
                let reading = task.await;
                let _ = view.update(cx, |this, cx| {
                    this.deployment_watches.reading = Some(reading);
                    this.deployment_watches.loading = false;
                    cx.notify();
                });
            }).detach();
            cx.notify();
        }));
        match &panel.reading {
            Some(Ok(snapshot)) => {
                card = card.child(div().child(snapshot.title.clone()));
                if snapshot.watches.is_empty() {
                    card = card.child(words::get("report.no_watches"));
                }
                for watch in &snapshot.watches {
                    let state = match watch.state.as_str() {
                        "waiting" => words::get("report.watch_waiting"),
                        "passed" => words::get("report.watch_passed"),
                        "stopped" => words::get("report.watch_stopped"),
                        other => other,
                    };
                    card = card.child(div().child(format!("{} · {} · {} · {}", watch.pr, watch.environment, watch.commit, state)));
                    if let Some(evidence) = &watch.evidence {
                        card = card.child(div().child(evidence.clone()));
                    }
                }
            }
            Some(Err(why)) => card = card.child(div().child(why.clone())),
            None => {}
        }
        card
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    #[gpui::test]
    fn debug_button_loads_evidence_from_a_running_voyage(cx: &mut gpui::TestAppContext) {
        use super::super::{audit_capture, navigation, Role};

        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        let path = PathBuf::from(format!("/tmp/armada-watch-ui-{}.sock", std::process::id()));
        let live = std::env::var_os("ARMADA_TEST_DEPLOYMENT_STORE")
            .zip(std::env::var("ARMADA_TEST_DEPLOYMENT_VOYAGE").ok());
        let (source, server) = if let Some((dir, voyage)) = live {
            ((PathBuf::from(dir).join("fleet.sock"), voyage), None)
        } else {
            let listener = UnixListener::bind(&path).unwrap();
            let server = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = String::new();
                BufReader::new(&stream).read_line(&mut request).unwrap();
                writeln!(stream, "{}", serde_json::json!({"ok":{"voyage":"v1","title":"Release","watches":[{
                    "pr":"app#2","commit":"abc","environment":"staging","state":"passed","evidence":"deploy-12"
                }]}})).unwrap();
            });
            ((path.clone(), "v1".to_owned()), Some(server))
        };
        cx.update(|window, cx| view.update(cx, |this, cx| {
            this.deployment_watches.source = Some(source);
            audit_capture::screen("debug").unwrap().prepare(this, window, cx);
        }));
        cx.run_until_parked();
        let button = cx.update(|window, cx| {
            cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(),
                Role::Button, words::get("report.read_watches")).unwrap().bounds.center()
        });
        cx.simulate_click(button, gpui::Modifiers::none());
        cx.run_until_parked();
        cx.update(|_, cx| {
            let panel = &view.read(cx).deployment_watches;
            assert!(!panel.loading);
            assert_eq!(panel.reading.as_ref().unwrap().as_ref().unwrap().watches[0].evidence.as_deref(), Some("deploy-12"));
        });
        if let Some(server) = server {
            server.join().unwrap();
            std::fs::remove_file(path).unwrap();
        }
    }

    #[test]
    fn mac_reads_the_selected_voyage_watch_over_the_proof_socket() {
        let path = PathBuf::from(format!("/tmp/armada-watch-{}.sock", std::process::id()));
        let listener = UnixListener::bind(&path).unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = String::new();
            BufReader::new(&stream).read_line(&mut request).unwrap();
            let request: serde_json::Value = ipc::decode("debug request", request.as_bytes()).unwrap();
            assert_eq!(request, serde_json::json!({"op":"debug","voyage":"v1"}));
            writeln!(stream, "{}", serde_json::json!({"ok":{"voyage":"v1","title":"Release","watches":[{
                "pr":"app#2","commit":"abc","environment":"staging","state":"passed","evidence":"deploy-12"
            }]}})).unwrap();
        });
        let snapshot = read_snapshot(path.clone(), "v1".to_owned()).unwrap();
        server.join().unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(snapshot.watches[0].evidence.as_deref(), Some("deploy-12"));
    }
}
