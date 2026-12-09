//! A session Fleet hosts for Bridge, against a stand-in process: intake to the
//! ledger as one row, the lease taken on the first write and every write held
//! until then, a turn started by another session's message, tune, close, and
//! resume after a quiet spell. Since 23.49.
//!
//! **The stand-in is the process seam and not the agent CLI**: a real one needs
//! a model and an account. It records what Fleet started and wrote, and says
//! what a test tells it to, through the same channel the real reader uses.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use adapter_traits::{DroneEvent, HarnessReading, Speaker};
use api::HostedSessions;
use ipc::{
    AnswerSessionAsk, GateAnswer, CallAnswer, ManifestId, SendSessionMessage, SessionGate, SessionId, SessionRow, SessionTurn, StartSession,
};
use testkit::FakeWorkProduct;

use fleet::daemon::Fleet;
use fleet::session_host::{Heard, Process, Processes, Sink, Start};
use fleet::test_support::tmp::TempDir;

pub type Hosted = Fleet;

pub struct Standing {
    pub sent: Mutex<Vec<String>>,
    pub ended: AtomicBool,
    pub pid: u32,
}

impl Process for Standing {
    fn pid(&self) -> Option<u32> {
        Some(self.pid)
    }
    fn send(&self, line: String) {
        self.sent.lock().unwrap().push(line);
    }
    fn end(&self) {
        self.ended.store(true, Ordering::SeqCst);
    }
}

#[derive(Default)]
pub struct StandIn {
    pub started: Mutex<Vec<(Start, Sink, Arc<Standing>)>>,
    /// Held by a test to keep every start waiting, as a slow slot lease or spawn does.
    pub gate: Mutex<()>,
    /// How many starts have reached the gate, held there or past it.
    pub entered: std::sync::atomic::AtomicUsize,
    /// Its processes outlive a Fleet, as a keeper's do, and the next one reattaches to them.
    pub outlives: AtomicBool,
    /// Every harness is installed, so a Job may be started on any of them.
    pub every_harness: AtomicBool,
    /// Where Codex was installed while Fleet ran, which installs it.
    pub codex: Mutex<Option<String>>,
    /// The proxy every Codex Job from now on runs through.
    pub codex_proxy: Mutex<Option<adapters::CodexProxy>>,
    /// What every Codex Job's rollout reads as after a turn.
    pub codex_reading: Mutex<Option<adapters::CodexReading>>,
}

pub struct Shared(pub Arc<StandIn>);

impl Processes for Shared {
    fn start(&self, start: &Start, sink: Sink) -> Result<Arc<dyn Process>, String> {
        self.0.entered.fetch_add(1, Ordering::SeqCst);
        drop(self.0.gate.lock().unwrap());
        let mut started = self.0.started.lock().unwrap();
        let process = Arc::new(Standing {
            sent: Mutex::new(Vec::new()),
            ended: AtomicBool::new(false),
            pid: 1000 + started.len() as u32,
        });
        started.push((start.clone(), sink, Arc::clone(&process)));
        Ok(process)
    }

    /// The session's last process still running, now speaking to the Fleet that took it back.
    fn reattach(&self, session: &str, sink: Sink) -> Option<Arc<dyn Process>> {
        if !self.0.outlives.load(Ordering::SeqCst) {
            return None;
        }
        let mut started = self.0.started.lock().unwrap();
        let kept = started.iter_mut().rev().find(|one| one.0.session == session)?;
        if kept.2.ended.load(Ordering::SeqCst) {
            return None;
        }
        kept.1 = sink;
        Some(Arc::clone(&kept.2) as Arc<dyn Process>)
    }

    fn installed(&self, harness: adapters::HostedHarness) -> bool {
        self.0.every_harness.load(Ordering::SeqCst)
            || harness == adapters::HostedHarness::AgentCli
            || self.0.codex.lock().unwrap().is_some()
    }

    fn codex_path(&self) -> Option<String> {
        self.0.codex.lock().unwrap().clone()
    }

    fn codex_installed_at(&self, at: String) {
        *self.0.codex.lock().unwrap() = Some(at);
    }

    fn codex_through(&self, proxy: Option<adapters::CodexProxy>) {
        *self.0.codex_proxy.lock().unwrap() = proxy;
    }

    fn codex_reading(&self, _session: &str) -> Option<adapters::CodexReading> {
        self.0.codex_reading.lock().unwrap().clone()
    }
}

