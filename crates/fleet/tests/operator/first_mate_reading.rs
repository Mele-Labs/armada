//! The claim, written before the code: **an item carries the first mate's reading of it, its one-line read, the Jobs it
//! is about and its feature area, kept through a close and a reopen, and a Job Fleet does not know is refused.**
//! `crates/ipc/operations/waiting_for.toml`.

use std::sync::Arc;

use api::{HostedSessions, Sessions};
use ipc::{DismissWaiting, ReopenWaiting, SessionId, SetWaitingFor, WaitingInput, WaitingItem};

use fleet_support::session_host::rig_placing;

fn read_as(id: &SessionId, read: &str, about: &[&str], area: &str) -> SetWaitingFor {
    let item = WaitingInput {
        approves: false,
        id: "merge".into(),
        text: "Land the tab bar?".into(),
        act: None,
        options: Vec::new(),
        steps: Vec::new(),
        artifact: None,
        read: Some(read.into()),
        about_jobs: about.iter().map(|job| SessionId::carried(*job)).collect(),
        area: Some(area.into()),
    };
    SetWaitingFor { session_id: Some(id.clone()), items: vec![item] }
}

fn reading(item: &WaitingItem) -> (Option<&str>, Vec<&str>, Option<&str>) {
    (item.read.as_deref(), item.about_jobs.iter().map(SessionId::as_str).collect(), item.area.as_deref())
}

#[tokio::test]
async fn an_items_reading_is_served_trimmed_and_kept_through_a_close_and_a_reopen() {
    let rig = rig_placing(None);
    let id = rig.start().await;

    let set = rig.fleet.waiting_for(None, read_as(&id, " Green, and nothing else touches it ", &[id.as_str()], " Navigation ")).await.unwrap();
    let item = set.waiting_for.iter().find(|one| one.id == "merge").expect("the item");
    assert_eq!(reading(item), (Some("Green, and nothing else touches it"), vec![id.as_str()], Some("Navigation")));

    let closed = Arc::clone(&rig.fleet)
        .dismiss_waiting(DismissWaiting { session_id: id.clone(), item_id: "merge".into(), reason: None, misread: false })
        .await
        .unwrap();
    let kept = &closed.closed.iter().find(|one| one.item.id == "merge").expect("closed").item;
    assert_eq!(reading(kept), (Some("Green, and nothing else touches it"), vec![id.as_str()], Some("Navigation")));

    let back = Arc::clone(&rig.fleet).reopen_waiting(ReopenWaiting { session_id: id.clone(), item_id: "merge".into() }).await.unwrap();
    let again = back.waiting_for.iter().find(|one| one.id == "merge").expect("reopened");
    assert_eq!(reading(again), (Some("Green, and nothing else touches it"), vec![id.as_str()], Some("Navigation")));
}

#[tokio::test]
async fn a_blank_read_and_area_are_none() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let set = rig.fleet.waiting_for(None, read_as(&id, "  ", &[], " ")).await.unwrap();
    let item = set.waiting_for.iter().find(|one| one.id == "merge").expect("the item");
    assert_eq!(reading(item), (None, Vec::new(), None));
}

#[tokio::test]
async fn a_job_fleet_does_not_know_is_refused_and_nothing_is_kept() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let refused = rig.fleet.waiting_for(None, read_as(&id, "Green", &[id.as_str(), "s-nobody"], "Navigation")).await.expect_err("no such Job");
    let said = format!("{refused:?}");
    assert!(said.contains("fleet.session_waiting_job") && said.contains("s-nobody"), "{said}");
    let record = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session;
    assert!(record.waiting_for.iter().all(|one| one.id != "merge"), "{:?}", record.waiting_for);
}
