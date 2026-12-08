//! What an agent is told when it lists a project's features (armada-7oxr): a slug, a title and a line each, never the
//! health, Jobs and librarian Bridge draws beside them, which on a 95-feature catalog ran past the door's cap.

use axum::body::Body;
use axum::http::Request;
use http_body_util::BodyExt;
use serde::Deserialize;
use tower::ServiceExt;

use crate::tests::fake::FakeDaemon;
use crate::tests::shapes::run_id;
use crate::{router, Broadcaster, Served, DOOR_PATH};

fn app() -> axum::Router {
    let events = Broadcaster::new();
    router(Served::by(FakeDaemon::new(events.clone()), run_id(), events))
}

async fn body_of(app: &axum::Router, request: Request<Body>) -> String {
    let response = app.clone().oneshot(request).await.expect("the router answers");
    let bytes = response.into_body().collect().await.expect("a readable body").to_bytes();
    String::from_utf8_lossy(&bytes).to_string()
}

#[derive(Deserialize)]
struct Message {
    result: Outcome,
}

#[derive(Deserialize)]
struct Outcome {
    content: Vec<Block>,
}

#[derive(Deserialize)]
struct Block {
    text: String,
}

async fn listed(app: &axum::Router, arguments: &str) -> String {
    let request = Request::builder()
        .method("POST")
        .uri(DOOR_PATH)
        .header("content-type", "application/json")
        .body(Body::from(format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"list_features","arguments":{arguments}}}}}"#
        )))
        .expect("a well-formed request");
    let answered = body_of(app, request).await;
    let message: Message = ipc::decode("a tool answer", answered.as_bytes()).expect("JSON-RPC");
    message.result.content.into_iter().next().expect("text content").text
}

#[tokio::test]
async fn an_agent_lists_features_a_line_each() {
    let said = listed(&app(), r#"{"project":"p1","view":"full"}"#).await;
    let catalog: ipc::FeatureCatalog = ipc::decode("the catalog", said.as_bytes()).expect("a catalog, whole");
    assert_eq!(catalog.areas[0].features[0].slug, "voting-on-takes");
    assert_eq!(catalog.areas[0].features[0].summary, "Pick, rank or score a page's takes.");
    assert!(!said.contains("health") && !said.contains("librarian"), "the wide row got through: {said}");
}

/// Bridge sends no `view`, and is answered the whole library as before.
#[tokio::test]
async fn bridges_library_is_whole_as_it_was() {
    let request = Request::builder().uri("/features?project=p1").body(Body::empty()).expect("a request");
    let said = body_of(&app(), request).await;
    let _: ipc::FeatureLibrary = ipc::decode("the library", said.as_bytes()).expect("the whole library");
    assert!(said.contains("\"health\"") && said.contains("\"librarian\""), "{said}");
}
