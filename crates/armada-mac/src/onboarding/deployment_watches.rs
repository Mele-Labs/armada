//! Read a selected proof Voyage from Debug without sharing Classic's connection.
use std::{io::{BufRead, BufReader, Read, Write}, os::unix::net::UnixStream, path::PathBuf, time::Duration};

use gpui::prelude::*;
use gpui_component::{button::ButtonVariants, Disableable};
use serde::Deserialize;

use super::{div, words, Context, Div, Onboarding};

#[derive(Default)]
pub(super) struct Panel {
    session: Option<SessionDetail>,
    directory: Option<PathBuf>,
    listing: Option<(String, Result<Page, String>)>,
    selection_project: Option<String>,
    source: Option<(PathBuf, String)>,
    loading: bool,
    reading: Option<Result<Snapshot, String>>,
}

struct SessionDetail {
    name: &'static str,
    tab: usize,
    focus: gpui::FocusHandle,
    trigger: gpui::FocusHandle,
}

const EVIDENCE: [(&str, &str); 6] = [
    ("report.thread", "report.thread_sample"),
    ("report.tools", "report.tools_sample"),
    ("report.events", "report.events_sample"),
    ("report.terminal", "report.terminal_sample"),
    ("report.checks", "report.checks_sample"),
    ("report.log", "report.log_sample"),
];

#[derive(Deserialize)]
struct Page {
    voyages: Vec<Entry>,
    next: Option<String>,
    #[serde(skip)]
    load_more_error: Option<String>,
}

#[derive(Deserialize)]
struct Entry { voyage: String, title: String }

#[derive(Deserialize)]
struct Snapshot {
    voyage: String,
    brief: Option<String>,
    paused: Option<bool>,
    title: String,
    #[serde(default)]
    plans: Vec<PlanRevision>,
    assignment: Option<Assignment>,
    checkpoint: Option<Checkpoint>,
    #[serde(default)]
    landing: Vec<Landing>,
    watches: Vec<Watch>,
}

#[derive(Deserialize)]
struct PlanRevision {
    revision: u64,
    task: String,
    #[serde(default)]
    acceptance: Vec<String>,
    #[serde(default)]
    scope: Vec<String>,
    #[serde(default)]
    inputs: Vec<String>,
    #[serde(default)]
    rules: Vec<String>,
}

impl PlanRevision {
    fn details(&self) -> Div {
        let mut body = div().flex().flex_col().child(div().whitespace_normal().child(self.task.clone()));
        for (heading, values) in [
            ("report.plan_acceptance", &self.acceptance), ("report.plan_scope", &self.scope),
            ("report.plan_inputs", &self.inputs), ("report.plan_rules", &self.rules),
        ] {
            if !values.is_empty() {
                body = body.child(words::get(heading))
                    .children(values.iter().map(|value| div().whitespace_normal().child(value.clone())));
            }
        }
        body
    }
}

#[derive(Deserialize)]
struct Assignment { revision: u64 }

#[derive(Deserialize)]
struct Checkpoint { worker: String, note: String, evidence: String }

#[derive(Deserialize)]
struct Landing { pr: String, state: String, blockers: Vec<Blocker> }

#[derive(Deserialize)]
struct Blocker {
    pr: String,
    reason: String,
    environment: Option<String>,
    commit: Option<String>,
}

#[derive(Deserialize)]
struct Watch {
    pr: String,
    commit: String,
    environment: String,
    state: String,
    evidence: Option<String>,
    next_read_unix: Option<i64>,
    last_provider_error: Option<ProviderError>,
}

#[derive(Deserialize)]
struct ProviderError {
    message: String,
}

impl Panel {
    pub(super) fn configured() -> Self {
        let source = std::env::var_os("ARMADA_VOYAGE_PROOF_DIR").zip(std::env::var("ARMADA_VOYAGE_PROOF_ID").ok())
            .map(|(dir, id)| (PathBuf::from(dir).join("fleet.sock"), id));
        let directory = std::env::var_os("ARMADA_VOYAGE_PROOF_DIR").map(|dir| PathBuf::from(dir).join("fleet.sock"));
        Self { directory, source, ..Self::default() }
    }
}

