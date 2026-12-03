//! A shell block run from a Session's thread, through a real Fleet, a real shell and a real
//! pseudo-terminal.

use std::sync::Arc;
use std::time::Duration;

use api::{HostedSessions, ObservedSessionRun, SessionRunEnd, SessionRunEvent, Sessions};
use ipc::{
    SessionFact, SessionId, SessionReport, SetWaitingFor, StartSessionRun, TakeHeld, WaitingAct, WaitingActKind, WaitingInput, WriteSessionRun,
};
use testkit::FakeWorkProduct;

use fleet::daemon::Fleet;
use crate::daemon::a_fleet;
use crate::session_host::eventually;
use fleet::test_support::tmp::TempDir;

pub type Running = Fleet;

pub const ID: &str = "s1";

pub async fn a_session_in(fleet: &Running, dir: &str) -> SessionId {
    let id = SessionId::carried(ID);
    fleet
        .report_session(SessionReport {
            harness: "a_harness".into(),
            session_id: id.clone(),
            fact: SessionFact::Started {
                cwd: dir.into(),
                title: None,
                origin: ipc::SessionOrigin::Terminal,
                mod_version: None,
            },
        })
        .await
        .expect("kept");
    id
}

pub struct Rig {
    pub fleet: Arc<Running>,
    pub session: SessionId,
    pub dir: TempDir,
    pub home: TempDir,
}

pub async fn rig() -> Rig {
    let home = TempDir::new();
    let fleet = Arc::new(a_fleet(&home, FakeWorkProduct::changed(&[])));
    let dir = TempDir::new();
    let session = a_session_in(&fleet, &dir.path().to_string_lossy()).await;
    Rig { fleet, session, dir, home }
}

impl Rig {
    pub async fn runs(&self, command: &str) -> String {
        self.runs_at(command, None).await
    }

    pub async fn runs_at(&self, command: &str, size: Option<(u16, u16)>) -> String {
        Arc::clone(&self.fleet)
            .start_session_run(StartSessionRun {
                session_id: self.session.clone(),
                command: command.into(),
                cols: size.map(|(cols, _)| cols),
                rows: size.map(|(_, rows)| rows),
            })
            .await
            .expect("underway")
            .run_id
    }

    pub async fn observes(&self, run_id: &str) -> ObservedSessionRun {
        self.fleet.observe_session_run(run_id.into()).await.expect("held")
    }

    pub async fn types(&self, run_id: &str, data: &str) -> Result<(), api::Refusal> {
        self.fleet
            .write_session_run(WriteSessionRun { run_id: run_id.into(), data: data.into() })
            .await
            .map(|_| ())
    }

    /// Until the run has printed `needle`.
    pub async fn printed(&self, run_id: &str, needle: &str) {
        eventually(|| async { self.observes(run_id).await.history.contains(needle) }).await;
    }
}

/// Each message the run sent, as a socket would, and how it ended.
pub async fn chunks(observed: ObservedSessionRun) -> (Vec<String>, SessionRunEnd) {
    let mut seen = vec![observed.history];
    let mut live = match observed.live {
        Err(end) => return (seen, end),
        Ok(live) => live,
    };
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            // A reader that falls behind reads on, as the socket does with `missed`.
            match live.recv().await {
                Ok(SessionRunEvent::Output(more)) => seen.push(more),
                Ok(SessionRunEvent::Exited(end)) => return (seen, end),
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(closed) => panic!("the run ends with exited: {closed:?}"),
            }
        }
    })
    .await
    .expect("the run ended")
}

/// Everything the run printed and how it ended.
pub async fn whole(observed: ObservedSessionRun) -> (String, Option<i32>) {
    let (seen, end) = chunks(observed).await;
    (seen.concat(), end.code)
}

/// The mod of a terminal Session asking, as a task, so the test can start a run while it holds.
pub fn mod_holds(rig: &Rig) -> tokio::task::JoinHandle<Vec<String>> {
    let fleet = Arc::clone(&rig.fleet);
    tokio::spawn(async move {
        fleet
            .take_held_messages(TakeHeld { session_id: ID.into(), wait_ms: Some(20_000) })
            .await
            .unwrap()
            .messages
    })
}

pub async fn waits_to_run(rig: &Rig, command: &str) -> Vec<ipc::WaitingItem> {
    rig.fleet
        .waiting_for(
            None,
            SetWaitingFor {
                session_id: Some(rig.session.clone()),
                items: vec![WaitingInput {
                    approves: false,
                    id: "r1".into(),
                    text: "Run it".into(),
                    act: Some(WaitingAct { kind: WaitingActKind::Run, target: command.into(), on: None }),
                    options: Vec::new(),
                    steps: Vec::new(),
                    artifact: None,
                    read: None,
                    about_jobs: Vec::new(),
                    area: None,
                }],
            },
        )
        .await
        .expect("kept")
        .waiting_for
}

pub async fn waiting_now(rig: &Rig) -> Vec<ipc::WaitingItem> {
    let listed = rig.fleet.list_sessions(None, None, None).await.expect("listed");
    listed.sessions.into_iter().find(|one| one.id.as_str() == ID).expect("the session").waiting_for
}

pub fn terminal_run(command: &str, dir: &std::path::Path) -> ipc::StartTerminalRun {
    ipc::StartTerminalRun {
        command: command.into(),
        dir: dir.to_string_lossy().into_owned(),
        cols: None,
        rows: None,
    }
}
