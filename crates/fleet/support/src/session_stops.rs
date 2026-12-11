//! The claim: **a Job that ends its turn with nothing running and nothing asked is told once to carry on or name
//! what it waits on, and if it stops again its row says Stopped.** Read from what Fleet saw, one nudge per stop,
//! so a Job can never loop with Fleet. `docs/concepts/session/what-a-job-is-doing.md`.

use std::sync::Arc;

use api::HostedSessions;
use ipc::{SessionId, SessionRecord, SessionRow, SessionStanding};
use store::KeptStop;

use fleet::session_host::stopping::{self, read as read_after, Read};
use fleet::session_host::Heard;

use crate::session_host::{eventually, Rig};

pub const ENDED: &str = "2026-11-03T10:00:00.000Z";
pub const LATER: &str = "2026-11-03T10:03:00.000Z";
pub const TOLD: &str = "2026-11-03T10:01:00.000Z";

/// `stopping::read` with the minute `timeouts.stopNoticeSeconds` ships at.
pub fn read(stop: &str, kept: &KeptStop, spoke: Option<&str>, now: i64) -> Read {
    read_after(stop, kept, spoke, now, stopping::STOP_AFTER)
}

pub fn millis(at: &str) -> i64 {
    core_model::Timestamp::from_rfc3339(at).epoch_millis().unwrap()
}

pub fn told(stop: &str, unheard: bool) -> KeptStop {
    KeptStop { told: Some((stop.to_string(), TOLD.to_string())), unheard, ..KeptStop::default() }
}

pub async fn record(rig: &Rig, id: &SessionId) -> SessionRecord {
    Arc::clone(&rig.fleet).get_session(id.clone()).await.expect("read").session
}

/// A Job whose turn ended on a reply, far enough back that its minute is up.
pub async fn stopped_a_while_ago(rig: &Rig) -> SessionId {
    let id = rig.start().await;
    rig.send(&id, "go").await;
    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "It is written.");
    eventually(|| async { rig.turn(&id).await == ipc::SessionTurn::Idle }).await;
    aged(rig, &id).await;
    id
}

/// Its last turn ended, and the person last wrote, long ago: the row is moved by hand as `session_slot_choice` does.
pub async fn aged(rig: &Rig, id: &SessionId) {
    let long_ago = fleet::clock::rfc3339_utc(rig.fleet.now().epoch_millis().unwrap() - 120_000);
    {
        let mut store = rig.fleet.store().lock().await;
        let mut row = store.session(id.as_str()).unwrap().expect("a row");
        row.last_turn_at = Some(long_ago);
        store.keep_session(&row).unwrap();
    }
}

pub fn nudges(rows: &[SessionRow]) -> usize {
    rows.iter().filter(|row| matches!(row, SessionRow::Message { notice: Some(word), .. } if word == "stop_nudge")).count()
}

/// The spoken message is younger than the minute, so the first read owes nothing until the minute is up from it too.
pub async fn tell_ripe(rig: &Rig, id: &SessionId) {
    let _ = record(rig, id).await;
    let stop = rig.fleet.store().lock().await.session(id.as_str()).unwrap().unwrap().last_turn_at.unwrap();
    rig.fleet.hosts().stops_owed().noted(id.as_str(), Some((&stop, 0)));
    rig.fleet.stops_told().await;
}

pub fn spent() -> store::KeptOpenTurn {
    store::KeptOpenTurn {
        session_id: "a".into(),
        since: ENDED.into(),
        ended_at: Some(LATER.into()),
        started_again: 3,
        restarts: vec![TOLD.into(), TOLD.into(), TOLD.into()],
        stopped_at: Some(LATER.into()),
    }
}