impl StandIn {
    pub fn starts(&self) -> Vec<Start> {
        self.started
            .lock()
            .unwrap()
            .iter()
            .map(|one| one.0.clone())
            .collect()
    }
    pub fn process(&self, index: usize) -> Arc<Standing> {
        Arc::clone(&self.started.lock().unwrap()[index].2)
    }
    /// The last process started for `session`, if any.
    pub fn process_of(&self, session: &str) -> Option<Arc<Standing>> {
        let started = self.started.lock().unwrap();
        started.iter().rev().find(|one| one.0.session == session).map(|one| Arc::clone(&one.2))
    }
    pub fn says(&self, index: usize, events: Vec<DroneEvent>) {
        let _ = self.started.lock().unwrap()[index]
            .1
            .send(Heard::Events(events));
    }
    pub fn hears(&self, index: usize, heard: Heard) {
        let _ = self.started.lock().unwrap()[index].1.send(heard);
    }
    pub fn init(&self, index: usize) {
        self.says(
            index,
            vec![DroneEvent::Started {
                autonomous: None,
                session: String::new(),
                model: String::from("stand-in"),
                mcp_servers: 1,
                harness: whole(),
            }],
        );
    }
    pub fn finishes(&self, index: usize, text: &str) {
        self.says(
            index,
            vec![
                DroneEvent::Said {
                    text: text.into(),
                    by: Speaker::Drone,
                },
                DroneEvent::Ended {
                    turns: 1,
                    cost_micros: 5_000,
                    refusals: 0,
                },
            ],
        );
    }
}

pub struct Rig {
    pub fleet: Arc<Hosted>,
    pub stand_in: Arc<StandIn>,
    pub manifest: ManifestId,
    pub root: String,
    /// Where the stand-in repair keeps what it was told and takes what a test leaves it.
    pub repair_state: std::path::PathBuf,
    pub _home: TempDir,
}

/// An `init` that lacks nothing, so a stand-in process is not restarted for what it never launched with.
pub fn whole() -> HarnessReading {
    HarnessReading { name: String::from("stand-in"), update: String::from("stand-in"), version: String::from("stand-in"), mod_loaded: true, door_connected: true, task_tools: true, door: String::from("connected"), tools: Vec::new(), skills: Vec::new(), cwd: String::new() }
}

pub fn rig() -> Rig {
    rig_placing(None)
}

/// A rig whose callers and process trees are placed by a plant the test holds.
pub fn rig_placing(peers: Option<Arc<crate::peer::Placing>>) -> Rig {
    rig_fitted(|fittings| {
        if let Some(peers) = peers {
            fittings.peers = peers;
        }
    })
}

/// A rig over fittings the test changes first.
pub fn rig_fitted(
    fit: impl FnOnce(&mut fleet::daemon::Fittings),
) -> Rig {
    rig_over(TempDir::new(), fit)
}

pub fn rig_over(
    home: TempDir,
    fit: impl FnOnce(&mut fleet::daemon::Fittings),
) -> Rig {
    rig_quiet_after(home, Duration::from_secs(600), fit)
}

/// A rig whose processes go quiet after `quiet`, over fittings the test changes first.
pub fn rig_quiet_after(
    home: TempDir,
    quiet: Duration,
    fit: impl FnOnce(&mut fleet::daemon::Fittings),
) -> Rig {
    rig_standing_in(home, quiet, Arc::new(StandIn::default()), fit)
}

pub fn rig_standing_in(
    home: TempDir,
    quiet: Duration,
    stand_in: Arc<StandIn>,
    fit: impl FnOnce(&mut fleet::daemon::Fittings),
) -> Rig {
    crate::daemon::agents_ask(&home);
    let mut fittings = crate::daemon::fittings(&home, FakeWorkProduct::changed(&[]));
    fit(&mut fittings);
    let fleet = Fleet::assembled(fittings).hosting_sessions_on(
        Arc::new(Shared(Arc::clone(&stand_in))),
        quiet,
    )
    .repairing_on(crate::repairing::stand_in(home.path()));
    let one = fleet.repositories().first().expect("a served repository");
    let manifest = ManifestId::carried(one.manifest().id().as_str());
    let root = one.root().to_string();
    let repair_state = crate::repairing::state_in(home.path());
    Rig {
        fleet: Arc::new(fleet),
        stand_in,
        manifest,
        root,
        repair_state,
        _home: home,
    }
}

impl Rig {
    /// The pid the host has recorded for `session`'s process. The stand-in holds a process a
    /// moment before the host does, so a test that reads the host's record waits on this.
    pub fn pid_of(&self, session: &str) -> Option<u32> {
        self.fleet.hosts().of(session).state().process.as_ref().and_then(|process| process.pid())
    }
    /// Kit's `agent_starts` from now on: `at_once` or `ask_me`.
    pub fn agents_start(&self, word: &str) {
        std::fs::create_dir_all(self._home.path().join("kit")).expect("Kit's folder");
        std::fs::write(self._home.path().join("kit/values.yml"), format!("version: 1\nvalues:\n  agent_starts: {word}\n")).expect("Kit's values");
    }

