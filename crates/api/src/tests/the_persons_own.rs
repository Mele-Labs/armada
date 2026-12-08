//! The routes that are the person's alone, called from inside a Job around the door: refused in
//! one sentence and nothing written, while the same call from outside any Job is answered.

use std::net::SocketAddr;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use ipc::{SettingsList, WireError};
use tower::ServiceExt;

use crate::callers::{the_persons, A_JOBS_CALL, THE_PERSONS_OWN};
use crate::tests::fake::FakeDaemon;
use crate::tests::shapes::run_id;
use crate::{router, Broadcaster, Served};

/// The port a planted Job calls from, and one no Job holds, as Bridge's is.
const JOB: u16 = 53000;
const BRIDGE: u16 = 53001;
const GATEWAY: u16 = 53002;

const TURNING_THE_OPERATOR_ON: &str = r#"{"changes":{"limits.dronesAtOnce":3}}"#;

fn wired() -> Router {
    let events = Broadcaster::new();
    let daemon = FakeDaemon::new(events.clone());
    *daemon.session_on.lock().expect("not poisoned") = Some(JOB);
    router(Served::by(daemon, run_id(), events))
}

async fn call(app: &Router, method: &str, uri: &str, port: u16, body: &str) -> (StatusCode, Vec<u8>) {
    let peer: SocketAddr = format!("127.0.0.1:{port}").parse().expect("an address");
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        // What Job `8fd49e7c`'s call could have said, and what decides nothing.
        .header(crate::acting::CALLER_HEADER, crate::acting::BRIDGE)
        .extension(axum::extract::ConnectInfo(peer))
        .body(Body::from(body.to_string()))
        .expect("a well-formed request");
    let response = app.clone().oneshot(request).await.expect("an answer");
    let status = response.status();
    let bytes = response.into_body().collect().await.expect("a body").to_bytes();
    (status, bytes.to_vec())
}

#[tokio::test]
async fn a_jobs_settings_save_is_refused_and_nothing_is_written() {
    let app = wired();
    let (status, body) = call(&app, "POST", "/settings/save", JOB, TURNING_THE_OPERATOR_ON).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let refused: WireError = ipc::decode("a refusal", &body).expect("decodes");
    assert_eq!(refused.code, A_JOBS_CALL);
    assert_eq!(
        refused.message,
        "`save_settings` is refused to a Job: only the person changes settings, from Bridge"
    );

    let (_, body) = call(&app, "GET", "/settings", BRIDGE, "").await;
    let read: SettingsList = ipc::decode("settings", &body).expect("decodes");
    assert_eq!(read.settings[0].saved, None, "the refused save wrote nothing");
}

