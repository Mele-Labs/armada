//! The claim, written before the code: **a Session's agent starts or forks a Session, and it waits
//! for the owner.** The new Session is listed at once with no process, held on its start card; the
//! agent's first message is the card's, off the thread, and reads as a waiting item of its own; Start
//! sends it, his edit of it where he made one, and settles the item; and the caller is placed by its
//! connection, never named. `docs/concepts/session.md`, *A Session an agent
//! started*. The stand-in process is `session_host`'s.

use std::sync::Arc;
use std::time::Duration;

use api::{HostedSessions, Refusal, Sessions};
use ipc::{
    CloseSession, ForkThisSession, HandToSession, LinkedEvent, ManifestId, PlanGroupInput, PlanTaskInput, RecordPlan,
    RenameSession, SendSessionMessage, SessionFact, SessionHeld, SessionId, SessionRecord, SessionReport, SessionRow, SessionState,
    SessionVoice, SetWaitingFor, StartAnotherSession, StartSession, WaitingActKind, WaitingInput, WaitingSource,
};
use testkit::{FakeJudge, FakeWorkProduct};

use fleet::daemon::Fleet;
use crate::peer::Placing;
use crate::session_host::{eventually, Shared, StandIn};
use fleet::test_support::tmp::TempDir;

pub type Hosted = Fleet;

pub const FIRST: &str = "Read crates/reader and say why it drops lines.";

pub struct Rig {
    pub fleet: Arc<Hosted>,
    pub stand_in: Arc<StandIn>,
    pub manifest: ManifestId,
    pub home: TempDir,
}

pub fn rig(peers: Option<Arc<Placing>>) -> Rig {
    rigged(peers, None, None)
}

/// A rig whose proposer is `judge`, which the test keeps to count the calls it was put.
pub fn rig_reading(judge: &Arc<FakeJudge>) -> Rig {
    rigged(None, Some(Arc::clone(judge)), None)
}

/// A rig with the `rail` workflow and the rail watching. The proposer reads the first brief (the agent's
/// own) as no workflow and every later one as `rail`, as a Job an agent starts is read from its brief.
pub fn rig_on_the_rail() -> Rig {
    rig_ruled(crate::session_rail::workflow(), "rail")
}

pub fn rig_ruled(workflow: config::ResolvedWorkflow, id: &str) -> Rig {
    let judge = Arc::new(FakeJudge::answering_in_turn(&[
        "workflow: none\ntitle: The agent",
        &format!("workflow: {id}\ntitle: Why the reader drops lines"),
    ]));
    let rig = rigged(None, Some(judge), Some(workflow));
    fleet::timeline::keep_timeline(Arc::clone(&rig.fleet));
    fleet::rail_following::keep_the_rail(Arc::clone(&rig.fleet));
    rig
}

pub fn rigged(peers: Option<Arc<Placing>>, judge: Option<Arc<FakeJudge>>, workflow: Option<config::ResolvedWorkflow>) -> Rig {
    rigged_fitted(peers, judge, workflow, |_| {})
}

/// [`rigged`] over fittings the test changes last, as a backlog of its own.
pub fn rigged_fitted(
    peers: Option<Arc<Placing>>,
    judge: Option<Arc<FakeJudge>>,
    workflow: Option<config::ResolvedWorkflow>,
    fit: impl FnOnce(&mut fleet::daemon::Fittings),
) -> Rig {
    let home = TempDir::new();
    crate::daemon::agents_ask(&home);
    let stand_in = Arc::new(StandIn::default());
    let mut fittings = crate::daemon::fittings(&home, FakeWorkProduct::changed(&[]));
    if let Some(peers) = peers {
        fittings.peers = peers;
    }
    if let Some(judge) = judge {
        fittings.judge = judge;
    }
    if let Some(workflow) = workflow {
        fittings.starting().workflows = crate::daemon::one(workflow);
    }
    fit(&mut fittings);
    let fleet = Fleet::assembled(fittings)
        .hosting_sessions_on(Arc::new(Shared(Arc::clone(&stand_in))), Duration::from_secs(600));
    let manifest = ManifestId::carried(fleet.repositories().first().expect("a served repository").manifest().id().as_str());
    Rig { fleet: Arc::new(fleet), stand_in, manifest, home }
}

pub fn caller() -> Option<api::Caller> {
    Some(api::Caller::at("127.0.0.1:50999".parse().unwrap()))
}

