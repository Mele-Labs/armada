//! A pull request by repository and number, over the routes. What each read and act does is
//! Fleet's (`fleet::tests::pull_requesting`, `fleet::tests::pull_refreshing`); this holds the
//! route and the wire.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use ipc::PullRequestState;
use tower::ServiceExt;

use crate::tests::fake::FakeDaemon;
use crate::tests::shapes::run_id;
use crate::{router, Broadcaster, Served};

fn wired() -> Router {
    let events = Broadcaster::new();
    let daemon = Arc::new(FakeDaemon::new(events.clone()));
    router(Served::sharing(daemon, run_id(), events))
}

async fn call(app: &Router, method: &str, uri: &str) -> (StatusCode, Vec<u8>) {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(uri)
                .body(Body::empty())
                .expect("a well-formed request"),
        )
        .await
        .expect("the router answers");
    let status = response.status();
    let body = response.into_body().collect().await.expect("a body").to_bytes().to_vec();
    (status, body)
}

#[tokio::test]
async fn a_refresh_is_a_post_on_the_pull_request_and_answers_its_state() {
    let app = wired();
    let (status, body) = call(&app, "POST", "/pull_requests/armada/7/refresh").await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    let state: PullRequestState = ipc::decode("a pull request", &body).expect("a pull request");
    assert_eq!((state.manifest_id.as_str(), state.number), ("armada", 7));

    let (status, _) = call(&app, "GET", "/pull_requests/armada/7/refresh").await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED, "a command is never a GET");
}

#[tokio::test]
async fn one_commits_files_are_a_get_by_repository_number_and_commit_in_the_patches_shape() {
    let app = wired();
    let (status, body) = call(&app, "GET", "/pull_request_commit_patches/armada/7/3f9c1d2").await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    let patches: ipc::PullRequestFilePatches = ipc::decode("a commit's files", &body).expect("the patches shape");
    let file = &patches.files[0];
    assert_eq!((file.manifest_id.as_str(), file.number, file.path.as_str()), ("armada", 7, "3f9c1d2.rs"));
}

#[tokio::test]
async fn a_file_whole_is_a_get_by_repository_number_path_and_side() {
    let app = wired();
    let (status, body) = call(&app, "GET", "/pull_request_file_contents/armada/7?path=docs/a.md&side=base").await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    let file: ipc::RepositoryFile = ipc::decode("a file whole", &body).expect("a repository file");
    assert_eq!(
        file,
        ipc::RepositoryFile::Text { text: "docs/a.md at Base".into(), media_type: "text/plain".into() }
    );

    let (status, _) = call(&app, "GET", "/pull_request_file_contents/armada/7?path=a.md&side=middle").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "a side is head or base");
    let (status, _) = call(&app, "GET", "/pull_request_file_contents/armada/7?side=head").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "a path is asked for");
}

async fn post_json(app: &Router, uri: &str, body: &str) -> (StatusCode, Vec<u8>) {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(uri)
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .expect("a well-formed request"),
        )
        .await
        .expect("the router answers");
    let status = response.status();
    let body = response.into_body().collect().await.expect("a body").to_bytes().to_vec();
    (status, body)
}

#[tokio::test]
async fn ignoring_a_pull_request_answers_when_and_stopping_answers_the_body_as_sent() {
    let app = wired();
    let (status, body) = post_json(&app, "/pull_request_ignored/armada", r#"{"number":7}"#).await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    let ignored: ipc::PullIgnored = ipc::decode("an ignore", &body).expect("the ignored shape");
    assert_eq!(ignored.number, 7);
    assert!(!ignored.at.is_empty());

    let (status, body) = post_json(&app, "/pull_request_ignored/armada/unignore", r#"{"number":7}"#).await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    let echoed: ipc::IgnorePull = ipc::decode("an unignore", &body).expect("the body as sent");
    assert_eq!(echoed.number, 7);

    let (status, _) = post_json(&app, "/pull_request_ignored/armada", r#"{"number":"seven"}"#).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "a body that does not decode is a 400");
}