fn request<T: serde::de::DeserializeOwned>(path: PathBuf, body: serde_json::Value) -> Result<T, String> {
    #[derive(Deserialize)]
    struct Reply<T> { ok: Option<T>, error: Option<String> }
    let io_error = |why: std::io::Error| why.to_string();
    let mut stream = UnixStream::connect(path).map_err(io_error)?;
    let timeout = Some(Duration::from_secs(3));
    stream.set_read_timeout(timeout).and_then(|()| stream.set_write_timeout(timeout)).map_err(io_error)?;
    writeln!(stream, "{}", body).map_err(io_error)?;
    let mut bytes = Vec::new();
    BufReader::new(stream.take(4 * 1024 * 1024)).read_until(b'\n', &mut bytes).map_err(io_error)?;
    let reply: Reply<T> = ipc::decode("Voyage debug snapshot", &bytes).map_err(|why| why.to_string())?;
    reply.ok
        .ok_or_else(|| reply.error.unwrap_or_else(|| words::get("report.unexpected_voyage").to_owned()))
}

fn read_snapshot(path: PathBuf, voyage: String) -> Result<Snapshot, String> {
    let snapshot: Snapshot = request(path, serde_json::json!({"op":"debug","voyage":voyage}))?;
    if snapshot.voyage != voyage { return Err(words::get("report.unexpected_voyage").to_owned()); }
    Ok(snapshot)
}

impl Onboarding {
    fn list_debug_voyages(&mut self, path: PathBuf, project: String, before: Option<String>, cx: &mut Context<Self>) {
        let mut body = serde_json::json!({"op":"voyage-list","project":project});
        if let Some(cursor) = before.as_deref() { body["before"] = cursor.into(); }
        self.deployment_watches.loading = true;
        let task = cx.background_executor().spawn(async move { request::<Page>(path, body) });
        cx.spawn(async move |view, cx| {
            let listing = task.await;
            let _ = view.update(cx, |this, cx| {
                let existing = this.deployment_watches.listing.as_mut()
                    .filter(|(scope, _)| scope == &project)
                    .and_then(|(_, page)| page.as_mut().ok())
                    .filter(|page| before.is_some() && page.next == before);
                if let Some(page) = existing {
                    match listing {
                        Ok(next) => {
                            page.voyages.extend(next.voyages);
                            page.next = next.next;
                            page.load_more_error = None;
                        }
                        Err(error) => page.load_more_error = Some(error),
                    }
                } else {
                    this.deployment_watches.listing = Some((project, listing));
                }
                this.deployment_watches.loading = false;
                cx.notify();
            });
        }).detach();
        cx.notify();
    }

    fn load_debug_watches(&mut self, path: PathBuf, voyage: String, cx: &mut Context<Self>) {
        self.deployment_watches.loading = true;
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
    }

