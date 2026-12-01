//! The claim, written before the code: **an action a page declares with `<armada-action>` runs one of three acts at
//! his press, read off the kept revision: a message sends the Job what he pressed, the row's text and his words; a
//! start starts a Job at once on the action's brief and tells the page's Job; an answer answers the Job's open ask
//! with the option. Every press is kept on the page. An act off the list is named to the Job when the page is kept
//! and refused at the press, and an action the revision does not hold is refused.**
//! `crates/ipc/operations/press_page_action.toml`.

use std::sync::Arc;

use adapter_traits::{CallDetail, DroneEvent};
use api::{HostedSessions, Refusal, Sessions};
use ipc::{PageAct, PagePress, PressDid, PressPageAction, SessionId, SessionRow, SessionVoice, SetWaitingFor, WaitingInput, WaitingOption};

use crate::session_host::{eventually, rig_placing, Rig};

/// A Job with its process up, and where the stand-in holds it.
pub async fn a_job(rig: &Rig) -> (SessionId, usize) {
    let id = rig.start().await;
    rig.send(&id, "write it up").await;
    eventually(|| async { rig.stand_in.starts().iter().any(|one| one.session == id.as_str()) }).await;
    let at = rig.stand_in.starts().iter().position(|one| one.session == id.as_str()).unwrap();
    rig.stand_in.init(at);
    (id, at)
}

/// A review page whose one row holds `actions`.
pub fn review(actions: &str) -> String {
    format!(
        "<html><head><title>Flaky tests</title></head><body><h1>Flaky tests</h1><table>\
         <tr><th>Test</th><th></th></tr><tr><td>lease_clock drifts</td><td>{actions}</td></tr></table></body></html>"
    )
}

/// The Job writes `html` as its page, and Fleet keeps it as revision 1.
pub async fn page_holding(rig: &Rig, id: &SessionId, at: usize, html: &str) -> String {
    let file = std::path::Path::new(&rig.root).join(".armada/documents/flaky.html");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, html).unwrap();
    let path = file.to_string_lossy().into_owned();
    rig.stand_in.says(
        at,
        vec![
            DroneEvent::Called { tool: "Write".into(), call: "toolu_1".into(), detail: CallDetail::of(&format!("{path} +1")) },
            DroneEvent::Answered { call: "toolu_1".into(), failed: false },
        ],
    );
    eventually(|| async { rig.fleet.get_job_artifacts(id.clone()).await.unwrap().iter().any(|one| one.id == rig.fleet.page_home(id.as_str(), &path)) }).await;
    path
}

pub fn pressing(id: &SessionId, path: &str, action: &str, words: Option<&str>) -> PressPageAction {
    PressPageAction { session_id: id.clone(), artifact: path.into(), revision: 1, action: action.into(), words: words.map(str::to_string) }
}

pub async fn pressed(rig: &Rig, press: PressPageAction) -> Result<PagePress, Refusal> {
    Arc::clone(&rig.fleet).press_page_action(press).await
}

pub fn sent(rows: &[SessionRow]) -> Vec<String> {
    rows.iter()
        .filter_map(|row| match row {
            SessionRow::Message { from: SessionVoice::You, text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

pub async fn presses(rig: &Rig, id: &SessionId, path: &str) -> Vec<PagePress> {
    rig.fleet.get_job_artifacts(id.clone()).await.unwrap().into_iter().find(|one| one.id == rig.fleet.page_home(id.as_str(), path)).unwrap().presses
}