    /// Kit's `values.yml`, as written.
    pub fn kit_values(&self, text: &str) {
        std::fs::create_dir_all(self._home.path().join("kit")).expect("Kit's folder");
        std::fs::write(self._home.path().join("kit/values.yml"), text).expect("Kit's values");
    }

    /// A start for `project`, held where `held`.
    pub async fn start_for(&self, project: Option<&str>, held: bool) -> SessionId {
        self.fleet
            .start_session(StartSession {
                harness: None,
                project: project.map(str::to_string),
                manifest_id: self.manifest.clone(),
                title: None,
                model: None,
                effort: None,
                mode: None,
                root: None,
                fork: None,
                request: None,
                after: None,
                held,
                project_rows: Vec::new(),
                on_your_words: None,
                workflow: None,
            })
            .await
            .expect("started")
            .id
    }

    /// Fleet restarted over the same home: what it kept in memory is gone and the store stays. The clock
    /// is moved on, as real time is, so a row written now never takes the id of one written before.
    pub fn restarted(self, fit: impl FnOnce(&mut fleet::daemon::Fittings)) -> Rig {
        let Rig { fleet, _home: home, .. } = self;
        drop(fleet);
        rig_over(home, |fittings| {
            let later = crate::planted::Ticking::from_nine();
            for _ in 0..1000 {
                fleet::clock::Clock::now(&later);
            }
            fittings.clock = Arc::new(later);
            fit(fittings);
        })
    }

    /// [`Rig::restarted`] with its processes outliving the Fleet, as a keeper's do, and taken back
    /// as a booting Fleet takes them.
    pub async fn restarted_keeping_processes(self) -> Rig {
        let Rig { fleet, _home: home, stand_in, .. } = self;
        drop(fleet);
        stand_in.outlives.store(true, Ordering::SeqCst);
        let rig = rig_standing_in(home, Duration::from_secs(600), stand_in, |fittings| {
            let later = crate::planted::Ticking::from_nine();
            for _ in 0..1000 {
                fleet::clock::Clock::now(&later);
            }
            fittings.clock = Arc::new(later);
        });
        Arc::clone(&rig.fleet).reattached_sessions().await;
        rig.fleet.slot_waits_ended_at_boot().await;
        rig.fleet.gate_runs_lost_at_boot().await;
        rig
    }

    pub async fn start(&self) -> SessionId {
        self.start_titled(None).await
    }

    /// The links `start_another_session` writes: `started_by` on `child`, `started_to` on `parent`.
    pub async fn started_from(&self, parent: &SessionId, child: &SessionId) {
        let now = self.fleet.now().as_str().to_string();
        let mut store = self.fleet.store().lock().await;
        for (holder, kind, target) in [(child, "started_by", parent), (parent, "started_to", child)] {
            let link = store::KeptAttachment {
                holder: store::Holder::session(holder.as_str()),
                kind: kind.to_string(),
                manifest_id: self.manifest.as_str().to_string(),
                target: target.as_str().to_string(),
                state: store::AttachmentState::Spent,
                detail: Default::default(),
                since: now.clone(),
                changed_at: now.clone(),
            };
            store.attach(&link, false).expect("kept");
        }
    }

    /// A start that waits on its start card.
    pub async fn start_held(&self) -> SessionId {
        self.start_requesting_nothing(true).await
    }

    pub async fn start_requesting_nothing(&self, held: bool) -> SessionId {
        self.fleet
            .start_session(StartSession {
                harness: None,
                project: None,
                manifest_id: self.manifest.clone(),
                title: None,
                model: None,
                effort: None,
                mode: None,
                root: None,
                fork: None,
                request: None,
                after: None,
                held,
                project_rows: Vec::new(),
                on_your_words: None,
                workflow: None,
            })
            .await
            .expect("started")
            .id
    }

    /// The home this rig's Fleet keeps its profiles and store under.
    pub fn home(&self) -> &std::path::Path {
        self._home.path()
    }

    pub async fn start_titled(&self, title: Option<&str>) -> SessionId {
        self.fleet
            .start_session(StartSession {
                harness: None,
                project: None,
                manifest_id: self.manifest.clone(),
                title: title.map(String::from),
                model: None,
                effort: None,
                mode: None,
                root: None,
                fork: None,
                request: None,
                after: None,
                held: false,
                project_rows: Vec::new(),
                on_your_words: None,
                workflow: None,
            })
            .await
            .expect("started")
            .id
    }

