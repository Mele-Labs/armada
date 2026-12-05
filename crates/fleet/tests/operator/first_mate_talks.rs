//! The claim, written before the code: **his Later puts one of the first mate's items at the end of its order and tells it
//! once, and only he puts one off; his message names the item on his screen to the first mate; and the first mate's
//! `join_talk` stamps the talk on each reply it writes after.** `crates/ipc/operations/later_waiting.toml`,
//! `crates/ipc/operations/join_talk.toml`.

use std::sync::Arc;

use api::{Caller, HostedSessions, Projects, Sessions};
use ipc::{FirstMateContract, JoinTalk, LaterWaiting, SendSessionMessage, SessionId, SessionRecord, SessionRow, SessionVoice, SetWaitingFor, WaitingInput};

use fleet_support::peer::Placing;
use fleet_support::session_host::{eventually, rig_placing, Rig};

use crate::project_gate::{caller_on, project_holding, session_of};

/// Why an item he put off stands last.
const WHY_LATER: &str = "He put it off for later.";

/// A project with its first mate on and running, holding two items of its own, and a caller on its process.
async fn a_first_mate() -> (Rig, String, Caller) {
    let peers = Placing::nothing();
    let rig = rig_placing(Some(Arc::clone(&peers)));
    let project = project_holding(&rig, "Alpha", &[&rig.manifest]).await;
    Projects::save_first_mate(rig.fleet.as_ref(), project.clone(), FirstMateContract { on: true, ..FirstMateContract::default() }).await.expect("kept");
    let mate = session_of(&rig, &project).await;
    let caller = caller_on(&rig, &peers, &mate, 52_400);
    let item = |id: &str, text: &str| WaitingInput {
        id: id.into(),
        text: text.into(),
        act: None,
        options: Vec::new(),
        approves: false,
        steps: Vec::new(),
        artifact: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
    };
    let items = vec![item("merge", "Land the tab bar?"), item("restart", "Restart Fleet onto the fix?"), item("names", "Which name reads right?")];
    rig.fleet.waiting_for(None, SetWaitingFor { session_id: Some(SessionId::carried(&mate)), items }).await.expect("raised");
    (rig, mate, caller)
}

async fn record(rig: &Rig, id: &str) -> SessionRecord {
    Arc::clone(&rig.fleet).get_session(SessionId::carried(id)).await.expect("read").session
}

/// What the first mate's agent has been sent.
fn sent_to(rig: &Rig, mate: &str) -> Vec<String> {
    rig.stand_in.process_of(mate).expect("running").sent.lock().unwrap().clone()
}

/// The first mate's own three items, in the order its record serves them.
fn mine(record: &SessionRecord) -> Vec<&str> {
    record.waiting_for.iter().map(|one| one.id.as_str()).filter(|id| ["merge", "restart", "names"].contains(id)).collect()
}

fn later(mate: &str, item: &str) -> LaterWaiting {
    LaterWaiting { session_id: SessionId::carried(mate), id: item.into() }
}

fn code(refusal: api::Refusal) -> String {
    match refusal {
        api::Refusal::IllegalMove(why) | api::Refusal::Unacceptable(why) => why.code,
        other => panic!("not a refusal with a code: {other:?}"),
    }
}

#[tokio::test]
async fn his_later_moves_the_item_last_and_tells_the_first_mate_once() {
    let (rig, mate, _) = a_first_mate().await;
    assert_eq!(mine(&record(&rig, &mate).await), ["merge", "restart", "names"]);

    let put_off = Arc::clone(&rig.fleet).later_waiting(later(&mate, "merge")).await.expect("put off");
    let last = put_off.waiting_for.last().expect("items");
    assert_eq!((last.id.as_str(), last.why.as_str()), ("merge", WHY_LATER));
    assert_eq!(mine(&put_off), ["restart", "names", "merge"], "the rest keep their order");

    eventually(|| async { sent_to(&rig, &mate).iter().any(|line| line.contains("He put this off for later: Land the tab bar?")) }).await;
    let told = sent_to(&rig, &mate).iter().filter(|line| line.contains("He put this off for later")).count();
    assert_eq!(told, 1, "told once");
}

