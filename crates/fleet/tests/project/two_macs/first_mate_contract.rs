//! **The home Mac's first mate is changed, read and undone from the other Mac** (*Two Macs*, 3 Dec). A contract saved on
//! the copy is kept on the home Mac, as an edit of the copy is, and waits on the other Mac while the home Mac sleeps. Its
//! Record is kept on the home Mac and read through the link; an Undo pressed on the other Mac runs there at once, and with
//! the home Mac away it is refused naming it, never queued. A message sent over one of its items names that item to it.
//! **Its building cap is the home Mac's**: a Job on the other Mac in the copy is not one of the Jobs it counts.

use std::sync::Arc;

use api::{Admitting as _, Caller, Projects as _, Sessions as _};
use ipc::door::{Call, Parts};
use ipc::{
    FirstMateContract, MacLink, SendSessionMessage, SendSessionMessageBody, SessionId, SetHold, SetWaitingFor, StartAnotherSession, UndoFirstMateAct,
    WaitingInput,
};

use fleet_support::peer::Placing;
use fleet_support::planted::Ticking;
use fleet_support::session_host::{eventually, Rig};
use fleet_support::share::{job_in, project, shared};

use super::acting::{encoded, post};
use super::{paired, until, OneMac};

const RULE: &str = "no local builds, CI only";

fn named(project: &str, name: &str) -> FirstMateContract {
    FirstMateContract { project: project.to_string(), on: true, name: name.to_string(), building_cap: Some(2), ..FirstMateContract::default() }
}

/// A caller whose connection `session`'s process holds, as the door places one.
fn caller_on(rig: &Rig, peers: &Placing, session: &str, from: u16) -> Caller {
    let pid = rig.fleet.hosts().of(session).state().process.as_ref().and_then(|process| process.pid()).expect("a running process");
    let relay = 40_000 + u32::from(from);
    peers.holding(relay, from, rig.fleet.host().port);
    peers.started(pid, relay);
    Caller::at(format!("127.0.0.1:{from}").parse().expect("an address"))
}

/// A Job of `project` on `rig`, its process running.
async fn running(rig: &Rig, project: &str) -> SessionId {
    let job = job_in(rig, Some(project)).await;
    rig.send(&job, "go").await;
    eventually(|| async { rig.stand_in.process_of(job.as_str()).is_some() }).await;
    job
}

/// What `session`'s agent has been sent on `rig`, joined.
fn sent_to(rig: &Rig, session: &str) -> String {
    rig.stand_in.process_of(session).map(|process| process.sent.lock().unwrap().join("\n")).unwrap_or_default()
}

/// Home, holding Shipyard shared with its first mate on, a building cap of 2, running and placed; Work, paired, holding
/// the copy.
struct Pair {
    home: OneMac,
    work: OneMac,
    peers: Arc<Placing>,
    shipyard: String,
    mate: String,
    caller: Caller,
}

async fn pair() -> Pair {
    let clock = Arc::new(Ticking::from_nine());
    let peers = Placing::nothing();
    let planted = Arc::clone(&peers);
    let home = OneMac::fitted("Home", "01HMAC", &clock, move |fittings| fittings.peers = planted).await;
    let work = OneMac::new("Work", "01WMAC", &clock).await;
    let shipyard = project(&home.rig, "Shipyard").await;
    shared(&home.rig, &shipyard, true).await;
    home.rig.fleet.save_first_mate(shipyard.clone(), named(&shipyard, "Bosun")).await.expect("kept");
    let mate = home.rig.fleet.project_session_started(&shipyard).await.expect("started");
    eventually(|| async { home.rig.stand_in.process_of(&mate).is_some() }).await;
    let caller = caller_on(&home.rig, &peers, &mate, 52_700);
    paired(&home, &work).await;
    until("Work reads Home's first mate", || async {
        work.rig.fleet.get_first_mate(shipyard.clone()).await.is_ok_and(|contract| contract.name == "Bosun")
    })
    .await;
    Pair { home, work, peers, shipyard, mate, caller }
}

