//! A UAT session asks him before it changes its round's environment: **a run of an allowed command asks every time
//! and runs only on his Allow; a request that writes asks once a session and is let through for the rest of it; a
//! read and a Job that is no session never ask.** Each command run and each write sent is logged on the round, and
//! the session says how it put each back. armada-90r5.3.
//!
//! Hermetic: the sender and the shell are [`fleet_support::uat_set_up`]'s, so no socket opens and no process starts.

use std::sync::Arc;

use api::{Features, Requests};
use ipc::{RecordEnvironmentChange, RequestBy, RequestToSend, RunAllowedCommand, SendRequest, SessionId, SignOffUatRound, WaitingSource};

use fleet_support::session_host::eventually;
use fleet_support::uat_set_up::{a_session, items, pressed, printed, uat, Uat};

const RESET: &str = "./scripts/reset-db --staging";

fn run(name: &str, job: &SessionId) -> RunAllowedCommand {
    RunAllowedCommand { name: name.to_string(), session_id: Some(job.clone()) }
}

/// A request of the Job's own to staging.
fn own(method: &str, url: &str, job: &SessionId) -> SendRequest {
    SendRequest {
        session_id: Some(job.clone()),
        repository: None,
        request: RequestToSend::Own { method: method.to_string(), url: url.to_string(), collection: None },
        environment: Some("staging".to_string()),
        headers: Vec::new(),
        body: None,
        body_file: None,
        body_inline: true,
        pick: None,
    }
}

async fn told(uat: &Uat, job: &SessionId, words: &str) {
    eventually(|| async { uat.rig.stand_in.process_of(job.as_str()).is_some_and(|process| process.sent.lock().unwrap().iter().any(|one| one.contains(words))) }).await;
}

async fn send(uat: &Uat, send: SendRequest) -> Result<ipc::RequestSent, api::Refusal> {
    Arc::clone(&uat.rig.fleet).send_request(None, RequestBy::Agent, send).await
}

#[tokio::test]
async fn an_allowed_command_asks_runs_once_on_his_allow_and_is_logged_on_the_round() {
    let uat = uat();
    let (round, job, _) = a_session(&uat).await;
    uat.shell.prints.lock().unwrap().insert(RESET.to_string(), printed("dropped 3 tables\nseeded\n"));

    let asked = uat.rig.fleet.run_allowed_command(None, run("reset-db", &job)).await.expect("asked");
    assert_eq!(asked.round, round.id);
    let asks = items(&uat.rig, &job, WaitingSource::UatCommand).await;
    let [ask] = &asks[..] else { panic!("one ask: {asks:?}") };
    assert_eq!((ask.id.as_str(), ask.text.as_str()), (asked.item.as_str(), "Run reset-db against staging?"));
    let labels: Vec<&str> = ask.options.iter().map(|one| one.label.as_str()).collect();
    assert_eq!(labels, ["Allow", "Refuse"]);
    assert!(ask.options[0].description.as_deref().is_some_and(|one| one.contains(RESET)), "the command is shown: {:?}", ask.options[0]);
    assert!(uat.shell.ran.lock().unwrap().is_empty(), "nothing runs before he allows it");

    pressed(&uat.rig, &job, &ask.id, 0).await.expect("allowed");
    told(&uat, &job, "dropped 3 tables").await;
    assert_eq!(*uat.shell.ran.lock().unwrap(), [RESET.to_string()], "it ran once");
    let changes = uat.rig.fleet.get_uat_round(None, round.id.clone()).await.expect("read").changes;
    let [change] = &changes[..] else { panic!("one change: {changes:?}") };
    assert_eq!((change.session.clone(), change.what.as_str(), change.ran.as_deref()), (job.clone(), RESET, Some("reset-db")));
    assert!(items(&uat.rig, &job, WaitingSource::UatCommand).await.is_empty(), "settled");
    assert!(pressed(&uat.rig, &job, &ask.id, 0).await.is_err(), "a second answer finds it settled");

    uat.rig.fleet.run_allowed_command(None, run("reset-db", &job)).await.expect("asked again");
    assert_eq!(items(&uat.rig, &job, WaitingSource::UatCommand).await.len(), 1, "each run asks again");
    assert_eq!(uat.shell.ran.lock().unwrap().len(), 1);

    let unknown = uat.rig.fleet.run_allowed_command(None, run("drop-everything", &job)).await.expect_err("not allowed");
    assert_eq!(unknown.error().code, "fleet.uat_command_unknown");
}