/// A Job dead with its chain of restarts spent: four processes, each gone in the open turn.
pub async fn dead_job(rig: &Rig) -> SessionId {
    let id = rig.start().await;
    rig.send(&id, "go").await;
    eventually(|| async { rig.stand_in.starts().len() == 1 }).await;
    rig.stand_in.init(0);
    eventually(|| async { rig.fleet.store().lock().await.open_turn(id.as_str()).unwrap().is_some() }).await;
    for process in 0..3 {
        rig.stand_in.hears(process, Heard::Gone);
        eventually(|| async { rig.stand_in.starts().len() == process + 2 }).await;
        rig.stand_in.init(process + 1);
    }
    rig.stand_in.hears(3, Heard::Gone);
    eventually(|| async { record(rig, &id).await.stopped.is_some() }).await;
    id
}

/// The repair is held at its start until a test releases it, so the row can be read while it runs.
pub fn holding(rig: &Rig) {
    std::fs::write(rig.repair_state.join("hold"), "").expect("held");
}

pub fn released(rig: &Rig) {
    std::fs::write(rig.repair_state.join("release"), "").expect("released");
}

pub fn fleet_notes(rows: &[SessionRow]) -> Vec<String> {
    rows.iter()
        .filter_map(|row| match row {
            SessionRow::Message { from: ipc::SessionVoice::Session { title, .. }, text, .. } if title == "Fleet" => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// A Job stopped again with its agent alive, as far as the row reads it, its nudge heard and its turn ended.
pub async fn stopped_again(rig: &Rig) -> SessionId {
    let id = stopped_a_while_ago(rig).await;
    tell_ripe(rig, &id).await;
    rig.stand_in.finishes(0, "Still written.");
    eventually(|| async { record(rig, &id).await.standing == Some(SessionStanding::Stopped) }).await;
    id
}

/// A Job stopped again with its agent alive and a pull request Fleet told it failed, #7, pushed to since by nothing.
pub async fn red_stopped_again(rig: &Rig) -> SessionId {
    let id = stopped_a_while_ago(rig).await;
    red_pull(rig, &id, Some("checks_failed"), "aaa", "aaa").await;
    tell_ripe(rig, &id).await;
    rig.stand_in.finishes(0, "Still red.");
    eventually(|| async { record(rig, &id).await.standing == Some(SessionStanding::Stopped) }).await;
    id
}

/// The repair a Job's stop record names, of any kind.
pub async fn stop_repair_of(rig: &Rig, id: &SessionId) -> Option<store::KeptRepair> {
    let store = rig.fleet.store().lock().await;
    let repair = store.session_stop(id.as_str()).unwrap().repair_job?;
    store.repair(&repair).unwrap()
}

/// A Job whose turn is running and has been heard from by nobody for longer than the bound planted here.
pub async fn hung_job(rig: &Rig) -> SessionId {
    rig.fleet.hosts().plant_stuck_after(std::time::Duration::from_millis(80));
    let id = rig.start().await;
    rig.send(&id, "go").await;
    eventually(|| async { rig.stand_in.starts().len() == 1 }).await;
    rig.stand_in.init(0);
    eventually(|| async { rig.turn(&id).await != ipc::SessionTurn::Idle }).await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    id
}

/// The Job holds an open pull request, and Fleet has told it that `cause` fired at `told_at`, while the pull
/// request is at `now_at` as last read.
pub async fn red_pull(rig: &Rig, id: &SessionId, cause: Option<&str>, told_at: &str, now_at: &str) {
    let at = rig.fleet.now().as_str().to_string();
    let attachment = store::KeptAttachment {
        holder: store::Holder::session(id.as_str()),
        kind: "pr".into(),
        manifest_id: rig.manifest.as_str().to_string(),
        target: "7".into(),
        state: store::AttachmentState::Standing,
        detail: [("state", "open"), ("branch", "armada/red")].into_iter().map(|(key, value)| (key.to_string(), value.to_string())).collect(),
        since: at.clone(),
        changed_at: at,
    };
    let mut store = rig.fleet.store().lock().await;
    store.attach(&attachment, false).expect("attached");
    if let Some(cause) = cause {
        store.keep_pull_notice(&rig.root, 7, told_at, cause, &format!("session:{}", id.as_str()), &rig.fleet.now()).expect("told");
    }
    store.keep_pull_head(&rig.root, 7, now_at).expect("read");
}