#[tokio::test]
async fn the_same_save_from_outside_any_job_is_answered() {
    let app = wired();
    let (status, _) = call(&app, "POST", "/settings/save", BRIDGE, TURNING_THE_OPERATOR_ON).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn a_job_still_reads_the_settings() {
    let app = wired();
    let (status, _) = call(&app, "GET", "/settings", JOB, "").await;
    assert_eq!(status, StatusCode::OK);
}

/// Putting an ask off for later is his say on what he sees first: a Job's call is refused before the handler, and
/// Bridge's reaches it.
#[tokio::test]
async fn a_job_cannot_put_an_ask_off_for_later_and_bridge_can() {
    let app = wired();
    let body = ipc::encode(&ipc::LaterWaiting { session_id: ipc::SessionId::carried("s-1"), id: "merge".into() }).expect("encodes");
    let (status, refused) = call(&app, "POST", "/sessions/waiting/later", JOB, &body).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let refused: WireError = ipc::decode("a refusal", &refused).expect("decodes");
    assert_eq!(refused.code, A_JOBS_CALL);
    assert_eq!(refused.message, "`later_waiting` is refused to a Job: only the person puts an ask off for later, from Bridge");

    let (status, answered) = call(&app, "POST", "/sessions/waiting/later", BRIDGE, &body).await;
    let answered: WireError = ipc::decode("the fake's refusal", &answered).expect("decodes");
    assert_eq!(answered.code, "fake.no_hosted_sessions", "{status}: Bridge's call reaches the handler");
}

#[tokio::test]
async fn a_job_cannot_change_the_slot_pool() {
    let app = wired();
    let (status, body) = call(&app, "POST", "/worktrees/slots", JOB, r#"{"size":2}"#).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let refused: WireError = ipc::decode("a refusal", &body).expect("decodes");
    assert!(refused.message.contains("only the person changes the slot pool"), "{}", refused.message);
}

#[tokio::test]
async fn a_job_cannot_keep_the_feature_catalog_and_bridge_can() {
    let app = wired();
    let upsert = ipc::encode(&ipc::UpsertFeatures { project: "p".into(), areas: Vec::new(), features: Vec::new() }).expect("encodes");
    let change = ipc::encode(&ipc::ChangeFeature { project: "p".into(), feature: "f".into(), into: None, slug: None, title: Some("T".into()), area: None, why: None }).expect("encodes");
    let area = ipc::encode(&ipc::ChangeArea { project: "p".into(), area: "a".into(), change: ipc::AreaChange::Make { title: "A".into() }, why: None }).expect("encodes");
    let reject = ipc::encode(&ipc::RejectInCatalog {
        project: "p".into(),
        reject: ipc::CatalogReject::NotTogether,
        features: vec!["f".into(), "g".into()],
        areas: Vec::new(),
        paths: Vec::new(),
        why: None,
    })
    .expect("encodes");
    let rule = ipc::encode(&ipc::DropCatalogRule { project: "p".into(), rule: "r-1".into() }).expect("encodes");
    let retire = ipc::encode(&ipc::AnswerRetire { project: "p".into(), slug: "f".into(), retire: false }).expect("encodes");
    let check = ipc::encode(&ipc::CheckDocs { project: "p".into(), slug: "f".into() }).expect("encodes");
    let flag = ipc::encode(&ipc::DocFlag { project: "p".into(), slug: "f".into(), target: "docs/a.md".into() }).expect("encodes");
    let draft = ipc::encode(&ipc::DraftModules { project: "p".into() }).expect("encodes");
    let docs = [("/features/docs/check", check), ("/features/docs/dismiss", flag.clone()), ("/features/docs/job", flag), ("/features/start/draft", draft)];
    let rules = [("/features/areas/change", area), ("/features/reject", reject), ("/features/rules/drop", rule)];
    for (uri, body) in [("/features/upsert", upsert), ("/features/change", change), ("/features/retire", retire)].into_iter().chain(docs).chain(rules) {
        let (status, refused) = call(&app, "POST", uri, JOB, &body).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{uri} from a Job");
        let refused: WireError = ipc::decode("a refusal", &refused).expect("decodes");
        assert_eq!(refused.code, A_JOBS_CALL);
        assert!(refused.message.ends_with("is refused to a Job: only the person keeps the feature catalog, from Bridge"), "{}", refused.message);

        let (status, _) = call(&app, "POST", uri, BRIDGE, &body).await;
        assert_eq!(status, StatusCode::OK, "{uri} from Bridge");
    }
}

/// The routes another Mac's rows and claims come in on, each with a body the fake takes.
fn handing_in_another_macs_rows() -> Vec<(&'static str, &'static str, String)> {
    let event = ipc::OtherMacEvent {
        mac: "mac-work".into(),
        event: ipc::Event::ProjectsChanged(ipc::Projects { projects: Vec::new(), loose: Vec::new(), left_out: Vec::new(), left_behind: Vec::new() }),
    };
    vec![
        ("PUT", "/other_macs/sessions", r#"{"mac":"mac-work","sessions":[]}"#.to_string()),
        ("PUT", "/other_macs/bug_reports", r#"{"mac":"mac-work","reports":[]}"#.to_string()),
        ("PUT", "/other_macs/preview_offers", r#"{"mac":"mac-work","offers":[]}"#.to_string()),
        ("PUT", "/other_macs/kit", r#"{"mac":"mac-work","kit":{"kinds":[]}}"#.to_string()),
        ("PUT", "/other_macs/home_layout", r#"{"mac":"mac-work","home":{}}"#.to_string()),
        ("POST", "/other_macs/event", ipc::encode(&event).expect("encodes")),
        ("POST", "/other_macs/forget", r#"{"mac":"mac-work"}"#.to_string()),
        ("PUT", "/other_macs/claims", r#"{"claims":[]}"#.to_string()),
    ]
}

#[tokio::test]
async fn a_job_cannot_hand_fleet_another_macs_rows_and_the_gateway_can() {
    let app = wired();
    for (method, uri, body) in handing_in_another_macs_rows() {
        let (status, refused) = call(&app, method, uri, JOB, &body).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method} {uri} from a Job");
        let refused: WireError = ipc::decode("a refusal", &refused).expect("decodes");
        assert_eq!(refused.code, A_JOBS_CALL);
        assert!(
            refused.message.ends_with("is refused to a Job: only the person pairs his other Macs, from Bridge"),
            "{}",
            refused.message
        );

        // The Gateway runs in Fleet's own process, which no Job holds, and says it is the phone.
        let peer: SocketAddr = format!("127.0.0.1:{GATEWAY}").parse().expect("an address");
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .header(crate::acting::CALLER_HEADER, crate::acting::PHONE)
            .extension(axum::extract::ConnectInfo(peer))
            .body(Body::from(body))
            .expect("a well-formed request");
        let answered = app.clone().oneshot(request).await.expect("an answer");
        assert_eq!(answered.status(), StatusCode::OK, "{method} {uri} from the Gateway");
    }
}

/// A name the table holds that no route serves would refuse nothing, silently.
#[test]
fn every_act_the_person_keeps_is_a_route_fleet_serves() {
    for (operation, _) in THE_PERSONS_OWN {
        let route = crate::SERVED
            .iter()
            .find(|route| route.operation == *operation)
            .unwrap_or_else(|| panic!("`{operation}` is not served"));
        assert_ne!(route.method, "GET", "`{operation}` is a write");
        assert_eq!(the_persons(route.method, route.path).map(|(name, _)| name), Some(*operation));
    }
}

/// **Undoing an act of the first mate is the person's**: a call from inside a Job is refused, so neither a Job nor the
/// first mate's own shell undoes a record that is about it. The same call from outside any Job is answered.
#[tokio::test]
async fn a_jobs_undo_of_an_act_of_the_first_mate_is_refused_and_the_persons_is_answered() {
    let app = wired();
    let uri = "/projects/project/alpha/first_mate/acts/a1/undo";

    let (status, body) = call(&app, "POST", uri, JOB, "{}").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let refused: WireError = ipc::decode("a refusal", &body).expect("decodes");
    assert_eq!(refused.code, A_JOBS_CALL);
    assert!(refused.message.starts_with("`undo_first_mate_act` is refused to a Job"), "{}", refused.message);

    let (status, _) = call(&app, "POST", uri, BRIDGE, "{}").await;
    assert_eq!(status, StatusCode::OK);
}

/// **The examples the first mate writes do not open its contract.** A save of the contract with nights in it is still
/// refused to a Job, and the route the examples are written on is not the person's own, so it is no way round.
#[tokio::test]
async fn writing_brings_examples_does_not_open_the_contract_to_a_job() {
    let app = wired();
    let contract = "/projects/project/alpha/first_mate";
    let examples = "/projects/project/alpha/first_mate/brings_examples";

    let (status, body) = call(&app, "POST", contract, JOB, r#"{"nights":{"pause_at":{"at":"22:00"}}}"#).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let refused: WireError = ipc::decode("a refusal", &body).expect("decodes");
    assert!(refused.message.starts_with("`save_first_mate` is refused to a Job"), "{}", refused.message);

    // The table is read by a route's template, as the layer reads the matched path.
    assert_eq!(the_persons("POST", "/projects/project/:project/first_mate").map(|(name, _)| name), Some("save_first_mate"));
    assert_eq!(the_persons("POST", "/projects/project/:project/first_mate/brings_examples"), None, "the examples are not the person's own");
    let (status, _) = call(&app, "POST", examples, JOB, r#"{"line":"ui","would_bring":"a new screen","would_not":"a rename"}"#).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = call(&app, "POST", contract, JOB, r#"{"nights":"keep_running"}"#).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "still refused after the examples were written");
}

/// **What the train carries is his**: a Job's call to switch a car off is refused before the handler, and Bridge's
/// reaches it.
#[tokio::test]
async fn a_job_cannot_switch_a_car_off_the_train_and_bridge_can() {
    let app = wired();
    let body = ipc::encode(&ipc::SwitchOffCar { branch: "armada/one".into() }).expect("encodes");
    let (status, refused) = call(&app, "POST", "/fleet/build/train/switch_off", JOB, &body).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let refused: WireError = ipc::decode("a refusal", &refused).expect("decodes");
    assert_eq!(refused.code, A_JOBS_CALL);
    assert_eq!(refused.message, "`switch_off_car` is refused to a Job: only the person switches a car off the train, from Bridge");

    let (status, _) = call(&app, "POST", "/fleet/build/train/switch_off", BRIDGE, &body).await;
    assert_eq!(status, StatusCode::OK);
}
