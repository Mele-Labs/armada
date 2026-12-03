//! **The home Mac's first mate is the same pinned row on the other Mac** (*Two Macs*, 3 Dec): its row crosses with the
//! shared project's Jobs, marked the first mate's and named for its project, and its contract is read on the other Mac
//! from the project's copy, a change on the home Mac included. **An item it waits on shows on both Macs, and an answer on
//! either clears it on both**: one given on the other Mac runs on the home Mac, whose row crosses back without it.

use std::sync::Arc;

use api::{HostedSessions as _, Projects as _};
use ipc::{AnswerWaiting, FirstMateContract, SessionId, SessionRecord, SetWaitingFor, WaitingInput, WaitingOption};

use fleet_support::planted::Ticking;
use fleet_support::session_host::eventually;
use fleet_support::share::{project, shared};

use super::acting::{encoded, post};
use super::{paired, until, OneMac};

fn named(project: &str, name: &str) -> FirstMateContract {
    FirstMateContract { project: project.to_string(), on: true, name: name.to_string(), ..FirstMateContract::default() }
}

/// A question the first mate waits on him for, with two picks.
fn asked(id: &str) -> WaitingInput {
    let option = |label: &str| WaitingOption { label: label.into(), description: None, picture: None };
    WaitingInput {
        id: id.into(),
        text: "Which build goes first?".into(),
        act: None,
        options: vec![option("Pocket"), option("Fleet")],
        approves: false,
        steps: Vec::new(),
        artifact: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
    }
}

fn answered(mate: &SessionId, item: &str) -> AnswerWaiting {
    AnswerWaiting { session_id: mate.clone(), item_id: item.into(), choice: Some(0), text: None, mode: None, fixed: None, extras: Default::default() }
}

/// The first mate's row on `mac`, where it lists it.
async fn mate_row(mac: &OneMac, mate: &SessionId) -> Option<SessionRecord> {
    mac.sessions().await.1.sessions.into_iter().find(|one| one.id == *mate)
}

async fn waits_on(mac: &OneMac, mate: &SessionId, item: &str) -> bool {
    mate_row(mac, mate).await.is_some_and(|row| row.waiting_for.iter().any(|one| one.id == item))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_home_macs_first_mate_is_the_same_row_on_the_other_mac_and_an_answer_on_either_clears_both() {
    let clock = Arc::new(Ticking::from_nine());
    let (home, work) = (OneMac::new("Home", "01HMAC", &clock).await, OneMac::new("Work", "01WMAC", &clock).await);
    let shipyard = project(&home.rig, "Shipyard").await;
    shared(&home.rig, &shipyard, true).await;
    home.rig.fleet.save_first_mate(shipyard.clone(), named(&shipyard, "Bosun")).await.expect("kept");
    let mate = SessionId::carried(home.rig.fleet.project_session_started(&shipyard).await.expect("started"));
    eventually(|| async { home.rig.stand_in.process_of(mate.as_str()).is_some() }).await;
    paired(&home, &work).await;

    // 1. Work reads Home's contract from its copy, and lists the first mate's row: marked, in Shipyard, held from Home.
    until("Work reads Home's first mate from the copy", || async {
        work.rig.fleet.get_first_mate(shipyard.clone()).await.is_ok_and(|contract| contract.on && contract.name == "Bosun")
    })
    .await;
    until("the first mate's row reaches Work", || async {
        mate_row(&work, &mate).await.is_some_and(|row| {
            row.operator && row.mac.as_deref() == Some(home.id.as_str()) && row.hosted.as_ref().and_then(|hosted| hosted.project.as_deref()) == Some(shipyard.as_str())
        })
    })
    .await;

    // 2. A change to the contract on Home reaches Work's copy.
    home.rig.fleet.save_first_mate(shipyard.clone(), named(&shipyard, "Purser")).await.expect("kept");
    until("Home's change reaches Work", || async { work.rig.fleet.get_first_mate(shipyard.clone()).await.is_ok_and(|contract| contract.name == "Purser") }).await;

    // 3. An item it waits on shows on Work; answered there, it is cleared on Home and on Work.
    let set = |id: &str| SetWaitingFor { items: vec![asked(id)], session_id: Some(mate.clone()) };
    home.rig.fleet.set_waiting(None, set("first")).await.expect("raised");
    until("the item shows on Work", || waits_on(&work, &mate, "first")).await;
    let (status, body) = post(&work, "/sessions/waiting/answer", encoded(&answered(&mate, "first"))).await;
    assert!(status.is_success(), "{status}: {body}");
    until("cleared on Home", || async { !waits_on(&home, &mate, "first").await }).await;
    until("and on Work", || async { !waits_on(&work, &mate, "first").await }).await;

    // 4. One answered on Home is cleared on Work.
    home.rig.fleet.set_waiting(None, set("second")).await.expect("raised");
    until("the second shows on Work", || waits_on(&work, &mate, "second")).await;
    Arc::clone(&home.rig.fleet).answer_waiting(answered(&mate, "second")).await.expect("answered");
    until("cleared on Work", || async { !waits_on(&work, &mate, "second").await }).await;
}