    /// A start carrying the words a person dispatched, which Fleet reads once. `set` fills in what
    /// the person chose themselves.
    pub async fn start_requesting(
        &self,
        request: &str,
        set: impl FnOnce(&mut StartSession),
    ) -> ipc::SessionRecord {
        let mut start = StartSession {
            harness: None,
            project: None,
            manifest_id: self.manifest.clone(),
            title: None,
            model: None,
            effort: None,
            mode: None,
            root: None,
            fork: None,
            request: Some(request.to_string()),
            after: None,
            held: false,
            project_rows: Vec::new(),
            on_your_words: None,
            workflow: None,
        };
        set(&mut start);
        Arc::clone(&self.fleet)
            .start_session_reading(start)
            .await
            .expect("started")
    }

    /// Send `text` and, where it is the first message of a Session not yet read, wait out the reading it
    /// begins, so the turn is on its way when this returns. A Session started with a request is read from
    /// its start, and its turn stays held until the test says otherwise: use [`Rig::send_unsettled`].
    pub async fn send(&self, id: &SessionId, text: &str) {
        let runtime = self.fleet.hosts().of(id.as_str());
        let fresh = !runtime.state().proposal.asked;
        self.send_unsettled(id, text).await;
        if fresh {
            eventually(|| async { !runtime.state().proposal.holds_back() }).await;
        }
    }

    pub async fn send_unsettled(&self, id: &SessionId, text: &str) {
        Arc::clone(&self.fleet)
            .send_session_message(SendSessionMessage {
                session_id: id.clone(),
                text: text.into(),
                attachments: Vec::new(),
                mentions: Vec::new(),
                sketches: Vec::new(),
            })
            .await
            .expect("taken");
    }

    pub async fn rows(&self, id: &SessionId) -> Vec<SessionRow> {
        Arc::clone(&self.fleet).get_session(id.clone()).await.expect("read").rows
    }

    pub async fn gate(&self, id: &SessionId, tool: &str, input: &str) -> GateAnswer {
        self.gate_in(&self.root, id, tool, input).await
    }

    /// A gate call made with the tool's working directory at `cwd`, which is where a relative
    /// path in the call lands.
    pub async fn gate_in(&self, cwd: &str, id: &SessionId, tool: &str, input: &str) -> GateAnswer {
        let call = format!(
            r#"{{"session_id":"{}","cwd":"{cwd}","tool_name":"{tool}","tool_input":{input}}}"#,
            id.as_str(),
        );
        let gate: SessionGate = ipc::decode("a gate", call.as_bytes()).expect("a gate");
        Arc::clone(&self.fleet).gate_session_call(gate).await.expect("answered")
    }

    pub async fn turn(&self, id: &SessionId) -> SessionTurn {
        let record = Arc::clone(&self.fleet).get_session(id.clone()).await.unwrap().session;
        record.hosted.expect("hosted").turn
    }
}

pub async fn eventually<F: std::future::Future<Output = bool>>(mut check: impl FnMut() -> F) {
    for _ in 0..500 {
        if check().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("it did not come true within five seconds");
}

pub fn denied(answer: &GateAnswer) -> bool {
    matches!(answer, GateAnswer::Hold { .. })
}

pub fn reason(answer: &GateAnswer) -> String {
    match answer {
        GateAnswer::Hold { held } => held.reason.clone(),
        GateAnswer::Rewrite { rewritten } => rewritten.reason.clone(),
        GateAnswer::Pass {} => String::new(),
    }
}

/// One Bash line put to `id`'s guard, waiting on whatever it decides.
pub fn bash_call(rig: &Rig, id: &SessionId, line: &str) -> tokio::task::JoinHandle<Result<ipc::RunOrNot, api::Refusal>> {
    let body = format!(r#"{{"tool_name":"Bash","input":{{"command":"{line}"}}}}"#);
    let asking: ipc::AskingToRun = ipc::decode("an ask", body.as_bytes()).expect("an ask");
    let (fleet, session) = (Arc::clone(&rig.fleet), id.as_str().to_string());
    tokio::spawn(async move { fleet.session_permission(&session, asking).await })
}

pub fn like_this(id: &SessionId, call: &str, kind: Option<ipc::CallKind>, folder: Option<String>) -> AnswerSessionAsk {
    AnswerSessionAsk {
        session_id: id.clone(),
        call: call.to_string(),
        answer: CallAnswer::AllowLikeThisForSession,
        note: None,
        answers: Vec::new(),
        folder,
        kind,
    }
}

pub fn kind_named(program: &str, script: Option<&str>) -> Option<ipc::CallKind> {
    Some(ipc::CallKind { program: program.into(), script: script.map(str::to_string) })
}

/// The ask a session is waiting on, once it is.
pub async fn asked_on(rig: &Rig, id: &SessionId) -> ipc::CallInFlight {
    let seen = Mutex::new(None);
    eventually(|| async {
        let now = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session.hosted.unwrap().asked;
        let some = now.is_some();
        *seen.lock().unwrap() = now;
        some
    })
    .await;
    seen.into_inner().unwrap().unwrap()
}
