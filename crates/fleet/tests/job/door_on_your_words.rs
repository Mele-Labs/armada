//! The agent door in front of a real Fleet, with a Job on your words placed by its
//! connection: what it is listed, and that no other caller is listed the same. `#941`.
//!
//! **The placement is planted, and the rule is not.** Which process holds a
//! socket is `fleet_support::peer`'s, against the kernel; here `fleet::on_your_words::may`
//! and the door meet over the real router. The session is a hosted Job started on your words
//! (`on_your_words_job`), running as a stand-in process.

#[allow(unused_imports)]
use crate::on_your_words_job::RigOnYourWordsJob;
use std::net::SocketAddr;

use axum::body::Body;
use axum::http::Request;
use axum::Router;
use http_body_util::BodyExt;
use ipc::RunId;
use testkit::FakeWorkProduct;
use tower::ServiceExt;

use fleet::daemon::Fleet;
use fleet_support::daemon::fittings;
use crate::on_your_words_job::with_a_job_on_your_words_running;
use fleet_support::peer::Placing;
use fleet::test_support::tmp::TempDir;

/// The pid the Job on your words runs as, and the port its relay calls from.
const SESSION: u32 = 4242;
const RELAY: u16 = 52000;
/// A port a person's own agent session calls from.
const SOMEONE: u16 = 52001;
/// The fixture's Manifest, named on the door as `armada mcp` names the one it stands in.
const STANDING_IN: &str = "01FIXTUREMANIFEST";

/// A Fleet hosting one Job on your words whose relay holds [`RELAY`], behind the router.
async fn served(home: &TempDir) -> Router {
    let mut fittings = fittings(home, FakeWorkProduct::changed(&[]));
    let peers = Placing::nothing();
    peers.holding(SESSION + 1, RELAY, fittings.host.port);
    peers.started(SESSION, SESSION + 1);
    peers.holding(9999, SOMEONE, fittings.host.port);
    fittings.peers = peers;
    let fleet = with_a_job_on_your_words_running(Fleet::assembled(fittings), SESSION).await;
    let events = fleet.events();
    api::router(api::Served::sharing(fleet, RunId::carried("01RUN"), events))
}

async fn from(app: &Router, port: u16, body: &str) -> String {
    let peer: SocketAddr = format!("127.0.0.1:{port}").parse().expect("an address");
    let request = Request::builder()
        .method("POST")
        .uri(api::door_within(STANDING_IN))
        .header("content-type", "application/json")
        .extension(axum::extract::ConnectInfo(peer))
        .body(Body::from(body.to_string()))
        .expect("a well-formed request");
    let response = app.clone().oneshot(request).await.expect("an answer");
    let body = response
        .into_body()
        .collect()
        .await
        .expect("a readable body")
        .to_bytes();
    String::from_utf8_lossy(&body).to_string()
}


const LISTING: &str = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}"#;

#[tokio::test]
async fn a_job_on_your_words_is_listed_its_acts() {
    let home = TempDir::new();
    let app = served(&home).await;

    let listed = from(&app, RELAY, LISTING).await;
    assert!(listed.contains("\"name\":\"tell_session\""), "{listed}");
}

/// **Only the session is narrowed.** A person's own agent session keeps what
/// it had, and is not offered what is a Job on your words' alone by calling from beside one.
#[tokio::test]
async fn any_other_caller_is_answered_as_it_was() {
    let home = TempDir::new();
    let app = served(&home).await;
    let listed = from(&app, SOMEONE, LISTING).await;
    assert!(!listed.contains("\"name\":\"tell_session\""), "{listed}");
}
