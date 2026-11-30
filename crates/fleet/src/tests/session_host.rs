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

use adapter_traits::{CallDetail, DroneEvent, HarnessReading, Speaker};
use api::{HostedSessions, Sessions};
use ipc::{
    AnswerSessionAsk, CloseSession, GateAnswer, CallAnswer, ManifestId, SendSessionMessage,
    SessionAskState, SessionFact, SessionGate, SessionId, SessionMode, SessionOrigin,
    SessionReport, SessionRow, SessionState, SessionTurn, SessionVoice, StartSession, TuneSession,
};
use testkit::{FakeHarness, FakeVcs, FakeWorkProduct};

use crate::daemon::Fleet;
use crate::session_host::{address_of, Heard, Process, Processes, Sink, Start};
use crate::tests::daemon::a_fleet;
use crate::tests::tmp::TempDir;

pub(super) type Hosted = Fleet<FakeHarness, FakeVcs, FakeWorkProduct>;

pub(super) struct Standing {
    pub(super) sent: Mutex<Vec<String>>,
    pub(super) ended: AtomicBool,
    pid: u32,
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
pub(super) struct StandIn {
    started: Mutex<Vec<(Start, Sink, Arc<Standing>)>>,
    /// Held by a test to keep every start waiting, as a slow slot lease or spawn does.
    gate: Mutex<()>,
    /// How many starts have reached the gate, held there or past it.
    entered: std::sync::atomic::AtomicUsize,
    /// Its processes outlive a Fleet, as a keeper's do, and the next one reattaches to them.
    outlives: AtomicBool,
}

pub(super) struct Shared(pub(super) Arc<StandIn>);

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
}

