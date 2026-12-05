//! Standing rules' three routes over the router: each is served at its path and answers its wire type.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use ipc::{StandingRuleView, StandingRules};
use tower::ServiceExt;

use crate::tests::fake::FakeDaemon;
use crate::tests::shapes::run_id;
use crate::{router, Broadcaster, Served};

fn wired() -> Router {
    let events = Broadcaster::new();
    router(Served::by(FakeDaemon::new(events.clone()), run_id(), events))
}

async fn call(app: &Router, method: &str, uri: &str, body: &str) -> (StatusCode, Vec<u8>) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .expect("a well-formed request");
    let response = app.clone().oneshot(request).await.expect("an answer");
    let status = response.status();
    let bytes = response.into_body().collect().await.expect("a body").to_bytes();
    (status, bytes.to_vec())
}

#[tokio::test]
async fn each_standing_rule_route_is_served_and_answers_its_wire_type() {
    let app = wired();
    let (status, body) = call(&app, "POST", "/standing_rules", r#"{"text":"Commit often."}"#).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ipc::decode::<StandingRuleView>("a rule", &body).expect("decodes").text, "Commit often.");
    let (status, body) = call(&app, "POST", "/standing_rules/retire", r#"{"id":"r1"}"#).await;
    assert_eq!(status, StatusCode::OK);
    assert!(ipc::decode::<StandingRuleView>("a rule", &body).expect("decodes").retired_at.is_some());
    let (status, body) = call(&app, "GET", "/standing_rules", "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ipc::decode::<StandingRules>("rules", &body).expect("decodes").rules.len(), 1);
}

#[tokio::test]
async fn a_standing_rule_body_the_wire_does_not_hold_is_a_400() {
    let app = wired();
    assert_eq!(call(&app, "POST", "/standing_rules", "{}").await.0, StatusCode::BAD_REQUEST);
    assert_eq!(call(&app, "POST", "/standing_rules/retire", "{}").await.0, StatusCode::BAD_REQUEST);
}