#[tokio::test]
async fn a_refused_command_runs_nothing_and_a_job_that_is_no_session_cannot_ask() {
    let uat = uat();
    let (round, job, other) = a_session(&uat).await;
    uat.rig.fleet.run_allowed_command(None, run("reset-db", &job)).await.expect("asked");
    let ask = items(&uat.rig, &job, WaitingSource::UatCommand).await.remove(0);

    pressed(&uat.rig, &job, &ask.id, 1).await.expect("refused");
    told(&uat, &job, "refused to run `reset-db` against staging").await;
    assert!(uat.shell.ran.lock().unwrap().is_empty(), "nothing ran");
    assert!(uat.rig.fleet.get_uat_round(None, round.id.clone()).await.expect("read").changes.is_empty(), "nothing is logged");

    let by_other = uat.rig.fleet.run_allowed_command(None, run("reset-db", &other)).await.expect_err("refused");
    assert_eq!(by_other.error().code, "fleet.uat_session_not_running");
}

#[tokio::test]
async fn a_write_asks_once_a_session_and_a_read_or_a_job_that_is_no_session_never_asks() {
    let uat = uat();
    let (round, job, other) = a_session(&uat).await;
    let orders = "https://shop.staging.test/api/orders";

    let refused = send(&uat, own("POST", orders, &job)).await.expect_err("asked first");
    assert_eq!(refused.error().code, "fleet.uat_write_unallowed");
    assert!(uat.sites.0.lock().unwrap().is_empty(), "nothing was sent");
    let asks = items(&uat.rig, &job, WaitingSource::UatWrite).await;
    let [ask] = &asks[..] else { panic!("one ask: {asks:?}") };
    assert_eq!(ask.text, format!("Send POST {orders} to staging during this session?"));
    send(&uat, own("POST", orders, &job)).await.expect_err("still asked");
    assert_eq!(items(&uat.rig, &job, WaitingSource::UatWrite).await.len(), 1, "asked once");

    pressed(&uat.rig, &job, &ask.id, 0).await.expect("allowed");
    told(&uat, &job, "for the rest of this session").await;
    let sent = send(&uat, own("POST", orders, &job)).await.expect("sent");
    assert!(sent.note.as_deref().is_some_and(|one| one.contains("record_environment_change")), "{:?}", sent.note);
    send(&uat, own("POST", orders, &job)).await.expect("sent again, unasked");
    assert_eq!(uat.sites.0.lock().unwrap().len(), 2);
    let changes = uat.rig.fleet.get_uat_round(None, round.id.clone()).await.expect("read").changes;
    let logged: Vec<(&str, Option<&str>)> = changes.iter().map(|one| (one.what.as_str(), one.ran.as_deref())).collect();
    assert_eq!(logged, [(format!("POST {orders}").as_str(), None), (format!("POST {orders}").as_str(), None)], "every write sent is logged");

    let another = send(&uat, own("DELETE", "https://shop.staging.test/api/orders/7", &job)).await.expect_err("a different request");
    assert_eq!(another.error().code, "fleet.uat_write_unallowed");
    assert_eq!(items(&uat.rig, &job, WaitingSource::UatWrite).await.len(), 1, "asks again");

    let mut unnamed = own("PUT", "https://SHOP.staging.test:443/api/carts/2", &job);
    unnamed.environment = None;
    let unnamed = send(&uat, unnamed).await.expect_err("an address on one of the round's sites asks, its environment unnamed");
    assert_eq!(unnamed.error().code, "fleet.uat_write_unallowed");
    assert_eq!(items(&uat.rig, &job, WaitingSource::UatWrite).await.len(), 2, "asked for it");

    send(&uat, own("GET", orders, &job)).await.expect("a read never asks");
    send(&uat, own("POST", orders, &other)).await.expect("a Job that is no session never asks");
    assert!(items(&uat.rig, &other, WaitingSource::UatWrite).await.is_empty());
    assert_eq!(uat.sites.0.lock().unwrap().len(), 4);
    assert_eq!(uat.rig.fleet.get_uat_round(None, round.id.clone()).await.expect("read").changes.len(), 2, "only the session's writes are the round's");
}

