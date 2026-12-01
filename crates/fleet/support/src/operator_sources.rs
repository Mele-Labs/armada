//! Work from outside a Job's own run, with the Operator's session not running: a report is told to nobody and
//! stays where it is, an issue is new only after the first read of its tracker, and a Later item handed over
//! that no open issue covers is refused whatever the Operator is, so the Job settles it itself. A red main
//! reaches the Autopilot that finds it, and a red a Job already holds never does.

use std::sync::Arc;

use adapter_traits::{FromOutside, OpenIssue};
use api::Sessions;
use ipc::{AutopilotDecision, LaterHow, ReportBug, SessionId, SettleLater};
use testkit::{FakeBeads, FakeBeadsRemote, FakeTracker, FakeTrackers};

use crate::autopilot_decisions::{rig_calling, started, SURE_OF_THE_FIRST};
use crate::autopilot_decisions_repository::{jobs_titled, red_main};
use crate::backlog::{machine, manifest};
use crate::session_host::{rig_fitted, Rig};

pub const SCROLLBACK: &str = "Terminal scrollback is lost when the pane redraws";

pub async fn switched(rig: &Rig, key: &str, on: bool) {
    let save = ipc::SaveSettings { changes: std::collections::BTreeMap::from([(key.to_string(), Some(ipc::SettingValue::Bool(on)))]) };
    api::Settings::save_settings(rig.fleet.as_ref(), save).await.expect("saved");
}

pub async fn on(rig: &Rig) {
    switched(rig, "features.operator", true).await;
}

/// A rig over beads, with the Operator on.
pub async fn filing() -> Rig {
    let copy = Arc::new(FakeBeads::on(&FakeBeadsRemote::new()));
    let rig = machine("north", &copy).await;
    on(&rig).await;
    rig
}

/// A Job asked `words`, its first message.
pub async fn asked(rig: &Rig, words: &str) -> SessionId {
    let id = rig.start().await;
    rig.send(&id, words).await;
    id
}

/// A rig whose tracker lists issue #5, about the terminal's scrollback.
pub fn rig_listing() -> Rig {
    let tracker = Arc::new(FakeTracker::listing(vec![FakeTracker::issue(5, SCROLLBACK)]));
    rig_fitted(move |fittings| fittings.trackers = Arc::new(FakeTrackers::empty().tracker(tracker)))
}

pub async fn reported(rig: &Rig, id: &SessionId, title: &str) -> String {
    let report = ReportBug {
        title: title.into(),
        what: "The pane redraws and the scrollback is gone.".into(),
        steps: vec!["Resize the pane".into()],
        errors: Vec::new(),
        logs: Vec::new(),
        session_id: Some(id.clone()),
    };
    rig.fleet.report_bug(None, report).await.expect("reported").report_id
}

pub async fn rulings(rig: &Rig) -> Vec<store::KeptRuling> {
    rig.fleet.store().lock().await.operator_rulings(10).expect("read")
}

pub fn listed(issues: &[(u64, &str)]) -> Vec<OpenIssue> {
    issues.iter().map(|(number, title)| FakeTracker::issue(*number, title)).collect()
}

pub fn handing(id: &SessionId, which: &str) -> SettleLater {
    SettleLater { id: which.into(), how: LaterHow::Handed, issue: None, reason: None, session_id: Some(id.clone()), misread: false }
}

/// A rig over beads with Job "Build the pane", which keeps one Later item, and its id.
pub async fn keeping_one(sentence: &str) -> (Rig, SessionId) {
    let remote = FakeBeadsRemote::new();
    let copy = Arc::new(FakeBeads::on(&remote));
    let rig = machine("north", &copy).await;
    let id = rig.start_titled(Some("Build the pane")).await;
    assert!(rig.fleet.later_kept(id.as_str(), &[sentence.to_string()], "2026-10-21T10:00:00.000Z").await);
    (rig, id)
}