#[tokio::test]
async fn a_later_from_inside_a_job_is_refused_and_an_unknown_item_too() {
    let (rig, mate, caller) = a_first_mate().await;
    let refused = api::asked_by(Some(caller), Arc::clone(&rig.fleet).later_waiting(later(&mate, "merge"))).await.expect_err("his alone");
    assert_eq!(code(refused), ipc::WAITING_LATER_HIS);
    assert_eq!(mine(&record(&rig, &mate).await), ["merge", "restart", "names"], "nothing moved");

    let unknown = Arc::clone(&rig.fleet).later_waiting(later(&mate, "nope")).await.expect_err("no such item");
    assert_eq!(code(unknown), ipc::WAITING_ORDER_UNKNOWN);
}

#[tokio::test]
async fn his_message_names_the_item_on_his_screen_to_the_first_mate_and_the_thread_keeps_his_words() {
    let (rig, mate, _) = a_first_mate().await;
    let sent = SendSessionMessage { session_id: SessionId::carried(&mate), text: "Why is this one first?".into(), attachments: Vec::new(), mentions: Vec::new(), sketches: Vec::new() };
    Arc::clone(&rig.fleet).send_session_message_on_screen(sent, None, Some("merge".into()), None).await.expect("sent");

    eventually(|| async { sent_to(&rig, &mate).iter().any(|line| line.contains("Why is this one first?")) }).await;
    let turn = sent_to(&rig, &mate).into_iter().find(|line| line.contains("Why is this one first?")).expect("the turn");
    assert!(turn.contains("He wrote this with your item merge on his screen: Land the tab bar?"), "{turn}");
    let rows = rig.fleet.rows_of(&mate).await.expect("the thread");
    let his = rows.iter().find_map(|row| match row {
        SessionRow::Message { from: SessionVoice::You, text, .. } if text.contains("Why is this one first?") => Some(text.clone()),
        _ => None,
    });
    assert_eq!(his.as_deref(), Some("Why is this one first?"), "the thread keeps his words alone");
}

/// The first mate's process, by its place among the starts.
fn index_of(rig: &Rig, mate: &str) -> usize {
    rig.stand_in.starts().iter().rposition(|one| one.session == mate).expect("started")
}

async fn talk_of(rig: &Rig, mate: &str, said: &str) -> Option<Option<String>> {
    rig.fleet.rows_of(mate).await.ok()?.into_iter().find_map(|row| match row {
        SessionRow::Message { from: SessionVoice::Agent, text, talk, .. } if text == said => Some(talk),
        _ => None,
    })
}

#[tokio::test]
async fn join_talk_stamps_the_talk_on_each_reply_after_it() {
    let (rig, mate, caller) = a_first_mate().await;
    let at = index_of(&rig, &mate);

    let joined = api::asked_by(Some(caller), Arc::clone(&rig.fleet).join_talk(JoinTalk { item: Some("merge".into()) })).await.expect("joined");
    assert_eq!(joined.hosted.as_ref().and_then(|hosted| hosted.talk.as_deref()), Some("merge"));
    rig.stand_in.finishes(at, "It lands once ci is green.");
    eventually(|| async { talk_of(&rig, &mate, "It lands once ci is green.").await.is_some() }).await;
    assert_eq!(talk_of(&rig, &mate, "It lands once ci is green.").await, Some(Some("merge".into())));

    let plain = api::asked_by(Some(caller), Arc::clone(&rig.fleet).join_talk(JoinTalk { item: None })).await.expect("joined");
    assert_eq!(plain.hosted.as_ref().and_then(|hosted| hosted.talk.as_deref()), Some(""), "the plain conversation");
    rig.stand_in.finishes(at, "Morning.");
    eventually(|| async { talk_of(&rig, &mate, "Morning.").await.is_some() }).await;
    assert_eq!(talk_of(&rig, &mate, "Morning.").await, Some(Some(String::new())));
}

#[tokio::test]
async fn join_talk_is_the_first_mates_alone_and_names_an_item_on_its_list() {
    let (rig, _mate, caller) = a_first_mate().await;
    let unknown = api::asked_by(Some(caller), Arc::clone(&rig.fleet).join_talk(JoinTalk { item: Some("nope".into()) })).await.expect_err("not on its list");
    assert_eq!(code(unknown), ipc::TALK_ITEM_UNKNOWN);
    let bridge = Arc::clone(&rig.fleet).join_talk(JoinTalk { item: None }).await.expect_err("no first mate is calling");
    assert_eq!(code(bridge), fleet::project_session::NOT_THE_OPERATOR);
}
