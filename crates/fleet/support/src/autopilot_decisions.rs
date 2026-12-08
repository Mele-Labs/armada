//! The claim, written before the code: **while an Autopilot runs, a kind of decision the person
//! checked is answered for them, a kind they did not waits, and a destructive one always waits**,
//! whatever is checked. Every answer goes on record. The call is the fake and the process is the
//! stand-in: what runs is Fleet's sort, its reading of the answer, the Job's message and the store.

use std::collections::BTreeSet;
use std::sync::Arc;

use api::{Autopilots, HostedSessions, Sessions};
use ipc::{AutopilotDecision, AutopilotSettings, AutopilotWork, SessionRow, SessionVoice};
use store::KeptWaiting;
use testkit::FakeJudge;

use crate::planted::Held;
use crate::session_host::{eventually, rig_fitted, Rig};

pub const OLD: &str = "2000-01-01T00:00:00.000Z";
pub const EVERY_BOX: [AutopilotDecision; 10] = [
    AutopilotDecision::Recommended,
    AutopilotDecision::Open,
    AutopilotDecision::Plan,
    AutopilotDecision::Draft,
    AutopilotDecision::Walk,
    AutopilotDecision::Land,
    AutopilotDecision::Unsure,
    AutopilotDecision::Red,
    AutopilotDecision::Reads,
    AutopilotDecision::Writes,
];
pub const SURE_OF_THE_FIRST: &str = "choice: 1\nsure: yes\nbecause: it is the one the agent marked";

pub fn item(id: &str, text: &str, options: &[&str]) -> KeptWaiting {
    KeptWaiting {
        approves: false,
        item_id: id.into(),
        text: text.into(),
        since: OLD.into(),
        act: None,
        options: options.iter().map(|one| (*one).into()).collect(),
        pictures: String::new(),
        artifact: String::new(),
        act_on: String::new(),
        steps: Vec::new(),
        read: String::new(),
        about_jobs: Vec::new(),
        area: String::new(),
    }
}

/// A rig whose call answers `answer`, and the call itself, so a test can say what it was asked.
pub fn rig_calling(answer: &str) -> (Rig, Arc<FakeJudge>) {
    let (rig, judge, _) = rig_calling_late(answer);
    (rig, judge)
}

/// As [`rig_calling`], with the clock a test can move on, for an item that is stamped when it is
/// raised and so has not waited out the grace.
pub fn rig_calling_late(answer: &str) -> (Rig, Arc<FakeJudge>, Arc<Held>) {
    let judge = Arc::new(FakeJudge::saying(answer));
    let (held, clock) = (Arc::clone(&judge), Arc::new(Held::started()));
    let ticking = Arc::clone(&clock);
    let rig = rig_fitted(move |fittings| {
        fittings.judge = held;
        fittings.clock = ticking;
    });
    (rig, judge, clock)
}

pub async fn started(rig: &Rig, decisions: &[AutopilotDecision]) {
    let settings = AutopilotSettings {
        instruction: "Fix what is open".into(),
        at_once: 1,
        until: None,
        spend_cap_micros: None,
        session_cap: None,
        weekly_cap_percent: None,
        on_autopilot: AutopilotWork { backlog: false, running: true, reports: false },
        decisions: decisions.iter().copied().collect::<BTreeSet<_>>(),
        project: None,
    };
    rig.fleet.start_autopilot(rig.manifest.clone(), settings).await.expect("started");
}

pub async fn keep(rig: &Rig, id: &ipc::SessionId, items: &[KeptWaiting]) {
    rig.fleet.store().lock().await.replace_waiting_for(id.as_str(), items).unwrap();
}

pub async fn waiting(rig: &Rig, id: &ipc::SessionId) -> Vec<String> {
    let read = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap();
    read.session.waiting_for.into_iter().map(|one| one.id).collect()
}

pub async fn told(rig: &Rig, id: &ipc::SessionId) -> Vec<String> {
    rig.rows(id)
        .await
        .into_iter()
        .filter_map(|row| match row {
            SessionRow::Message { from: SessionVoice::You, text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

// ---- What the helper says, and what it does not ----

pub fn a_question() -> [KeptWaiting; 1] {
    [item("a", "Which clock?", &["Frozen (Recommended)", "Fake"])]
}

// ---- The kinds that are not a question ----

pub const APPROVE: &str = "choice: 1\nsure: yes\nbecause: it matches what was asked";

pub async fn the_plan_waits(rig: &Rig, id: &ipc::SessionId) {
    rig.fleet.record_plan(None, crate::session_rail::plan(id), false).await.expect("recorded");
    assert_eq!(waiting(rig, id).await, ["plan:1"]);
}

/// A permission card held open for `tool`, by a Job on Ask mode.
pub async fn permission_asked(rig: &Rig, id: &ipc::SessionId, tool: &str, input: &str) -> tokio::task::JoinHandle<()> {
    rig.fleet
        .tune_session(ipc::TuneSession { harness: None, session_id: id.clone(), model: None, effort: None, mode: ipc::SessionMode::Ask })
        .await
        .unwrap();
    let (fleet, session) = (Arc::clone(&rig.fleet), id.as_str().to_string());
    let ask = format!(r#"{{"tool_name":"{tool}","input":{input}}}"#);
    let held = tokio::spawn(async move {
        let answer = fleet.session_permission(&session, ipc::decode("an ask", ask.as_bytes()).unwrap()).await;
        assert!(matches!(answer, Ok(ipc::RunOrNot::Allow { .. })), "{answer:?}");
    });
    eventually(|| async {
        Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session.hosted.unwrap().asked.is_some()
    })
    .await;
    held
}