#[tokio::test]
async fn a_session_says_how_a_change_was_put_back_until_the_round_is_signed_off() {
    let uat = uat();
    let (round, job, other) = a_session(&uat).await;
    let orders = "https://shop.staging.test/api/orders";
    send(&uat, own("POST", orders, &job)).await.expect_err("asked first");
    let ask = items(&uat.rig, &job, WaitingSource::UatWrite).await.remove(0);
    pressed(&uat.rig, &job, &ask.id, 0).await.expect("allowed");
    send(&uat, own("POST", orders, &job)).await.expect("sent");
    let logged = uat.rig.fleet.get_uat_round(None, round.id.clone()).await.expect("read").changes[0].id;

    let put_back = RecordEnvironmentChange { round: round.id.clone(), change: Some(logged), what: String::new(), put_back: "Deleted order 7".to_string(), session_id: Some(job.clone()) };
    uat.rig.fleet.record_environment_change(None, put_back.clone()).await.expect("kept");
    let own_change = RecordEnvironmentChange { change: None, what: "Cleared the cache by hand".to_string(), put_back: "It refills itself".to_string(), ..put_back.clone() };
    let after = uat.rig.fleet.record_environment_change(None, own_change).await.expect("kept");
    let said: Vec<(&str, &str)> = after.changes.iter().map(|one| (one.what.as_str(), one.put_back.as_str())).collect();
    assert_eq!(said, [(format!("POST {orders}").as_str(), "Deleted order 7"), ("Cleared the cache by hand", "It refills itself")]);
    assert_eq!(uat.rig.fleet.get_uat_round(None, round.id.clone()).await.expect("read").changes, after.changes, "kept as answered");

    let unknown = RecordEnvironmentChange { change: Some(logged + 100), ..put_back.clone() };
    assert_eq!(uat.rig.fleet.record_environment_change(None, unknown).await.expect_err("refused").error().code, "fleet.uat_change_unknown");
    let by_other = RecordEnvironmentChange { session_id: Some(other), ..put_back.clone() };
    assert_eq!(uat.rig.fleet.record_environment_change(None, by_other).await.expect_err("refused").error().code, "fleet.uat_session_not_running");

    // Signed off once its one case is waived: nothing of the round changes after.
    let case = after.cases[0].case.clone();
    uat.rig.fleet.waive_round_case(None, ipc::WaiveRoundCase { round: round.id.clone(), case, reason: "Covered by hand".to_string() }).await.expect("waived");
    uat.rig.fleet.sign_off_uat_round(None, SignOffUatRound { round: round.id.clone() }).await.expect("signed off");
    assert_eq!(uat.rig.fleet.record_environment_change(None, put_back).await.expect_err("frozen").error().code, "fleet.uat_round_signed_off");
    let after_sign_off = send(&uat, own("POST", "https://shop.staging.test/api/refunds", &job)).await;
    assert!(after_sign_off.is_ok(), "a signed-off round asks nothing more: {after_sign_off:?}");
}