impl StandIn {
    pub(super) fn starts(&self) -> Vec<Start> {
        self.started
            .lock()
            .unwrap()
            .iter()
            .map(|one| one.0.clone())
            .collect()
    }
    pub(super) fn process(&self, index: usize) -> Arc<Standing> {
        Arc::clone(&self.started.lock().unwrap()[index].2)
    }
    /// The last process started for `session`, if any.
    pub(super) fn process_of(&self, session: &str) -> Option<Arc<Standing>> {
        let started = self.started.lock().unwrap();
        started.iter().rev().find(|one| one.0.session == session).map(|one| Arc::clone(&one.2))
    }
    pub(super) fn says(&self, index: usize, events: Vec<DroneEvent>) {
        let _ = self.started.lock().unwrap()[index]
            .1
            .send(Heard::Events(events));
    }
    pub(super) fn hears(&self, index: usize, heard: Heard) {
        let _ = self.started.lock().unwrap()[index].1.send(heard);
    }
    pub(super) fn init(&self, index: usize) {
        self.says(
            index,
            vec![DroneEvent::Started {
                session: String::new(),
                model: String::from("stand-in"),
                mcp_servers: 1,
                harness: whole(),
            }],
        );
    }
    pub(super) fn finishes(&self, index: usize, text: &str) {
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

pub(super) struct Rig {
    pub(super) fleet: Arc<Hosted>,
    pub(super) stand_in: Arc<StandIn>,
    pub(super) manifest: ManifestId,
    pub(super) root: String,
    /// Where the stand-in repair keeps what it was told and takes what a test leaves it.
    pub(super) repair_state: std::path::PathBuf,
    _home: TempDir,
}

/// An `init` that lacks nothing, so a stand-in process is not restarted for what it never launched with.
pub(super) fn whole() -> HarnessReading {
    HarnessReading { name: String::from("stand-in"), update: String::from("stand-in"), version: String::from("stand-in"), mod_loaded: true, door_connected: true, task_tools: true, door: String::from("connected"), tools: Vec::new(), skills: Vec::new() }
}

fn rig() -> Rig {
    rig_placing(None)
}

/// A rig whose callers and process trees are placed by a plant the test holds.
pub(super) fn rig_placing(peers: Option<Arc<crate::tests::peer::Placing>>) -> Rig {
    rig_fitted(|fittings| {
        if let Some(peers) = peers {
            fittings.peers = peers;
        }
    })
}

/// A rig over fittings the test changes first.
pub(super) fn rig_fitted(
    fit: impl FnOnce(&mut crate::daemon::Fittings<FakeHarness, FakeVcs, FakeWorkProduct>),
) -> Rig {
    rig_over(TempDir::new(), fit)
}

fn rig_over(
    home: TempDir,
    fit: impl FnOnce(&mut crate::daemon::Fittings<FakeHarness, FakeVcs, FakeWorkProduct>),
) -> Rig {
    rig_quiet_after(home, Duration::from_secs(600), fit)
}

/// A rig whose processes go quiet after `quiet`, over fittings the test changes first.
pub(super) fn rig_quiet_after(
    home: TempDir,
    quiet: Duration,
    fit: impl FnOnce(&mut crate::daemon::Fittings<FakeHarness, FakeVcs, FakeWorkProduct>),
) -> Rig {
    rig_standing_in(home, quiet, Arc::new(StandIn::default()), fit)
}

fn rig_standing_in(
    home: TempDir,
    quiet: Duration,
    stand_in: Arc<StandIn>,
    fit: impl FnOnce(&mut crate::daemon::Fittings<FakeHarness, FakeVcs, FakeWorkProduct>),
) -> Rig {
    crate::tests::daemon::agents_ask(&home);
    let mut fittings = crate::tests::daemon::fittings(&home, FakeWorkProduct::changed(&[]));
    fit(&mut fittings);
    let fleet = Fleet::assembled(fittings).hosting_sessions_on(
        Arc::new(Shared(Arc::clone(&stand_in))),
        quiet,
    )
    .repairing_on(crate::tests::repairing::stand_in(home.path()));
    let one = fleet.repositories().first().expect("a served repository");
    let manifest = ManifestId::carried(one.manifest().id().as_str());
    let root = one.root().to_string();
    let repair_state = crate::tests::repairing::state_in(home.path());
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
    /// Kit's `agent_starts` from now on: `at_once` or `ask_me`.
    pub(super) fn agents_start(&self, word: &str) {
        std::fs::create_dir_all(self._home.path().join("kit")).expect("Kit's folder");
        std::fs::write(self._home.path().join("kit/values.yml"), format!("version: 1\nvalues:\n  agent_starts: {word}\n")).expect("Kit's values");
    }

    /// Kit's `values.yml`, as written.
    pub(super) fn kit_values(&self, text: &str) {
        std::fs::create_dir_all(self._home.path().join("kit")).expect("Kit's folder");
        std::fs::write(self._home.path().join("kit/values.yml"), text).expect("Kit's values");
    }

    /// A start for `project`, held where `held`.
    pub(super) async fn start_for(&self, project: Option<&str>, held: bool) -> SessionId {
        self.fleet
            .start_session(StartSession {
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
    pub(super) fn restarted(self, fit: impl FnOnce(&mut crate::daemon::Fittings<FakeHarness, FakeVcs, FakeWorkProduct>)) -> Rig {
        let Rig { fleet, _home: home, .. } = self;
        drop(fleet);
        rig_over(home, |fittings| {
            let later = crate::tests::planted::Ticking::from_nine();
            for _ in 0..1000 {
                crate::clock::Clock::now(&later);
            }
            fittings.clock = Arc::new(later);
            fit(fittings);
        })
    }

    /// [`Rig::restarted`] with its processes outliving the Fleet, as a keeper's do, and taken back
    /// as a booting Fleet takes them.
    pub(super) async fn restarted_keeping_processes(self) -> Rig {
        let Rig { fleet, _home: home, stand_in, .. } = self;
        drop(fleet);
        stand_in.outlives.store(true, Ordering::SeqCst);
        let rig = rig_standing_in(home, Duration::from_secs(600), stand_in, |fittings| {
            let later = crate::tests::planted::Ticking::from_nine();
            for _ in 0..1000 {
                crate::clock::Clock::now(&later);
            }
            fittings.clock = Arc::new(later);
        });
        Arc::clone(&rig.fleet).reattached_sessions().await;
        rig.fleet.slot_waits_ended_at_boot().await;
        rig.fleet.gate_runs_lost_at_boot().await;
        rig
    }

    pub(super) async fn start(&self) -> SessionId {
        self.start_titled(None).await
    }

    /// The links `start_another_session` writes: `started_by` on `child`, `started_to` on `parent`.
    pub(super) async fn started_from(&self, parent: &SessionId, child: &SessionId) {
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
    pub(super) async fn start_held(&self) -> SessionId {
        self.start_requesting_nothing(true).await
    }

    async fn start_requesting_nothing(&self, held: bool) -> SessionId {
        self.fleet
            .start_session(StartSession {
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
    pub(super) fn home(&self) -> &std::path::Path {
        self._home.path()
    }

    pub(super) async fn start_titled(&self, title: Option<&str>) -> SessionId {
        self.fleet
            .start_session(StartSession {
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
    pub(super) async fn start_requesting(
        &self,
        request: &str,
        set: impl FnOnce(&mut StartSession),
    ) -> ipc::SessionRecord {
        let mut start = StartSession {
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
    pub(super) async fn send(&self, id: &SessionId, text: &str) {
        let runtime = self.fleet.hosts().of(id.as_str());
        let fresh = !runtime.state().proposal.asked;
        self.send_unsettled(id, text).await;
        if fresh {
            eventually(|| async { !runtime.state().proposal.holds_back() }).await;
        }
    }

    pub(super) async fn send_unsettled(&self, id: &SessionId, text: &str) {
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

    pub(super) async fn rows(&self, id: &SessionId) -> Vec<SessionRow> {
        Arc::clone(&self.fleet).get_session(id.clone()).await.expect("read").rows
    }

    pub(super) async fn gate(&self, id: &SessionId, tool: &str, input: &str) -> GateAnswer {
        self.gate_in(&self.root, id, tool, input).await
    }

    /// A gate call made with the tool's working directory at `cwd`, which is where a relative
    /// path in the call lands.
    pub(super) async fn gate_in(&self, cwd: &str, id: &SessionId, tool: &str, input: &str) -> GateAnswer {
        let call = format!(
            r#"{{"session_id":"{}","cwd":"{cwd}","tool_name":"{tool}","tool_input":{input}}}"#,
            id.as_str(),
        );
        let gate: SessionGate = ipc::decode("a gate", call.as_bytes()).expect("a gate");
        Arc::clone(&self.fleet).gate_session_call(gate).await.expect("answered")
    }

    pub(super) async fn turn(&self, id: &SessionId) -> SessionTurn {
        let record = Arc::clone(&self.fleet).get_session(id.clone()).await.unwrap().session;
        record.hosted.expect("hosted").turn
    }
}

pub(super) async fn eventually<F: std::future::Future<Output = bool>>(mut check: impl FnMut() -> F) {
    for _ in 0..500 {
        if check().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("it did not come true within five seconds");
}

pub(super) fn denied(answer: &GateAnswer) -> bool {
    matches!(answer, GateAnswer::Hold { .. })
}

pub(super) fn reason(answer: &GateAnswer) -> String {
    match answer {
        GateAnswer::Hold { held } => held.reason.clone(),
        GateAnswer::Rewrite { rewritten } => rewritten.reason.clone(),
        GateAnswer::Pass {} => String::new(),
    }
}

#[tokio::test]
async fn a_hosted_session_is_one_row_that_holds_nothing_until_it_writes() {
    let rig = rig();
    let id = rig.start().await;

    let listed = rig
        .fleet
        .list_sessions(None, None, None)
        .await
        .unwrap()
        .sessions;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].origin, SessionOrigin::Bridge);
    assert!(
        listed[0].attachments.is_empty(),
        "no slot and no branch at birth"
    );
    let hosted = listed[0].hosted.clone().expect("hosted facts");
    assert_eq!(
        hosted.mode,
        SessionMode::Auto,
        "auto unless the person says"
    );
    assert!(!hosted.running, "no process until the first message");
    assert!(rig.stand_in.starts().is_empty());

    // The mod in a hosted session reports it as a terminal one, and its end.
    let mod_says = |fact| SessionReport {
        harness: adapters::HOSTED_HARNESS.into(),
        session_id: id.clone(),
        fact,
    };
    rig.fleet
        .report_session(mod_says(SessionFact::Started {
            cwd: rig.root.clone(),
            title: Some("a title the mod read".into()),
            origin: SessionOrigin::Terminal,
            mod_version: None,
        }))
        .await
        .unwrap();
    rig.fleet
        .report_session(mod_says(SessionFact::Ended {
            reason: "exit".into(),
        }))
        .await
        .unwrap();
    let after = rig
        .fleet
        .list_sessions(None, None, None)
        .await
        .unwrap()
        .sessions;
    assert_eq!(after.len(), 1, "one row, not two");
    assert_eq!(after[0].origin, SessionOrigin::Bridge);
    assert_eq!(
        after[0].state,
        SessionState::Live,
        "Fleet ends a session it hosts"
    );
}

#[tokio::test]
async fn a_message_starts_the_process_and_the_thread_follows_the_turn() {
    let rig = rig();
    let id = rig.start().await;
    rig.send(&id, "fix the login\nwith care").await;

    let starts = rig.stand_in.starts();
    assert_eq!(starts.len(), 1);
    assert_eq!(starts[0].session, id.as_str());
    assert!(!starts[0].resuming);
    assert_eq!(starts[0].directory, rig.root);
    assert_eq!(starts[0].name, address_of(id.as_str()));
    let line = rig.stand_in.process(0).sent.lock().unwrap()[0].clone();
    assert!(line.contains("fix the login"));
    assert_eq!(rig.turn(&id).await, SessionTurn::Working { woken_by: None });

    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "done");
    eventually(|| async { rig.turn(&id).await == SessionTurn::Idle }).await;

    let thread = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap();
    assert_eq!(thread.session.title.as_deref(), Some("fix the login"));
    assert!(thread.session.last_turn_at.is_some());
    assert!(matches!(
        &thread.rows[..],
        [
            SessionRow::Message { from: SessionVoice::You, .. },
            SessionRow::Message { from: SessionVoice::Agent, text, .. }
        ] if text == "done"
    ));
}

#[tokio::test]
async fn a_write_is_held_until_the_first_one_leases_a_slot_and_the_session_moves_into_it() {
    let rig = rig();
    let id = rig.start().await;
    rig.send(&id, "change a file").await;
    rig.stand_in.init(0);

    // Reads and a write outside the repository never lease.
    let read = rig.gate(&id, "Bash", r#"{"command":"git status"}"#).await;
    assert!(!denied(&read));
    let chain = format!(
        r#"{{"command":"cd {} && ls .claude/hooks/ && cat a.json | head -80 && git worktree list | head -20"}}"#,
        rig.root
    );
    assert!(!denied(&rig.gate(&id, "Bash", &chain).await));
    let scratch = rig
        .gate(&id, "Write", r#"{"file_path":"/tmp/notes.txt"}"#)
        .await;
    assert!(!denied(&scratch));
    assert!(rig
        .fleet
        .list_sessions(None, None, None)
        .await
        .unwrap()
        .sessions[0]
        .attachments
        .is_empty());

    // The first write into the checkout is held, and leases.
    let path = format!("{}/src/lib.rs", rig.root);
    let first = rig
        .gate(&id, "Edit", &format!(r#"{{"file_path":"{path}"}}"#))
        .await;
    assert!(denied(&first), "the write is held");
    assert!(reason(&first).contains("Slot 1"));
    let record = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap();
    let held: Vec<_> = record
        .session
        .attachments
        .iter()
        .map(|one| (one.kind.as_str(), one.target.as_str()))
        .collect();
    assert!(held.contains(&("slot", "1")), "{held:?}");
    assert!(held
        .iter()
        .any(|(kind, target)| *kind == "branch" && target.contains("session-")));
    assert!(record
        .rows
        .iter()
        .any(|row| matches!(row, SessionRow::Lease { slot: 1, .. })));

    // A second write in the same turn leases nothing more and is held too.
    let again = rig
        .gate(&id, "Write", &format!(r#"{{"file_path":"{path}"}}"#))
        .await;
    assert!(denied(&again));
    assert_eq!(
        rig.fleet
            .list_sessions(None, None, None)
            .await
            .unwrap()
            .sessions[0]
            .attachments
            .iter()
            .filter(|one| one.kind == "slot")
            .count(),
        1
    );

    // The turn ends; Fleet ends the process and resumes it in the slot.
    rig.stand_in.finishes(0, "I will stop here");
    eventually(|| async { rig.stand_in.starts().len() == 2 }).await;
    assert!(rig.stand_in.process(0).ended.load(Ordering::SeqCst));
    let moved = &rig.stand_in.starts()[1];
    assert!(moved.resuming, "the same session, resumed");
    assert_eq!(moved.directory, adapter_traits::slot_path(&rig.root, 1));
    let told = rig.stand_in.process(1).sent.lock().unwrap()[0].clone();
    assert!(told.contains("You are now in"));
    let thread = rig.rows(&id).await;
    assert!(
        !thread.iter().any(
            |row| matches!(row, SessionRow::Message { text, .. } if text == "I will stop here")
        ),
        "what the agent said standing down is not shown"
    );

    // In the slot a write goes through; the main checkout is still refused.
    rig.stand_in.init(1);
    let inside = format!("{}/src/lib.rs", adapter_traits::slot_path(&rig.root, 1));
    assert!(!denied(
        &rig.gate(&id, "Edit", &format!(r#"{{"file_path":"{inside}"}}"#))
            .await
    ));
    let outside = rig
        .gate(&id, "Edit", &format!(r#"{{"file_path":"{path}"}}"#))
        .await;
    assert!(denied(&outside));
    assert!(reason(&outside).contains("main checkout"));
}

#[tokio::test]
async fn another_sessions_message_wakes_the_target_and_names_who() {
    let rig = rig();
    let a = rig.start().await;
    let b = rig.start().await;
    rig.send(&a, "hello a").await;
    rig.send(&b, "hello b").await;
    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "a ready");
    rig.stand_in.init(1);
    rig.stand_in.finishes(1, "b ready");
    eventually(|| async { rig.turn(&b).await == SessionTurn::Idle }).await;

    // A writes to B with SendMessage; the CLI delivers it to B's live process.
    rig.stand_in.says(
        0,
        vec![DroneEvent::Called {
            tool: "SendMessage".into(),
            call: "toolu_1".into(),
            detail: CallDetail::of(&format!("to {}: please review", address_of(b.as_str()))),
        }],
    );
    eventually(|| async { rig.rows(&b).await.len() == 3 }).await;
    // B's turn starts with no message of the person's outstanding.
    rig.stand_in.init(1);
    eventually(|| async {
        matches!(
            rig.turn(&b).await,
            SessionTurn::Working { woken_by: Some(_) }
        )
    })
    .await;
    match rig.turn(&b).await {
        SessionTurn::Working { woken_by: Some(by) } => assert_eq!(by.id, a.as_str()),
        other => panic!("{other:?}"),
    }
    let rows = rig.rows(&b).await;
    assert!(matches!(
        &rows[2],
        SessionRow::Message { from: SessionVoice::Session { id, .. }, text, .. }
            if id == a.as_str() && text == "please review"
    ));
    rig.stand_in.finishes(1, "reviewed");
    eventually(|| async { rig.turn(&b).await == SessionTurn::Idle }).await;
}

#[tokio::test]
async fn a_document_a_hosted_session_writes_is_on_its_ledger_and_code_is_not() {
    let rig = rig();
    let id = rig.start().await;
    rig.send(&id, "write it up").await;
    rig.stand_in.init(0);
    let call = |tool: &str, detail: &str| DroneEvent::Called {
        tool: tool.into(),
        call: "toolu_3".into(),
        detail: CallDetail::of(detail),
    };
    rig.stand_in.says(
        0,
        vec![
            call("Write", "/repo/docs/spikes/clock.md +30"),
            call("Write", "/repo/src/clock.rs +10"),
            call("Edit", "/repo/docs/index.md +2 -1"),
        ],
    );
    eventually(|| async {
        let listed = rig.fleet.list_sessions(None, None, None).await.unwrap();
        listed.sessions[0].attachments.iter().any(|one| one.kind == "artifact")
    })
    .await;

    let listed = rig.fleet.list_sessions(None, None, None).await.unwrap().sessions;
    let kept: Vec<_> = listed[0]
        .attachments
        .iter()
        .filter(|one| one.kind == "artifact")
        .map(|one| (one.target.as_str(), one.detail.get("form").map(String::as_str)))
        .collect();
    assert_eq!(kept, [("/repo/docs/spikes/clock.md", Some("file"))]);
}

/// **What a hosted session's subagent edits is the session's work**: the build record hears it, though the thread does not draw it.
#[tokio::test]
async fn a_subagents_edit_is_the_hosted_sessions_work_in_its_build() {
    let rig = rig();
    let id = rig.start().await;
    rig.send(&id, "build it").await;
    rig.stand_in.init(0);
    let call = |tool: &str, detail: &str| DroneEvent::Called {
        tool: tool.into(),
        call: "toolu_9".into(),
        detail: CallDetail::of(detail),
    };
    rig.stand_in.hears(0, Heard::Subagent { events: vec![call(testkit::EDITS, "/repo/src/clock.rs")], call: None });
    eventually(|| async {
        let listed = rig.fleet.list_sessions(None, None, None).await.unwrap();
        listed.sessions[0].build.as_ref().is_some_and(|build| build.phase == ipc::BuildPhase::Implement)
    })
    .await;
}

/// A start that takes long is not the send's to wait on: Bridge gives a send twenty seconds, and a
/// start past them read as `bridge.not_sent` while the message was already on the thread.
#[tokio::test(flavor = "multi_thread")]
async fn a_message_is_taken_while_the_process_it_needs_is_still_starting() {
    let rig = rig();
    let id = rig.start().await;
    rig.send(&id, "hello").await;
    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "ready");
    eventually(|| async { rig.turn(&id).await == SessionTurn::Idle }).await;
    rig.fleet
        .tune_session(TuneSession { session_id: id.clone(), model: None, effort: None, mode: SessionMode::Auto })
        .await
        .unwrap();
    assert!(rig.stand_in.process(0).ended.load(Ordering::SeqCst));

    let held = rig.stand_in.gate.lock().unwrap();
    // On its own task: a send that waits on the start holds the thread it runs on.
    let fleet = Arc::clone(&rig.fleet);
    let sent = SendSessionMessage { session_id: id.clone(), text: "again".into(), attachments: Vec::new(), mentions: Vec::new(), sketches: Vec::new() };
    let sending = tokio::spawn(async move { fleet.send_session_message(sent).await });
    tokio::time::timeout(Duration::from_secs(10), sending)
        .await
        .expect("the send answers while the process is still starting")
        .unwrap()
        .unwrap();
    assert_eq!(rig.stand_in.starts().len(), 1, "the start is still held");
    drop(held);

    // Delivery follows the start, so the process being there says nothing yet of what it was sent.
    eventually(|| async {
        rig.stand_in.starts().len() == 2 && !rig.stand_in.process(1).sent.lock().unwrap().is_empty()
    })
    .await;
    let line = rig.stand_in.process(1).sent.lock().unwrap()[0].clone();
    assert!(line.contains("again"), "the message reaches the new process: {line}");
}

/// Two notices reaching an idle Job at once each started a process, the second keeper took the first's
/// socket, and the first agent's end was read as the Job dying (5 Nov 2026, "Finish the operator").
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_senders_at_once_start_one_process() {
    let rig = rig();
    let id = rig.start().await;
    rig.send(&id, "hello").await;
    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "ready");
    eventually(|| async { rig.turn(&id).await == SessionTurn::Idle }).await;
    rig.fleet
        .tune_session(TuneSession { session_id: id.clone(), model: None, effort: None, mode: SessionMode::Auto })
        .await
        .unwrap();
    assert!(rig.stand_in.process(0).ended.load(Ordering::SeqCst));

    let held = rig.stand_in.gate.lock().unwrap();
    let starting = (0..2)
        .map(|_| {
            let (fleet, id) = (Arc::clone(&rig.fleet), id.as_str().to_string());
            tokio::spawn(async move {
                let (_, hosting) = fleet.session_and_hosting(&id).await.expect("hosted");
                fleet.ensure_process(&id, &hosting).await
            })
        })
        .collect::<Vec<_>>();
    // Both are past the store and at the start, or waiting their turn for it.
    tokio::time::sleep(Duration::from_millis(300)).await;
    drop(held);
    for one in starting {
        one.await.unwrap().expect("a process");
    }
    assert_eq!(rig.stand_in.starts().len(), 2, "one process before the tune, and one after");
}

/// A Job moved into its slot or restarted resumes its process, and the agent's relay asks the door
/// for its tools as it boots. Fleet recorded the pid only after the resume's bookkeeping, which waits
/// on the store: on a busy Fleet the relay came first, was placed as no Job's, came up without the
/// permission tool and exited at its first command, and its restart did the same (30 Nov 2026).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_resumed_process_is_placed_while_its_bookkeeping_waits_on_the_store() {
    use api::Admitting;

    let rig = rig();
    let id = rig.start().await;
    rig.send(&id, "hello").await;
    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "ready");
    eventually(|| async { rig.turn(&id).await == SessionTurn::Idle }).await;
    rig.fleet
        .tune_session(TuneSession { session_id: id.clone(), model: None, effort: None, mode: SessionMode::Auto })
        .await
        .unwrap();
    assert!(rig.stand_in.process(0).ended.load(Ordering::SeqCst));
    let caller = api::Caller::at("127.0.0.1:50998".parse().unwrap());
    assert!(rig.fleet.words_reach_at(caller).await.is_none(), "no process, no placement");

    // The start is held at the spawn, past every read before it, so the store is taken only after.
    let held = rig.stand_in.gate.lock().unwrap();
    let starting = {
        let (fleet, id) = (Arc::clone(&rig.fleet), id.as_str().to_string());
        tokio::spawn(async move {
            let (_, hosting) = fleet.session_and_hosting(&id).await.expect("hosted");
            fleet.ensure_process(&id, &hosting).await
        })
    };
    eventually(|| async { rig.stand_in.entered.load(Ordering::SeqCst) == 2 }).await;
    let busy = rig.fleet.store().lock().await;
    drop(held);

    eventually(|| async { rig.fleet.words_reach_at(caller).await.is_some_and(|reach| reach.may("ask_the_person")) })
        .await;
    drop(busy);
    starting.await.unwrap().expect("a process");
    assert!(rig.stand_in.starts()[1].resuming, "the second start resumes the conversation");
}

#[tokio::test]
async fn a_message_to_a_session_whose_process_ended_resumes_it() {
    let rig = rig();
    let a = rig.start().await;
    let b = rig.start().await;
    rig.started_from(&a, &b).await;
    rig.send(&a, "hello a").await;
    rig.send(&b, "hello b").await;
    rig.stand_in.init(1);
    rig.stand_in.finishes(1, "b ready");
    eventually(|| async { rig.turn(&b).await == SessionTurn::Idle }).await;

    // Tuning ends a process that is idle, as a quiet spell does.
    rig.fleet
        .tune_session(TuneSession {
            session_id: b.clone(),
            model: None,
            effort: None,
            mode: SessionMode::Auto,
        })
        .await
        .unwrap();
    assert!(rig.stand_in.process(1).ended.load(Ordering::SeqCst));

    rig.stand_in.says(
        0,
        vec![DroneEvent::Called {
            tool: "SendMessage".into(),
            call: "toolu_2".into(),
            detail: CallDetail::of(&format!("to {}: are you there", address_of(b.as_str()))),
        }],
    );
    eventually(|| async { rig.stand_in.starts().len() == 3 }).await;
    let resumed = &rig.stand_in.starts()[2];
    assert_eq!(resumed.session, b.as_str());
    assert!(resumed.resuming);
    let line = rig.stand_in.process(2).sent.lock().unwrap()[0].clone();
    assert!(line.contains("are you there"));
}

/// A Job that did not start the receiver, and was not started by it, wakes it as any Job does: the
/// receiver's process is started with the message, which its thread draws as the sender's.
#[tokio::test]
async fn a_message_from_a_job_outside_its_tree_resumes_a_session_whose_process_ended() {
    let rig = rig();
    let a = rig.start().await;
    let b = rig.start().await;
    rig.send(&a, "hello a").await;
    rig.send(&b, "hello b").await;
    rig.stand_in.init(1);
    rig.stand_in.finishes(1, "b ready");
    eventually(|| async { rig.turn(&b).await == SessionTurn::Idle }).await;
    rig.fleet
        .tune_session(TuneSession { session_id: b.clone(), model: None, effort: None, mode: SessionMode::Auto })
        .await
        .unwrap();

    rig.stand_in.says(
        0,
        vec![DroneEvent::Called {
            tool: "SendMessage".into(),
            call: "toolu_2".into(),
            detail: CallDetail::of(&format!("to {}: are you there", address_of(b.as_str()))),
        }],
    );
    eventually(|| async { rig.stand_in.starts().len() == 3 }).await;
    let resumed = &rig.stand_in.starts()[2];
    assert_eq!(resumed.session, b.as_str());
    assert!(resumed.resuming);
    let line = rig.stand_in.process(2).sent.lock().unwrap()[0].clone();
    assert!(line.contains("are you there") && line.contains(&address_of(a.as_str())), "the sender is named: {line}");
    assert!(rig.rows(&b).await.iter().any(|row| matches!(
        row,
        SessionRow::Message { from: SessionVoice::Session { id, .. }, text, .. } if id == a.as_str() && text == "are you there"
    )));
}

/// Where the mod's hooks are skipped, a `SendMessage` to an ended Job is sent before anything can
/// refuse it. Fleet does not start the ended Job with it, and says so on the sender's thread.
#[tokio::test]
async fn a_message_to_an_ended_session_leaves_it_ended_and_tells_the_sender() {
    let rig = rig();
    let a = rig.start().await;
    let b = rig.start().await;
    rig.send(&a, "hello a").await;
    rig.send(&b, "hello b").await;
    rig.stand_in.init(1);
    rig.stand_in.finishes(1, "b ready");
    eventually(|| async { rig.turn(&b).await == SessionTurn::Idle }).await;
    Arc::clone(&rig.fleet).close_session(CloseSession { session_id: b.clone() }).await.unwrap();
    let before = rig.rows(&b).await.len();

    rig.stand_in.says(
        0,
        vec![DroneEvent::Called {
            tool: "SendMessage".into(),
            call: "toolu_2".into(),
            detail: CallDetail::of(&format!("to {}: are you there", address_of(b.as_str()))),
        }],
    );
    let refused = format!("`SendMessage` to {} is refused: that Job has ended", address_of(b.as_str()));
    eventually(|| async {
        rig.rows(&a).await.iter().any(|row| matches!(row, SessionRow::Message { text, .. } if *text == refused))
    })
    .await;
    assert_eq!(rig.stand_in.starts().len(), 2, "the receiver is not started again");
    assert_eq!(rig.rows(&b).await.len(), before, "nothing is drawn on the receiver's thread");
}

#[tokio::test]
async fn a_session_resumed_with_no_slot_is_leased_one_before_its_process_starts() {
    let rig = rig();
    let id = rig.start().await;
    rig.send(&id, "hello").await;
    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "ready");
    eventually(|| async { rig.turn(&id).await == SessionTurn::Idle }).await;
    rig.fleet
        .tune_session(TuneSession {
            session_id: id.clone(),
            model: None,
            effort: None,
            mode: SessionMode::Auto,
        })
        .await
        .unwrap();

    rig.send(&id, "carry on").await;
    eventually(|| async { rig.stand_in.starts().len() == 2 }).await;
    let slot = adapter_traits::slot_path(&rig.root, 1);
    let resumed = &rig.stand_in.starts()[1];
    assert!(resumed.resuming);
    assert_eq!(resumed.directory, slot);

    // Its first call is not the one that moves it: a write in the slot passes, and no
    // second process is started.
    let write = format!(r#"{{"file_path":"{slot}/src/lib.rs"}}"#);
    assert!(!denied(&rig.gate(&id, "Edit", &write).await));
    assert_eq!(rig.stand_in.starts().len(), 2);
}

#[tokio::test]
async fn tuning_ends_an_idle_process_and_the_next_message_resumes_on_the_new_settings() {
    let rig = rig();
    let id = rig.start().await;
    rig.send(&id, "first").await;
    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "ok");
    eventually(|| async { rig.turn(&id).await == SessionTurn::Idle }).await;

    let tuned = rig
        .fleet
        .tune_session(TuneSession {
            session_id: id.clone(),
            model: Some("another-model".into()),
            effort: Some("high".into()),
            mode: SessionMode::Plan,
        })
        .await
        .unwrap();
    let hosted = tuned.hosted.unwrap();
    assert_eq!(
        (
            hosted.model.as_deref(),
            hosted.effort.as_deref(),
            hosted.mode,
            hosted.running
        ),
        (Some("another-model"), Some("high"), SessionMode::Plan, false)
    );
    assert!(rig.stand_in.process(0).ended.load(Ordering::SeqCst));

    rig.send(&id, "second").await;
    let next = &rig.stand_in.starts()[1];
    assert!(next.resuming);
    assert_eq!(
        (next.model.as_deref(), next.effort.as_deref(), next.mode),
        (Some("another-model"), Some("high"), SessionMode::Plan)
    );
}

#[tokio::test]
async fn a_quiet_process_is_ended_and_closing_ends_the_row_and_refuses_more() {
    let rig = rig();
    let home = TempDir::new();
    let stand_in = Arc::new(StandIn::default());
    let quick = Arc::new(
        a_fleet(&home, FakeWorkProduct::changed(&[]))
            .hosting_sessions_on(Arc::new(Shared(Arc::clone(&stand_in))), Duration::ZERO),
    );
    let one = quick.repositories().first().unwrap();
    let id = quick
        .start_session(StartSession {
            project: None,
            manifest_id: ManifestId::carried(one.manifest().id().as_str()),
            title: Some("quiet".into()),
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
        .unwrap()
        .id;
    Arc::clone(&quick)
        .send_session_message(SendSessionMessage {
            session_id: id.clone(),
            text: "go".into(),
            attachments: Vec::new(),
            mentions: Vec::new(),
            sketches: Vec::new(),
        })
        .await
        .unwrap();
    // The first message is read before its turn goes out.
    let runtime = quick.hosts().of(id.as_str());
    eventually(|| async { !runtime.state().proposal.holds_back() }).await;
    stand_in.init(0);
    stand_in.finishes(0, "ok");
    eventually(|| async {
        quick.sweep_quiet().await;
        stand_in.process(0).ended.load(Ordering::SeqCst)
    })
    .await;

    // Resumed by the next message, under the same id.
    Arc::clone(&quick)
        .send_session_message(SendSessionMessage {
            session_id: id.clone(),
            text: "again".into(),
            attachments: Vec::new(),
            mentions: Vec::new(),
            sketches: Vec::new(),
        })
        .await
        .unwrap();
    assert!(stand_in.starts()[1].resuming);

    let closed = Arc::clone(&quick)
        .close_session(CloseSession {
            session_id: id.clone(),
        })
        .await
        .unwrap();
    assert_eq!(closed.state, SessionState::Ended);
    assert_eq!(closed.end_reason.as_deref(), Some("closed"));
    assert!(stand_in.process(1).ended.load(Ordering::SeqCst));
    let refused = Arc::clone(&quick)
        .send_session_message(SendSessionMessage {
            session_id: id,
            text: "more".into(),
            attachments: Vec::new(),
            mentions: Vec::new(),
            sketches: Vec::new(),
        })
        .await;
    assert!(refused.is_err());
    drop(rig);
}

/// `#2441`'s definition of done: a guarded read in `auto` is a card with the folder answers, and
/// Always allow on `Documents` lets the next read under it run with no card.
#[tokio::test]
async fn a_guarded_read_in_auto_is_a_card_and_always_allow_lets_the_next_one_run() {
    let rig = rig();
    let id = rig.start().await;
    let home = std::env::var("HOME").unwrap_or_default();
    let read = |path: &str| -> ipc::AskingToRun {
        let body = format!(r#"{{"tool_name":"Read","input":{{"file_path":"{path}"}}}}"#);
        ipc::decode("an ask", body.as_bytes()).expect("an ask")
    };
    let card = |path: &'static str| {
        let fleet = Arc::clone(&rig.fleet);
        let session = id.as_str().to_string();
        tokio::spawn(async move { fleet.session_permission(&session, read(path)).await })
    };
    let asked = || async {
        let seen = Mutex::new(None);
        eventually(|| async {
            let now = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session.hosted.unwrap().asked;
            let some = now.is_some();
            *seen.lock().unwrap() = now;
            some
        })
        .await;
        seen.into_inner().unwrap().unwrap()
    };
    let answer = |call: &str, answer: CallAnswer, folder: Option<String>| AnswerSessionAsk {
        session_id: id.clone(),
        call: call.to_string(),
        answer,
        note: None,
        answers: Vec::new(),
        folder,
        kind: None,
    };

    let waiting = card("~/Documents/notes-2441/x.md");
    let ask = asked().await;
    assert_eq!(
        ask.offers,
        vec![
            CallAnswer::AllowOnce,
            CallAnswer::Refuse,
            CallAnswer::AlwaysAllow,
            CallAnswer::AllowForSession,
            CallAnswer::AlwaysBlock,
        ]
    );
    assert_eq!(ask.reaches, Some(format!("{home}/Documents/notes-2441/x.md")));
    // An "always" answer names a folder that holds the path, or it is refused and the card stays.
    for folder in [None, Some(format!("{home}/Desktop"))] {
        let refused = rig.fleet.answer_session_ask(answer(&ask.call, CallAnswer::AlwaysAllow, folder)).await;
        assert!(matches!(refused, Err(api::Refusal::Unacceptable(_))), "{refused:?}");
    }
    rig.fleet
        .answer_session_ask(answer(&ask.call, CallAnswer::AlwaysAllow, Some(format!("{home}/Documents"))))
        .await
        .unwrap();
    assert!(matches!(waiting.await.unwrap().unwrap(), ipc::RunOrNot::Allow { .. }));
    assert!(rig.rows(&id).await.iter().any(|row| matches!(row, SessionRow::Ask { state: SessionAskState::AlwaysAllowed, .. })));
    assert_eq!(rig.fleet.reach_folders().allow, vec![format!("{home}/Documents")]);

    let next = tokio::time::timeout(Duration::from_secs(5), rig.fleet.session_permission(id.as_str(), read("~/Documents/other.md")))
        .await
        .expect("no card is drawn")
        .unwrap();
    assert!(matches!(next, ipc::RunOrNot::Allow { .. }));

    // Always block refuses this one and the next, with no card.
    let waiting = card("~/Desktop/a.md");
    let ask = asked().await;
    rig.fleet
        .answer_session_ask(answer(&ask.call, CallAnswer::AlwaysBlock, Some(format!("{home}/Desktop"))))
        .await
        .unwrap();
    assert!(matches!(waiting.await.unwrap().unwrap(), ipc::RunOrNot::Deny { .. }));
    let next = tokio::time::timeout(Duration::from_secs(5), rig.fleet.session_permission(id.as_str(), read("~/Desktop/b.md")))
        .await
        .expect("no card is drawn")
        .unwrap();
    assert!(matches!(next, ipc::RunOrNot::Deny { message } if message.contains("blocked")));
}

/// A Bash call past the slots names its kind on the card, which offers to allow calls like it for
/// the job; a Read names none and does not.
#[tokio::test]
async fn a_bash_reach_card_names_its_kind_and_offers_to_allow_calls_like_it() {
    let rig = rig();
    let id = rig.start().await;
    let _waiting = bash_call(&rig, &id, "node drive.mjs --out ~/Desktop/shot.png");
    let ask = asked_on(&rig, &id).await;
    assert_eq!(ask.kind, kind_named("node", Some("drive.mjs")));
    assert_eq!(
        ask.offers,
        vec![
            CallAnswer::AllowOnce,
            CallAnswer::Refuse,
            CallAnswer::AlwaysAllow,
            CallAnswer::AllowForSession,
            CallAnswer::AllowLikeThisForSession,
            CallAnswer::AlwaysBlock,
        ]
    );
}

/// "Allow calls like this" takes the card's own kind or its program alone, and a folder only where
/// it holds the path; anything else is refused and the card stays.
#[tokio::test]
async fn a_like_this_answer_takes_the_cards_kind_or_its_program_and_a_folder_above() {
    let rig = rig();
    let id = rig.start().await;
    let home = std::env::var("HOME").unwrap_or_default();
    let shot = "node drive.mjs --out ~/Desktop/shot.png";

    let waiting = bash_call(&rig, &id, shot);
    let ask = asked_on(&rig, &id).await;
    for (kind, folder) in [
        (kind_named("node", Some("cleanup.mjs")), None),
        (kind_named("python3", Some("drive.mjs")), None),
        (kind_named("python3", None), None),
        (None, None),
        (kind_named("node", Some("drive.mjs")), Some(format!("{home}/code"))),
    ] {
        let refused = rig.fleet.answer_session_ask(like_this(&id, &ask.call, kind.clone(), folder.clone())).await;
        assert!(matches!(refused, Err(api::Refusal::Unacceptable(_))), "{kind:?} {folder:?}: {refused:?}");
    }
    let program = like_this(&id, &ask.call, kind_named("node", None), Some(format!("{home}/Desktop")));
    rig.fleet.answer_session_ask(program).await.unwrap();
    assert!(matches!(waiting.await.unwrap().unwrap(), ipc::RunOrNot::Allow { .. }));

    let id = rig.start().await;
    let waiting = bash_call(&rig, &id, shot);
    let ask = asked_on(&rig, &id).await;
    rig.fleet.answer_session_ask(like_this(&id, &ask.call, ask.kind.clone(), None)).await.unwrap();
    assert!(matches!(waiting.await.unwrap().unwrap(), ipc::RunOrNot::Allow { .. }));
}

/// One Bash line put to `id`'s guard, waiting on whatever it decides.
fn bash_call(rig: &Rig, id: &SessionId, line: &str) -> tokio::task::JoinHandle<Result<ipc::RunOrNot, api::Refusal>> {
    let body = format!(r#"{{"tool_name":"Bash","input":{{"command":"{line}"}}}}"#);
    let asking: ipc::AskingToRun = ipc::decode("an ask", body.as_bytes()).expect("an ask");
    let (fleet, session) = (Arc::clone(&rig.fleet), id.as_str().to_string());
    tokio::spawn(async move { fleet.session_permission(&session, asking).await })
}

fn like_this(id: &SessionId, call: &str, kind: Option<ipc::CallKind>, folder: Option<String>) -> AnswerSessionAsk {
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

fn kind_named(program: &str, script: Option<&str>) -> Option<ipc::CallKind> {
    Some(ipc::CallKind { program: program.into(), script: script.map(str::to_string) })
}

/// The ask a session is waiting on, once it is.
async fn asked_on(rig: &Rig, id: &SessionId) -> ipc::CallInFlight {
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

/// `armada job` runs with no card, and the same line with a second command after it is still put
/// to the person: the shortcut is for the one command and nothing the shell would do besides.
#[tokio::test]
async fn armada_job_runs_without_a_card_and_a_second_command_after_it_still_asks() {
    let rig = rig();
    let id = rig.start().await;

    let alone = bash_call(&rig, &id, "armada job show_file path=~/Desktop/a.md");
    let allowed = tokio::time::timeout(Duration::from_secs(5), alone).await.expect("no card held it").unwrap();
    assert!(matches!(allowed.unwrap(), ipc::RunOrNot::Allow { .. }));
    let held = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session.hosted.unwrap().asked;
    assert!(held.is_none(), "nothing was put to the person: {held:?}");

    let _chained = bash_call(&rig, &id, "armada job status; cp a ~/Desktop/b");
    let card = asked_on(&rig, &id).await;
    assert!(card.detail.contains("cp a"), "the whole line is what is asked about: {card:?}");
}

/// A write through `$HOME/x:$PATH` names `$HOME/x`, so its card offers the folder answers and not
/// only Allow once.
#[tokio::test]
async fn a_write_through_a_search_path_offers_the_folder_answers() {
    let rig = rig();
    let id = rig.start().await;
    let home = std::env::var("HOME").unwrap_or_default();
    let body = r#"{"tool_name":"Bash","input":{"command":"cp shim \"$HOME/.rbenv/shims:$PATH\""}}"#;
    let line: ipc::AskingToRun = ipc::decode("an ask", body.as_bytes()).expect("an ask");
    let fleet = Arc::clone(&rig.fleet);
    let session = id.as_str().to_string();
    let _waiting = tokio::spawn(async move { fleet.session_permission(&session, line).await });
    let seen = Mutex::new(None);
    eventually(|| async {
        let now = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session.hosted.unwrap().asked;
        let some = now.is_some();
        *seen.lock().unwrap() = now;
        some
    })
    .await;
    let ask = seen.into_inner().unwrap().unwrap();
    assert_eq!(ask.reaches, Some(format!("{home}/.rbenv/shims")));
    assert!(ask.offers.contains(&CallAnswer::AlwaysAllow), "{:?}", ask.offers);
    assert!(ask.offers.contains(&CallAnswer::AllowForSession), "{:?}", ask.offers);
}

/// A card says whether the call reads or writes, and "Always allow for this session" lets this
/// session's next call under the folder run while nothing is written and another session still asks.
#[tokio::test]
async fn allow_for_the_session_lets_its_next_call_run_and_is_gone_when_it_closes() {
    let rig = rig();
    let id = rig.start().await;
    let other = rig.start().await;
    let home = std::env::var("HOME").unwrap_or_default();
    let read = |path: &str| -> ipc::AskingToRun {
        let body = format!(r#"{{"tool_name":"Read","input":{{"file_path":"{path}"}}}}"#);
        ipc::decode("an ask", body.as_bytes()).expect("an ask")
    };
    let card = |session: &SessionId, path: &'static str| {
        let fleet = Arc::clone(&rig.fleet);
        let session = session.as_str().to_string();
        tokio::spawn(async move { fleet.session_permission(&session, read(path)).await })
    };
    let asked = |session: &SessionId| {
        let (fleet, session) = (Arc::clone(&rig.fleet), session.clone());
        async move {
            let seen = Mutex::new(None);
            eventually(|| async {
                let now = Arc::clone(&fleet).get_session(session.clone()).await.unwrap().session.hosted.unwrap().asked;
                let some = now.is_some();
                *seen.lock().unwrap() = now;
                some
            })
            .await;
            seen.into_inner().unwrap().unwrap()
        }
    };
    let answer = |session: &SessionId, call: &str, answer: CallAnswer, folder: Option<String>| AnswerSessionAsk {
        session_id: session.clone(),
        call: call.to_string(),
        answer,
        note: None,
        answers: Vec::new(),
        folder,
        kind: None,
    };

    let waiting = card(&id, "~/Music/a-2441.mp3");
    let ask = asked(&id).await;
    assert_eq!(ask.reaches_to, Some(ipc::ReachesTo::Read));
    assert!(ask.offers.contains(&CallAnswer::AllowForSession), "{:?}", ask.offers);
    rig.fleet
        .answer_session_ask(answer(&id, &ask.call, CallAnswer::AllowForSession, Some(format!("{home}/Music"))))
        .await
        .unwrap();
    assert!(matches!(waiting.await.unwrap().unwrap(), ipc::RunOrNot::Allow { .. }));
    assert!(rig.rows(&id).await.iter().any(|row| matches!(row, SessionRow::Ask { state: SessionAskState::AllowedForSession, .. })));
    assert!(rig.fleet.reach_folders().allow.is_empty(), "nothing is written to the folder list");

    let next = tokio::time::timeout(Duration::from_secs(5), rig.fleet.session_permission(id.as_str(), read("~/Music/b.mp3")))
        .await
        .expect("no card is drawn")
        .unwrap();
    assert!(matches!(next, ipc::RunOrNot::Allow { .. }));

    // Another session is still asked.
    let theirs = card(&other, "~/Music/b.mp3");
    let ask = asked(&other).await;
    rig.fleet.answer_session_ask(answer(&other, &ask.call, CallAnswer::Refuse, None)).await.unwrap();
    assert!(matches!(theirs.await.unwrap().unwrap(), ipc::RunOrNot::Deny { .. }));

    Arc::clone(&rig.fleet).close_session(CloseSession { session_id: id.clone() }).await.unwrap();
    assert!(rig.fleet.hosts().of(id.as_str()).state().allowed_folders.is_empty());
}

/// "Allow calls like this" lets this session's next call of that kind run, at the width the
/// owner chose, and is gone when the session closes.
#[tokio::test]
async fn allow_calls_like_this_lets_its_kind_run_and_is_gone_when_it_closes() {
    let rig = rig();
    let home = std::env::var("HOME").unwrap_or_default();
    let runs = |id: &SessionId, line: &str| {
        let waiting = bash_call(&rig, id, line);
        async move {
            let ran = tokio::time::timeout(Duration::from_secs(5), waiting).await.expect("no card is drawn");
            matches!(ran.unwrap().unwrap(), ipc::RunOrNot::Allow { .. })
        }
    };
    let id = rig.start().await;

    let waiting = bash_call(&rig, &id, "node drive.mjs --out ~/Desktop/shot.png");
    let ask = asked_on(&rig, &id).await;
    rig.fleet.answer_session_ask(like_this(&id, &ask.call, ask.kind.clone(), None)).await.unwrap();
    assert!(matches!(waiting.await.unwrap().unwrap(), ipc::RunOrNot::Allow { .. }));
    assert!(rig.rows(&id).await.iter().any(|row| matches!(row, SessionRow::Ask { state: SessionAskState::AllowedForSession, .. })));
    assert!(runs(&id, "node drive.mjs --browser ~/Library/x").await);

    // Another script still asks; the program alone lets both run.
    let waiting = bash_call(&rig, &id, "node cleanup.mjs ~/code/other-repo");
    let ask = asked_on(&rig, &id).await;
    assert_eq!(ask.kind, kind_named("node", Some("cleanup.mjs")));
    rig.fleet.answer_session_ask(like_this(&id, &ask.call, kind_named("node", None), None)).await.unwrap();
    assert!(matches!(waiting.await.unwrap().unwrap(), ipc::RunOrNot::Allow { .. }));
    assert!(runs(&id, "node cleanup.mjs ~/code/other-repo").await);
    assert!(runs(&id, "node drive.mjs ~/Library/y").await);

    // Narrowed to a folder, the same script elsewhere still asks.
    let narrow = rig.start().await;
    let waiting = bash_call(&rig, &narrow, "node drive.mjs --out ~/Desktop/shot.png");
    let ask = asked_on(&rig, &narrow).await;
    let desktop = like_this(&narrow, &ask.call, ask.kind.clone(), Some(format!("{home}/Desktop")));
    rig.fleet.answer_session_ask(desktop).await.unwrap();
    assert!(matches!(waiting.await.unwrap().unwrap(), ipc::RunOrNot::Allow { .. }));
    assert!(runs(&narrow, "node drive.mjs --out ~/Desktop/next.png").await);
    let elsewhere = bash_call(&rig, &narrow, "node drive.mjs --out ~/code/shot.png");
    let ask = asked_on(&rig, &narrow).await;
    assert_eq!(ask.reaches, Some(format!("{home}/code/shot.png")));
    rig.fleet.answer_session_ask(AnswerSessionAsk { answer: CallAnswer::Refuse, ..like_this(&narrow, &ask.call, None, None) }).await.unwrap();
    assert!(matches!(elsewhere.await.unwrap().unwrap(), ipc::RunOrNot::Deny { .. }));

    Arc::clone(&rig.fleet).close_session(CloseSession { session_id: id.clone() }).await.unwrap();
    assert!(rig.fleet.hosts().of(id.as_str()).state().allowed_kinds.is_empty());
    let _again = bash_call(&rig, &id, "node drive.mjs --out ~/Desktop/shot.png");
    assert_eq!(asked_on(&rig, &id).await.kind, kind_named("node", Some("drive.mjs")));
}

/// A reach that names only the root offers no "always": no folder holds it that Fleet would take,
/// so every Always press on it was refused (16 Oct 2026, `find / -name …`).
#[tokio::test]
async fn a_reach_into_the_root_is_asked_once_only() {
    let rig = rig();
    let id = rig.start().await;
    let body = r#"{"tool_name":"Bash","input":{"command":"find / -name x-2441.json"}}"#;
    let asking: ipc::AskingToRun = ipc::decode("an ask", body.as_bytes()).expect("an ask");
    let fleet = Arc::clone(&rig.fleet);
    let session = id.as_str().to_string();
    let waiting = tokio::spawn(async move { fleet.session_permission(&session, asking).await });
    let seen = Mutex::new(None);
    eventually(|| async {
        let now = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session.hosted.unwrap().asked;
        let some = now.is_some();
        *seen.lock().unwrap() = now;
        some
    })
    .await;
    let ask = seen.into_inner().unwrap().unwrap();
    assert_eq!(ask.reaches.as_deref(), Some("/"));
    assert_eq!(ask.offers, vec![CallAnswer::AllowOnce, CallAnswer::Refuse]);
    rig.fleet
        .answer_session_ask(AnswerSessionAsk {
            session_id: id.clone(),
            call: ask.call.clone(),
            answer: CallAnswer::Refuse,
            note: None,
            answers: Vec::new(),
            folder: None,
            kind: None,
        })
        .await
        .unwrap();
    assert!(matches!(waiting.await.unwrap().unwrap(), ipc::RunOrNot::Deny { .. }));
}

#[tokio::test]
async fn an_ask_is_on_the_threads_own_row_and_the_answer_goes_back_in_the_call() {
    let rig = rig();
    let id = rig.start().await;
    let asking = |command: &str| -> ipc::AskingToRun {
        let body = format!(r#"{{"tool_name":"Bash","input":{{"command":"{command}"}}}}"#);
        ipc::decode("an ask", body.as_bytes()).expect("an ask")
    };

    // Auto runs what is none of the three classes, unasked.
    let ran = rig
        .fleet
        .session_permission(id.as_str(), asking("ls -la"))
        .await
        .unwrap();
    assert!(matches!(ran, ipc::RunOrNot::Allow { .. }));

    // Auto never waits on the person: what it may not do is refused, with the reason.
    let refused = rig
        .fleet
        .session_permission(id.as_str(), asking("rm -rf build"))
        .await
        .unwrap();
    assert!(matches!(refused, ipc::RunOrNot::Deny { .. }));

    // In `ask` mode a call waits on the person.
    rig.fleet
        .tune_session(TuneSession {
            session_id: id.clone(),
            model: None,
            effort: None,
            mode: SessionMode::Ask,
        })
        .await
        .unwrap();
    let fleet = Arc::clone(&rig.fleet);
    let session = id.as_str().to_string();
    let waiting = tokio::spawn(async move {
        fleet
            .session_permission(&session, asking("rm -rf build"))
            .await
    });
    let call = Mutex::new(String::new());
    eventually(|| async {
        let asked = Arc::clone(&rig.fleet)
            .get_session(id.clone())
            .await
            .unwrap()
            .session
            .hosted
            .unwrap()
            .asked;
        match asked {
            Some(asked) => {
                *call.lock().unwrap() = asked.call;
                true
            }
            None => false,
        }
    })
    .await;
    assert!(matches!(
        &rig.rows(&id).await[..],
        [SessionRow::Ask {
            state: SessionAskState::Waiting,
            ..
        }]
    ));
    rig.fleet
        .answer_session_ask(AnswerSessionAsk {
            session_id: id.clone(),
            call: call.into_inner().unwrap(),
            answer: CallAnswer::Refuse,
            note: Some("not that".into()),
            answers: Vec::new(),
            folder: None,
            kind: None,
        })
        .await
        .unwrap();
    let decided = waiting.await.unwrap().unwrap();
    assert!(matches!(decided, ipc::RunOrNot::Deny { message } if message.contains("not that")));
    assert!(matches!(
        &rig.rows(&id).await[..],
        [SessionRow::Ask {
            state: SessionAskState::Refused,
            ..
        }]
    ));
}

#[tokio::test]
async fn a_call_on_a_hosted_sessions_connection_is_its_own_ask_and_its_door_offers_the_permission_tool(
) {
    use api::{Admitting, Conversations};

    let rig = rig();
    let id = rig.start().await;
    let peer: std::net::SocketAddr = "127.0.0.1:50999".parse().unwrap();
    let caller = api::Caller::at(peer);
    assert!(
        rig.fleet.words_reach_at(caller).await.is_none(),
        "no process, no session"
    );

    rig.send(&id, "hello").await;
    let reach = rig
        .fleet
        .words_reach_at(caller)
        .await
        .expect("a hosted session's connection");
    assert!(reach.is_a_hosted_session());
    assert!(reach.may("ask_the_person"));
    assert!(reach.may("list_sessions") && reach.may("who_owns"));
    assert!(
        !reach.may("change_slot_pool"),
        "a Job on your words' acts are not offered to it"
    );

    let asking: ipc::AskingToRun = ipc::decode(
        "an ask",
        br#"{"tool_name":"Bash","input":{"command":"ls"}}"#,
    )
    .unwrap();
    let decided = Arc::clone(&rig.fleet)
        .ask_the_person_at(asking, None, caller)
        .await
        .unwrap();
    assert!(matches!(decided, ipc::RunOrNot::Allow { .. }));
}

#[tokio::test]
async fn opening_pages_in_the_browser_shows_each_in_the_window_and_is_denied() {
    let rig = rig();
    let id = rig.start().await;
    let body = r#"{"tool_name":"Bash","input":{"command":"open \"http://localhost:5191/?walk=a\"; open \"http://localhost:5191/?walk=b\""}}"#;
    let asking: ipc::AskingToRun = ipc::decode("an ask", body.as_bytes()).expect("an ask");
    let ran = rig
        .fleet
        .session_permission(id.as_str(), asking)
        .await
        .unwrap();
    match ran {
        ipc::RunOrNot::Deny { message } => assert!(message.contains("show_window"), "{message}"),
        other => panic!("{other:?}"),
    }
    let shown = Arc::clone(&rig.fleet)
        .get_session(id.clone())
        .await
        .unwrap()
        .session
        .attachments
        .iter()
        .filter(|one| one.kind == "artifact" && one.target.contains("walk="))
        .count();
    assert_eq!(shown, 2);
}

/// A process that ended before its first turn left no conversation, so the next message starts a
/// fresh one under the same id rather than `--resume`, which the agent CLI refuses with "No
/// conversation found" (s-c271bfe5 never ran, 8 Oct 2026).
#[tokio::test]
async fn a_session_whose_first_process_ended_before_a_turn_starts_fresh() {
    let rig = rig();
    let id = rig.start().await;
    rig.send(&id, "first").await;
    eventually(|| async { rig.stand_in.starts().len() == 1 }).await;
    // The process goes before it said anything; the message it never took starts another.
    rig.stand_in.hears(0, Heard::Gone);
    eventually(|| async { rig.stand_in.starts().len() == 2 }).await;
    assert!(!rig.stand_in.starts()[1].resuming, "nothing to resume");
}

/// Fleet's notices told while a write is held, before the turn that held it ends, are not lost with
/// the process the move ends: the moved one is sent them after it is told where it is.
#[tokio::test]
async fn fleets_notices_told_while_a_write_is_held_reach_the_session_after_it_moves() {
    let rig = rig();
    let id = rig.start().await;
    rig.send(&id, "change a file").await;
    rig.stand_in.init(0);
    let path = format!("{}/src/lib.rs", rig.root);
    assert!(denied(&rig.gate(&id, "Edit", &format!(r#"{{"file_path":"{path}"}}"#)).await), "the write is held");

    Arc::clone(&rig.fleet).told_by_fleet(id.as_str(), "The owner approved plan v1.", ipc::Notice::PlanApproved).await.expect("told");
    Arc::clone(&rig.fleet).told_by_fleet(id.as_str(), "You are on the Implement step.", ipc::Notice::RailStep).await.expect("told");
    rig.stand_in.finishes(0, "I will stop here");

    eventually(|| async { rig.stand_in.starts().len() == 2 }).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let sent = rig.stand_in.process(1).sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 3, "the arrival and both notices: {sent:?}");
    assert!(sent[0].contains("You are now in"), "told where it is first: {sent:?}");
    assert!(sent[1].contains("The owner approved plan v1."), "{sent:?}");
    assert!(sent[2].contains("You are on the Implement step."), "{sent:?}");
}

/// A sketch the composer sent goes up as a picture and as a chip: the person's row keeps the chip,
/// so it outlives the window that drew it.
#[tokio::test]
async fn a_sent_sketch_is_kept_on_the_message_row() {
    let rig = rig();
    let id = rig.start().await;
    Arc::clone(&rig.fleet)
        .send_session_message(SendSessionMessage {
            session_id: id.clone(),
            text: "like this".into(),
            attachments: vec![ipc::SessionUpload { name: "sketch.png".into(), media_type: "image/png".into(), data: "aGVsbG8=".into() }],
            mentions: Vec::new(),
            sketches: vec![ipc::SentSketch { id: "sk-1".into(), title: "Header".into() }],
        })
        .await
        .expect("taken");

    let kept = rig.rows(&id).await.into_iter().find_map(|row| match row {
        SessionRow::Message { from: SessionVoice::You, sketches, files, .. } => Some((sketches, files.len())),
        _ => None,
    });
    assert_eq!(kept, Some((vec![ipc::SentSketch { id: "sk-1".into(), title: "Header".into() }], 1)), "the chip and the picture are on his row");
}