    fn fixture_sessions(&self, cx: &mut Context<Self>) -> Div {
        let rows = [
            ("workspace_pages.offline_recovery", "report.voyage_working"),
            ("crew.navigator", "report.post_reviewing"),
            ("report.replay_evidence", "report.subagent_finished"),
            ("report.cleanup", "report.carpenter_queue"),
        ];
        let look = &self.look;
        div().w_full().max_w(look.length("session-list-max-width")).flex().flex_col().children(rows.into_iter().zip(&self.session_row_focus).map(|((name, detail), handle)| {
            let row = crate::chartroom::list_row(look).w_full().bg(gpui::transparent_black())
                .min_h(look.length("session-row-height")).p(look.length("session-row-padding"))
                .child(div().flex_1().flex().flex_col().items_start()
                    .child(div().text_size(look.length("title-text")).line_height(look.length("session-title-line"))
                        .font_weight(look.weight("title-weight")).child(words::get(name)))
                    .child(div().text_size(look.length("small-text")).text_color(look.color("on-surface-variant"))
                        .child(words::get(detail))))
                .child(gpui::svg().path(crate::assets::icon_path("chevron-right"))
                    .size(look.length("page-glyph-size")).text_color(look.color("on-surface-variant")));
            let label = format!("{}, {}", words::get(name), words::get(detail));
            let trigger = handle.clone();
            let button = super::Button::new(format!("debug-session-{name}")).ghost().w_full().h_auto().p(gpui::Pixels::ZERO)
                .track_focus(handle).accessibility_label(label.clone()).child(row)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_fixture_session(name, trigger.clone(), window, cx);
                }));
            let trigger = handle.clone();
            super::labelled(div().id(format!("session-row-{name}")).child(button)
                .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") && event.keystroke.modifiers == gpui::Modifiers::none() {
                        this.open_fixture_session(name, trigger.clone(), window, cx);
                        window.prevent_default();
                        cx.stop_propagation();
                    }
                })), super::Role::Button, label)
        }))
    }

    pub(super) fn open_fixture_session(&mut self, name: &'static str, trigger: gpui::FocusHandle,
        window: &mut gpui::Window, cx: &mut Context<Self>) {
        if name == "report.cleanup" {
            self.go(super::Route::AppCleanup, window, cx);
            return;
        }
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        self.deployment_watches.session = Some(SessionDetail { name, tab: 0, focus, trigger });
        cx.notify();
    }

    fn dismiss_session(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        if let Some(session) = self.deployment_watches.session.take() {
            session.trigger.focus(window, cx);
            cx.notify();
        }
    }

    pub(super) fn session_dialog(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let session = self.deployment_watches.session.as_ref()?;
        let name = session.name;
        let look = &self.look;
        let tabs = EVIDENCE.iter().enumerate().map(|(index, &(label, _))| {
            self.action(label, true, session.tab == index, cx, move |this, _, cx| {
                if let Some(session) = &mut this.deployment_watches.session { session.tab = index; }
                cx.notify();
            })
        });
        let body = self.card().occlude().w(gpui::relative(0.9)).max_w(look.length("session-dialog-width"))
            .child(div().text_size(look.length("title-text")).child(words::get(name)))
            .child(div().flex().flex_wrap().gap(look.length("item-gap")).children(tabs))
            .child(div().font_family("Fragment Mono").child(words::get(EVIDENCE[session.tab].1)))
            .child(div().flex().gap(look.length("item-gap"))
                .child(self.action("report.session_action", true, false, cx, move |this, window, cx| {
                    this.dismiss_session(window, cx);
                    this.open_report(Some(super::reporting::Target {
                        part: format!("debug.session.{name}"), label: words::get(name).to_owned(),
                    }), window, cx);
                }))
                .child(self.action("report.close_session", true, false, cx, Self::dismiss_session)));
        Some(super::labelled(div().id("debug.session-dialog").absolute().inset_0().occlude().tab_group()
            .track_focus(&session.focus).bg(self.look.color("dialog-backdrop"))
            .flex().items_center().justify_center()
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    this.dismiss_session(window, cx);
                    cx.stop_propagation();
                } else if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift { window.focus_prev(cx); } else { window.focus_next(cx); }
                    if let Some(session) = &this.deployment_watches.session {
                        if !session.focus.contains_focused(window, cx) { session.focus.focus(window, cx); }
                    }
                    window.prevent_default();
                    cx.stop_propagation();
                }
            }))
            .child(div().id("debug.session-backdrop").absolute().inset_0()
                .on_click(cx.listener(|this, _, window, cx| {
                    this.dismiss_session(window, cx);
                    cx.stop_propagation();
                })))
            .child(body), super::Role::Dialog, words::get(name)))
    }

    pub(super) fn debug_sessions(&self, cx: &mut Context<Self>) -> Div {
        let panel = &self.deployment_watches;
        let project = self.project.read(cx).value().trim().to_owned();
        let mut card = self.card();
        if let Some(path) = panel.directory.clone() {
            let selection = project.clone();
            let socket = path.clone();
            card = card.child(self.action("report.choose_voyage", !project.is_empty() && !panel.loading, false, cx, move |this, _, cx| {
                this.list_debug_voyages(socket.clone(), selection.clone(), None, cx);
            }));
            if let Some((_, listing)) = panel.listing.as_ref().filter(|(key, _)| key == &project) {
                match listing {
                    Err(error) => card = card.child(div().child(error.clone())),
                    Ok(page) => {
                        if page.voyages.is_empty() { card = card.child(words::get("report.no_project_voyages")); }
                        for entry in &page.voyages {
                            let source = (path.clone(), entry.voyage.clone());
                            let scope = project.clone();
                            let button = super::Button::new(format!("debug-voyage-{}", entry.voyage))
                                .label(entry.title.clone()).disabled(panel.loading)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.deployment_watches.source = Some(source.clone());
                                    this.deployment_watches.selection_project = Some(scope.clone());
                                    this.deployment_watches.reading = None;
                                    this.load_debug_watches(source.0.clone(), source.1.clone(), cx);
                                }));
                            card = card.child(super::labelled(div().id(format!("voyage-picker-{}", entry.voyage)).child(button),
                                super::Role::Button, entry.title.clone()));
                        }
                        if let Some(error) = &page.load_more_error { card = card.child(error.clone()); }
                        if let Some(cursor) = page.next.clone() {
                            let scope = project.clone();
                            card = card.child(self.action("report.more_voyages", !panel.loading, false, cx, move |this, _, cx| {
                                this.list_debug_voyages(path.clone(), scope.clone(), Some(cursor.clone()), cx);
                            }));
                        }
                    }
                }
            }
        }
        let Some((path, voyage)) = panel.source.clone() else {
            return if panel.directory.is_some() { card } else { self.fixture_sessions(cx) };
        };
        if panel.selection_project.as_ref().is_some_and(|scope| scope != &project) { return card; }
        let mut card = card.child(self.action("report.read_watches", !panel.loading, false, cx, move |this, _, cx| {
            this.load_debug_watches(path.clone(), voyage.clone(), cx);
        }));
        match &panel.reading {
            Some(Ok(snapshot)) => {
                card = card.child(div().child(snapshot.title.clone()));
                if snapshot.paused == Some(true) {
                    card = card.child(self.voyage_status("report.voyage_paused", "warning").self_start());
                }
                if let Some(brief) = &snapshot.brief {
                    card = card.child(div().child(words::get("crew.brief")).child(div().whitespace_normal().child(brief.clone())));
                }
                if let Some(assignment) = &snapshot.assignment {
                    card = card.child(words::get("report.approved_revision").replace("{revision}", &assignment.revision.to_string()));
                    if let Some(plan) = snapshot.plans.iter().find(|plan| plan.revision == assignment.revision) {
                        card = card.child(plan.details());
                    }
                    if let Some(checkpoint) = &snapshot.checkpoint {
                        card = card.child(words::get("report.assigned_worker").replace("{worker}", &checkpoint.worker));
                        if !checkpoint.note.is_empty() { card = card.child(checkpoint.note.clone()); }
                        if !checkpoint.evidence.is_empty() { card = card.child(checkpoint.evidence.clone()); }
                    } else {
                        card = card.child(words::get("report.awaiting_worker"));
                    }
                } else if let Some(proposal) = snapshot.plans.iter().max_by_key(|plan| plan.revision) {
                    card = card.child(words::get("report.proposed_revision").replace("{revision}", &proposal.revision.to_string()))
                        .child(proposal.details());
                }
                if !snapshot.landing.is_empty() {
                    card = card.child(words::get("report.landing_dependencies"));
                }
                for landing in &snapshot.landing {
                    let state = match landing.state.as_str() {
                        "merged" => words::get("report.pr_merged"),
                        "waiting" => words::get("report.watch_waiting"),
                        "dependencies met" => words::get("report.dependencies_met"),
                        other => other,
                    };
                    card = card.child(format!("{} · {}", landing.pr, state));
                    for blocker in &landing.blockers {
                        let reason = match blocker.reason.as_str() {
                            "awaiting merge" => words::get("report.awaiting_merge"),
                            "awaiting successful deployment" => words::get("report.awaiting_deploy"),
                            other => other,
                        };
                        let mut line = format!("{} · {}", blocker.pr, reason);
                        if let Some(env) = &blocker.environment { line.push_str(&format!(" · {env}")); }
                        if let Some(commit) = &blocker.commit { line.push_str(&format!(" · {commit}")); }
                        card = card.child(div().pl(self.look.length("item-gap")).child(line));
                    }
                }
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
                    if let Some(error) = &watch.last_provider_error {
                        card = card.child(words::get("report.last_provider_error").replace("{message}", &error.message));
                    }
                    if let Some(next) = watch.next_read_unix.and_then(|time| chrono::DateTime::from_timestamp(time, 0)) {
                        card = card.child(words::get("report.next_provider_read").replace("{time}", &next.to_rfc3339()));
                    }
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

    #[gpui::test]
    fn fixture_sessions_open_diagnostics_and_cleanup(cx: &mut gpui::TestAppContext) {
        use super::super::{audit_capture, navigation, Role, Route};

        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| {
            this.deployment_watches = Panel::default();
            audit_capture::screen("debug").unwrap().prepare(this, window, cx);
        }));
        for (name, detail, destination) in [
            ("workspace_pages.offline_recovery", "report.voyage_working", Route::Debug),
            ("crew.navigator", "report.post_reviewing", Route::Debug),
            ("report.replay_evidence", "report.subagent_finished", Route::Debug),
            ("report.cleanup", "report.carpenter_queue", Route::AppCleanup),
        ] {
            cx.run_until_parked();
            let label = format!("{}, {}", words::get(name), words::get(detail));
            let position = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), Role::Button, &label).unwrap().bounds.center());
            cx.simulate_click(position, gpui::Modifiers::none());
            cx.run_until_parked();
            cx.update(|window, cx| view.update(cx, |this, cx| {
                assert_eq!(*this.route.current(), destination);
                if destination == Route::Debug {
                    assert_eq!(this.deployment_watches.session.as_ref().unwrap().name, name);
                } else {
                    this.back(window, cx);
                }
                assert_eq!(*this.route.current(), Route::Debug);
            }));
            if destination == Route::Debug {
                let checks = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
                    .find(window.window_handle().window_id(), Role::Button, words::get("report.checks")).unwrap().bounds.center());
                cx.simulate_click(checks, gpui::Modifiers::none());
                cx.run_until_parked();
                cx.update(|_, cx| assert_eq!(view.read(cx).deployment_watches.session.as_ref().unwrap().tab, 4));
                if name == "crew.navigator" {
                    let report = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
                        .find(window.window_handle().window_id(), Role::Button, words::get("report.session_action")).unwrap().bounds.center());
                    cx.simulate_click(report, gpui::Modifiers::none());
                    cx.run_until_parked();
                    cx.update(|_, cx| assert!(view.read(cx).report.is_some()));
                }
                cx.simulate_keystrokes("escape");
                cx.run_until_parked();
                cx.update(|_, cx| assert!(view.read(cx).deployment_watches.session.is_none()));
                cx.simulate_keystrokes("enter");
                cx.run_until_parked();
                cx.update(|_, cx| assert_eq!(view.read(cx).deployment_watches.session.as_ref()
                    .map(|session| session.name), Some(name), "Enter should reopen the originating session"));
                // The App cleanup tab is behind the backdrop. Dismissing here must leave Debug selected.
                let behind = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
                    .find(window.window_handle().window_id(), Role::Button, words::get("report.cleanup")).unwrap().bounds.center());
                cx.simulate_click(behind, gpui::Modifiers::none());
                cx.run_until_parked();
                cx.update(|_, cx| {
                    assert!(view.read(cx).deployment_watches.session.is_none());
                    assert_eq!(*view.read(cx).route.current(), Route::Debug);
                });
            }
        }
    }

    #[gpui::test]
    fn debug_picker_opens_the_second_voyage_by_id(cx: &mut gpui::TestAppContext) {
        use super::super::{audit_capture, navigation, Role};

        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
        });
        let path = PathBuf::from(format!("/tmp/armada-picker-{}.sock", std::process::id()));
        let listener = UnixListener::bind(&path).unwrap();
        let server = std::thread::spawn(move || {
            let exchanges = [
                (serde_json::json!({"op":"voyage-list","project":"Harbor"}),
                 serde_json::json!({"voyages":[{"voyage":"v1","title":"Billing"}],"next":"v1"})),
                (serde_json::json!({"op":"voyage-list","project":"Harbor","before":"v1"}),
                 serde_json::json!({"voyages":[{"voyage":"v2","title":"Deploy search"}],"next":null})),
                (serde_json::json!({"op":"debug","voyage":"v2"}),
                 serde_json::json!({"voyage":"v2","title":"Deploy search","watches":[]})),
                (serde_json::json!({"op":"debug","voyage":"v2"}),
                 serde_json::json!({"voyage":"v2","title":"Deploy search","watches":[]})),
            ];
            for (expected, reply) in exchanges {
                let (mut stream, _) = listener.accept().unwrap();
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).unwrap();
                assert_eq!(ipc::decode::<serde_json::Value>("request", line.as_bytes()).unwrap(), expected);
                writeln!(stream, "{}", serde_json::json!({"ok":reply})).unwrap();
            }
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| {
            this.project.update(cx, |input, cx| input.set_value("Harbor", window, cx));
            this.deployment_watches = Panel { directory: Some(path.clone()), ..Panel::default() };
            audit_capture::screen("debug").unwrap().prepare(this, window, cx);
        }));
        cx.run_until_parked();
        for label in [words::get("report.choose_voyage"), words::get("report.more_voyages"), "Deploy search"] {
            let point = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), Role::Button, label).unwrap().bounds.center());
            cx.simulate_click(point, gpui::Modifiers::none());
            cx.run_until_parked();
        }
        cx.update(|_, cx| {
            let listing = view.read(cx).deployment_watches.listing.as_ref().unwrap().1.as_ref().unwrap();
            assert_eq!(listing.voyages.iter().map(|row| row.voyage.as_str()).collect::<Vec<_>>(), ["v1", "v2"]);
            assert!(listing.next.is_none());
            let snapshot = view.read(cx).deployment_watches.reading.as_ref().unwrap().as_ref().unwrap();
            assert_eq!(snapshot.voyage, "v2");
            assert!(snapshot.watches.is_empty());
        });
        // Change project before the outstanding Voyage read can update the view.
        cx.update(|window, cx| view.update(cx, |this, cx| {
            this.load_debug_watches(path.clone(), "v2".to_owned(), cx);
            this.project.update(cx, |input, cx| input.set_value("Other project", window, cx));
            cx.notify();
        }));
        cx.run_until_parked();
        cx.update(|window, cx| {
            let book = cx.global::<crate::labels::LabelBook>();
            let window_id = window.window_handle().window_id();
            for label in ["Billing", "Deploy search", words::get("report.read_watches")] {
                assert!(book.find(window_id, Role::Button, label).is_none());
            }
            assert!(book.find(window_id, Role::Button, words::get("report.choose_voyage")).is_some());
            assert!(!view.read(cx).deployment_watches.loading);
        });
        server.join().unwrap();
        std::fs::remove_file(path).unwrap();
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
            writeln!(stream, "{}", serde_json::json!({"ok":{"voyage":"v1","title":"Release","brief":"Verify checkout","paused":true,"watches":[{
                "pr":"app#2","commit":"abc","environment":"staging","state":"passed","evidence":"deploy-12"
            },{
                "pr":"app#3","commit":"def","environment":"production","state":"waiting",
                "next_read_unix":1800000000,"last_provider_error":{"position":8,"message":"Provider unavailable"}
            }]}})).unwrap();
        });
        let snapshot = read_snapshot(path.clone(), "v1".to_owned()).unwrap();
        server.join().unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(snapshot.brief.as_deref(), Some("Verify checkout"));
        assert_eq!(snapshot.paused, Some(true));
        assert_eq!(snapshot.watches[0].evidence.as_deref(), Some("deploy-12"));
        assert_eq!(snapshot.watches[1].next_read_unix, Some(1800000000));
        assert_eq!(snapshot.watches[1].last_provider_error.as_ref().unwrap().message, "Provider unavailable");
    }
}