pub fn begins(rig: &Rig, title: &str, message: &str) -> StartAnotherSession {
    StartAnotherSession { manifest_id: Some(rig.manifest.clone()), title: title.into(), message: message.into(), group: None, after: None, also_after: Vec::new(), kind: None, yields: false }
}

/// A transcript line the agent CLI wrote: `kind` is `user` or `assistant`.
pub fn line(kind: &str, uuid: &str, text: &str) -> String {
    let origin = if kind == "user" { r#""origin":{"kind":"human"},"# } else { "" };
    format!(
        r#"{{"type":"{kind}","uuid":"{uuid}","timestamp":"2026-10-12T08:48:10.000Z",{origin}"message":{{"role":"x","content":[{{"type":"text","text":"{text}"}}]}}}}"#
    )
}

impl Rig {
    /// Kit's `agent_starts` from now on.
    pub fn agents_start(&self, word: &str) {
        let text = format!("version: 1\nvalues:\n  agent_starts: {word}\n");
        std::fs::write(self.home.path().join("kit/values.yml"), text).expect("Kit's values");
    }

    /// Kit's `values.yml` as `text` says from now on.
    pub fn kit_says(&self, text: &str) {
        std::fs::write(self.home.path().join("kit/values.yml"), text).expect("Kit's values");
    }

    pub async fn record(&self, id: &SessionId) -> SessionRecord {
        Arc::clone(&self.fleet).get_session(id.clone()).await.expect("read").session
    }

    pub async fn rows(&self, id: &SessionId) -> Vec<SessionRow> {
        Arc::clone(&self.fleet).get_session(id.clone()).await.expect("read").rows
    }

    /// Send `text` and wait out the reading it begins, if it is the first message of a Session not yet read.
    pub async fn send(&self, id: &SessionId, text: &str) {
        let runtime = self.fleet.hosts().of(id.as_str());
        let fresh = !runtime.state().proposal.asked;
        self.send_unsettled(id, text).await;
        if fresh {
            eventually(|| async { !runtime.state().proposal.holds_back() }).await;
        }
    }

    /// Start pressed on a held Job, with the box as he left it where `message` says.
    pub async fn begin(&self, id: &SessionId, message: Option<&str>) -> SessionRecord {
        let begin = ipc::BeginSession {
            session_id: id.clone(),
            delivery: Some(ipc::DeliveryChoice::OpenPr),
            message: message.map(str::to_string),
        };
        Arc::clone(&self.fleet).begin_session(begin).await.expect("begun")
    }

    /// The first message the held Job's card shows, if it is held.
    pub async fn card_message(&self, id: &SessionId) -> Option<String> {
        self.record(id).await.hosted.and_then(|hosted| hosted.start).and_then(|start| start.message)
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

    /// A hosted session with its process up: the agent that makes the calls.
    pub async fn an_agent(&self) -> SessionId {
        let id = self
            .fleet
            .start_session(StartSession {
                project: None,
                manifest_id: self.manifest.clone(),
                title: Some("The agent".into()),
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
            .id;
        self.send(&id, "go on").await;
        self.stand_in.init(0);
        id
    }

    pub async fn listed(&self) -> Vec<SessionRecord> {
        Arc::clone(&self.fleet).list_sessions(None, None, None).await.expect("listed").sessions
    }

    /// The ids of the agent's messages in the session's thread, once there are `count`.
    pub async fn agent_rows(&self, id: &SessionId, count: usize) -> Vec<String> {
        for _ in 0..500 {
            let ids: Vec<String> = self
                .rows(id)
                .await
                .iter()
                .filter_map(|row| match row {
                    SessionRow::Message { id, from: SessionVoice::Agent, .. } => Some(id.clone()),
                    _ => None,
                })
                .collect();
            if ids.len() == count {
                return ids;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("the agent's {count} messages did not reach the thread within five seconds");
    }

    /// The transcript the CLI keeps for session `id`, from these lines.
    pub fn transcript(&self, id: &SessionId, lines: &[String]) {
        let dir = self.home.path().join(adapters::SESSIONS).join("-somewhere");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{}.jsonl", id.as_str())), lines.join("\n") + "\n").unwrap();
    }

    /// An agent with two turns of its own said and written, ready to be forked.
    pub async fn an_agent_that_has_spoken(&self) -> (SessionId, Vec<String>) {
        let id = self.an_agent().await;
        self.stand_in.finishes(0, "Looking now.");
        self.send(&id, "and then").await;
        self.stand_in.finishes(0, "Fixed.");
        let agent = self.agent_rows(&id, 2).await;
        self.transcript(
            &id,
            &[
                line("user", "u0", "go on"),
                line("assistant", "a1", "Looking now."),
                line("user", "u1", "and then"),
                line("assistant", "a2", "Fixed."),
            ],
        );
        (id, agent)
    }
}

pub fn kind<'a>(record: &'a SessionRecord, kind: &str) -> Option<&'a ipc::Attachment> {
    record.attachments.iter().find(|one| one.kind == kind)
}

pub fn code(refused: Result<SessionHeld, Refusal>) -> String {
    format!("{:?}", refused.expect_err("refused"))
}

// ---- Linked Sessions: a group of the plan handed to a Session the caller follows ----------------------

pub fn two_groups(agent: &SessionId) -> RecordPlan {
    let group = |title: &str, tasks: &[&str]| PlanGroupInput {
        sketches: Vec::new(),
        id: None,
        title: title.into(),
        agent: "rust-engineer".into(),
        paths: vec!["crates/store".into()],
        issue: None,
        gives: None,
        look: None,
        preview: false,
        lands_in: None,
        own_job: false,
        gate: Default::default(),
        tasks: tasks.iter().map(|one| PlanTaskInput { id: None, title: (*one).into() }).collect(),
    };
    RecordPlan {
        headline: None,
        you_see: None,
        sketches: Vec::new(),
        summary: "You get a plan.".into(),
        groups: vec![
            group("Name the migrations", &["Give each migration a name", "Record the name with the version"]),
            group("Apply them in order", &["Sort by name before applying"]),
        ],
        sketch: None,
        walk: None,
        ask_again: false,
        session_id: Some(agent.clone()),
    }
}

pub fn handing(rig: &Rig, group: &str) -> StartAnotherSession {
    StartAnotherSession { group: Some(group.into()), ..begins(rig, "Ignored", "Mind the order.") }
}

impl Rig {
    /// An agent whose plan holds two groups, with the Fleet telling parents about the Sessions they follow.
    pub async fn a_parent_with_a_plan(&self) -> SessionId {
        fleet::linked_following::keep_the_linked(Arc::clone(&self.fleet));
        let agent = self.an_agent().await;
        self.fleet.record_plan(None, two_groups(&agent), false).await.expect("recorded");
        agent
    }

    /// The `linked` rows of the thread, once there are `count`.
    pub async fn linked_rows(&self, id: &SessionId, count: usize) -> Vec<(String, LinkedEvent)> {
        for _ in 0..500 {
            let rows: Vec<(String, LinkedEvent)> = self
                .rows(id)
                .await
                .iter()
                .filter_map(|row| match row {
                    SessionRow::Linked { session, event, .. } => Some((session.id.as_str().to_string(), *event)),
                    _ => None,
                })
                .collect();
            if rows.len() >= count {
                return rows;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("the thread did not hold {count} linked rows within five seconds");
    }

    /// How many lines the process of the agent at index 0 was sent that contain `text`.
    pub fn told(&self, text: &str) -> usize {
        self.stand_in.process(0).sent.lock().unwrap().iter().filter(|line| line.contains(text)).count()
    }

    pub async fn report(&self, child: &SessionId, fact: SessionFact) {
        let harness = self.record(child).await.harness;
        self.fleet.report_session(SessionReport { harness, session_id: child.clone(), fact }).await.expect("reported");
    }
}

/// The parent's agent has been sent `text` `count` times.
pub async fn eventually_told(rig: &Rig, text: &str, count: usize) {
    for _ in 0..500 {
        if rig.told(text) >= count {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the parent's agent was not sent {text:?} {count} times within five seconds: {}", rig.told(text));
}

/// A `pr` row of `state` as the forge describes it, then settled spent, as the mod tells one.
pub async fn pull_spent(rig: &Rig, child: &SessionId, state: &str) {
    let detail = [("state".to_string(), state.to_string())].into();
    rig.report(child, SessionFact::Attached { attachment: ipc::AttachmentReport { kind: "pr".into(), target: "3042".into(), detail } }).await;
    rig.report(child, SessionFact::Settled { attachment: ipc::AttachmentNamed { kind: "pr".into(), target: "3042".into() }, state: ipc::AttachmentState::Spent }).await;
}

pub const READING: &str = "workflow: none\ntitle: Why the reader drops lines\nsettings: model=another-model, effort=high";

pub const UNTITLED: &str = "workflow: none\nsettings: model=another-model, effort=high";

/// A rig over `judge`, an agent already read, and the Job that agent started, titled "Check the reader".
pub async fn an_agent_started(judge: &Arc<FakeJudge>) -> (Rig, SessionId) {
    let rig = rig_reading(judge);
    let agent = rig.an_agent().await;
    eventually_read(&rig, &agent).await;
    let held = Arc::clone(&rig.fleet).start_another_session(caller(), begins(&rig, "Check the reader", FIRST)).await.expect("held");
    (rig, held.session_id)
}

/// The reading of `id` has landed, if one began.
pub async fn eventually_read(rig: &Rig, id: &SessionId) {
    for _ in 0..500 {
        if rig.record(id).await.proposal.is_none_or(|one| !one.reading) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the reading did not land within five seconds");
}

// ---- A Job on a workflow runs nothing, and is told nothing, until the person sends ----

impl Rig {
    /// The rail has entered a step on the timeline, and a moment more for anything it would send.
    pub async fn rail_has_acted(&self) {
        eventually(|| async {
            self.fleet.timeline().settled().await;
            self.fleet
                .fleet_timeline(ipc::TimelineAsk::default())
                .await
                .expect("a timeline")
                .events
                .iter()
                .any(|one| one.kind.as_wire() == "session.step")
        })
        .await;
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    /// The rail has had its look at a Job that has not run. **No step event comes for one**: its step begins
    /// with its first turn, so this settles the timeline and gives the rail a moment.
    pub async fn rail_has_looked(&self) {
        self.fleet.timeline().settled().await;
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    /// What was written to the process started `nth`, in the order it was.
    pub fn sent_to(&self, nth: usize) -> Vec<String> {
        self.stand_in.process(nth).sent.lock().unwrap().clone()
    }
}

pub const STEP_WORDS: &str = "Record the plan before editing.";

/// A Job an agent started on the `gate` workflow, whose first step asks how the work is delivered, begun
/// with the person's `message` and the landing `delivery`. Answers the sent turns once the rail has had its say.
pub async fn sent_on_a_step_that_asks_delivery(message: &str, delivery: ipc::DeliveryChoice) -> (Rig, SessionId, Vec<String>) {
    let rig = rig_ruled(crate::delivery_gate::workflow(), "gate");
    let agent = rig.an_agent().await;
    eventually_read(&rig, &agent).await;
    let held = Arc::clone(&rig.fleet).start_another_session(caller(), begins(&rig, "Check the reader", FIRST)).await.expect("held");
    eventually_read(&rig, &held.session_id).await;

    let begin = ipc::BeginSession { session_id: held.session_id.clone(), delivery: Some(delivery), message: Some(message.to_string()) };
    Arc::clone(&rig.fleet).begin_session(begin).await.expect("begun");
    eventually(|| async { rig.stand_in.starts().len() == 2 && !rig.sent_to(1).is_empty() }).await;
    rig.rail_has_acted().await;
    let sent = rig.sent_to(1);
    (rig, held.session_id, sent)
}

// ---- A start that names a story kind follows that kind's workflow, as the dispatch sheet's does ----

/// A repository holding `bug`, which the `bug` and `investigate` kinds start on, and `chore`, which no kind names, so
/// a proposer's reading and a kind's pick come out apart.
pub fn two_workflows(fittings: &mut fleet::daemon::Fittings) {
    let mut held = crate::daemon::one(crate::daemon::workflow_named("bug"));
    held.extend(crate::daemon::one(crate::daemon::workflow_named("chore")));
    fittings.starting().workflows = held;
}

/// A Job an agent started with `kind`, once its brief is read by a proposer that answers `reading` to every brief.
pub async fn started_as(reading: &str, kind: Option<&str>) -> (Rig, SessionRecord) {
    let rig = rigged_fitted(None, Some(Arc::new(FakeJudge::saying(reading))), None, two_workflows);
    let agent = rig.an_agent().await;
    eventually_read(&rig, &agent).await;
    let start = StartAnotherSession { kind: kind.map(str::to_string), ..begins(&rig, "Check the reader", FIRST) };
    let held = Arc::clone(&rig.fleet).start_another_session(caller(), start).await.expect("held");
    eventually_read(&rig, &held.session_id).await;
    let record = rig.record(&held.session_id).await;
    (rig, record)
}