impl Pair {
    async fn name_on(&self, mac: &OneMac) -> String {
        mac.rig.fleet.get_first_mate(self.shipyard.clone()).await.expect("read").name
    }

    async fn asleep(&mut self) {
        self.home.stop().await;
        let home = self.home.id.clone();
        until("Home shows asleep on Work", || async { matches!(self.work.mac(&home).await.and_then(|mac| mac.link), Some(MacLink::Asleep { .. })) }).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_contract_saved_on_the_other_mac_is_kept_on_the_home_mac_and_waits_while_it_sleeps() {
    let mut pair = pair().await;

    // 1. Saved on Work's copy, the contract is kept on Home, and Work answers it as the copy shows it.
    let answered = pair.work.rig.fleet.save_first_mate(pair.shipyard.clone(), named(&pair.shipyard, "Purser")).await.expect("sent to Home");
    assert_eq!(answered.name, "Purser", "the copy shows it");
    assert_eq!(pair.name_on(&pair.home).await, "Purser", "kept on Home, whose first mate reads it");

    // 2. One that would not keep is refused on Work at once, Home asleep or not.
    pair.asleep().await;
    let zero = FirstMateContract { building_cap: Some(0), ..named(&pair.shipyard, "Purser") };
    let refused = pair.work.rig.fleet.save_first_mate(pair.shipyard.clone(), zero).await.expect_err("refused");
    assert!(format!("{refused:?}").contains("fleet.first_mate_refused"), "{refused:?}");

    // 3. While Home sleeps a save waits on Work and shows on its copy at once; it is kept on Home when Home speaks.
    let queued = pair.work.rig.fleet.save_first_mate(pair.shipyard.clone(), named(&pair.shipyard, "Quartermaster")).await.expect("queued");
    assert_eq!(queued.name, "Quartermaster", "shown on the copy at once");
    assert!(!pair.work.rig.fleet.store().lock().await.queued_project_acts(None).expect("reads").is_empty(), "queued for Home");
    pair.home.restart();
    until("kept on Home", || async { pair.name_on(&pair.home).await == "Quartermaster" }).await;
    until("Work's queue is sent", || async { pair.work.rig.fleet.store().lock().await.queued_project_acts(None).expect("reads").is_empty() }).await;
    // Home's answer lands on the copy after Work's queue empties, so the copy is waited for, not read at once.
    until("the copy is Home's answer", || async { pair.name_on(&pair.work).await == "Quartermaster" }).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_home_macs_record_is_read_and_undone_on_the_other_mac_and_an_undo_with_home_away_is_refused_naming_it() {
    let mut pair = pair().await;
    let fleet = pair.home.rig.fleet.as_ref();
    let hold = api::asked_by(Some(pair.caller), fleet.set_hold(pair.shipyard.clone(), SetHold { rule: RULE.into() })).await.expect("set");
    let set = Call {
        operation: "set_hold",
        method: "POST",
        path: format!("/projects/project/{}/holds", pair.shipyard),
        body: Some(format!(r#"{{"rule":"{RULE}"}}"#)),
        manifest_id: None,
        drone_id: None,
        parts: Parts::Command,
    };
    fleet.first_mate_acted(pair.caller, &set, None, Ok(format!(r#"{{"id":"{}"}}"#, hold.id).as_bytes())).await;

    // 1. Work reads the Record Home keeps.
    let acts = pair.work.rig.fleet.list_first_mate_acts(pair.shipyard.clone(), None).await.expect("read through the link").acts;
    assert_eq!(acts.iter().map(|one| (one.operation.as_str(), one.words.as_str())).collect::<Vec<_>>(), vec![("set_hold", RULE)]);
    let act = acts[0].id.clone();

    // 2. With Home away, an Undo is refused naming it, and nothing waits to run later.
    pair.asleep().await;
    let refused = Arc::clone(&pair.work.rig.fleet).undo_first_mate_act(pair.shipyard.clone(), act.clone(), UndoFirstMateAct::default()).await.expect_err("refused");
    // Named by its id here: this harness's Gateway keeps its own store, where a real one shares Fleet's and its name.
    let named = format!("Mac {} can't be reached, so nothing was undone.", pair.home.id);
    assert!(format!("{refused:?}").contains("fleet.other_mac_unreachable") && format!("{refused:?}").contains(&named), "{refused:?}");
    assert!(pair.work.rig.fleet.store().lock().await.queued_project_acts(None).expect("reads").is_empty(), "never queued");
    pair.home.restart();
    until("Home answers again", || async { pair.work.rig.fleet.list_first_mate_acts(pair.shipyard.clone(), None).await.is_ok() }).await;
    let fleet = pair.home.rig.fleet.as_ref();
    assert_eq!(fleet.list_holds(pair.shipyard.clone()).await.expect("listed").holds.len(), 1, "the hold stands");

    // 3. Pressed on Work with Home there, the Undo runs on Home and the Record shows it undone on both.
    let undone = Arc::clone(&pair.work.rig.fleet).undo_first_mate_act(pair.shipyard.clone(), act.clone(), UndoFirstMateAct::default()).await.expect("undone");
    assert!(undone.undone_at.is_some(), "{undone:?}");
    assert!(fleet.list_holds(pair.shipyard.clone()).await.expect("listed").holds.is_empty(), "the hold is lifted on Home");
    let read = pair.work.rig.fleet.list_first_mate_acts(pair.shipyard.clone(), None).await.expect("read").acts;
    assert!(read[0].undone_at.is_some(), "Work reads it undone");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_message_sent_over_an_item_on_the_other_mac_names_that_item_to_the_home_macs_first_mate() {
    let pair = pair().await;
    let item = WaitingInput {
        id: "which".into(),
        text: "Which build goes first?".into(),
        act: None,
        options: Vec::new(),
        approves: false,
        steps: Vec::new(),
        artifact: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
    };
    let mate = SessionId::carried(&pair.mate);
    pair.home.rig.fleet.set_waiting(None, SetWaitingFor { items: vec![item], session_id: Some(mate.clone()) }).await.expect("raised");
    until("the item shows on Work", || async {
        pair.work.sessions().await.1.sessions.iter().any(|one| one.id == mate && one.waiting_for.iter().any(|item| item.id == "which"))
    })
    .await;

    let message = SendSessionMessage { session_id: mate.clone(), text: "Pocket first".into(), attachments: Vec::new(), mentions: Vec::new(), sketches: Vec::new() };
    let body = SendSessionMessageBody { message, aim: None, on_screen: Some("which".into()) };
    let (status, said) = post(&pair.work, "/sessions/message", encoded(&body)).await;
    assert!(status.is_success(), "{status}: {said}");
    until("Home's first mate is told which item he meant", || async {
        sent_to(&pair.home.rig, &pair.mate).contains("He wrote this with your item which on his screen: Which build goes first?")
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_building_cap_counts_the_home_macs_jobs_and_never_one_on_the_other_mac() {
    let pair = pair().await;
    let theirs = running(&pair.work.rig, &pair.shipyard).await;
    until("Work's Job in the copy shows on Home", || async { pair.home.sessions().await.1.sessions.iter().any(|one| one.id == theirs) }).await;
    let mine = running(&pair.home.rig, &pair.shipyard).await;
    let for_mine = caller_on(&pair.home.rig, &pair.peers, mine.as_str(), 52_701);

    let start = StartAnotherSession {
        manifest_id: None,
        title: "Fix the reader".into(),
        message: "Do Fix the reader.".into(),
        group: None,
        after: None,
        also_after: Vec::new(),
        kind: None,
        workflow: None,
        plan: None,
        yields: false,
        apart: false,
        harness: None,
        model: None,
        effort: None,
    };
    let held = Arc::clone(&pair.home.rig.fleet).start_another_session(Some(for_mine), start).await.expect("answered");
    assert!(held.to_first_mate.is_some(), "held for Home's first mate");
    until("told with Home's own count", || async {
        sent_to(&pair.home.rig, &pair.mate).contains("His building cap for this project is 2 Jobs at once, and 1 of its Jobs are building now.")
    })
    .await;
}
