//! A Job's map as the phone reads it: a child Job the phone does not see goes, with everything nested below it and
//! every wait that names one of them, while Bridge still reads the whole map (armada-e6oe).

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use ipc::JobMap;
use tower::ServiceExt;

use crate::tests::fake::{FakeDaemon, THE_UNSHARED_JOB};
use crate::tests::shapes::run_id;
use crate::{router, Broadcaster, Served};

fn wired() -> Router {
    let events = Broadcaster::new();
    router(Served::by(FakeDaemon::new(events.clone()), run_id(), events))
}

async fn map(app: &Router, job: &str, phone: bool) -> JobMap {
    let mut request = Request::builder().method("GET").uri(format!("/sessions/job_map?session_id={job}"));
    if phone {
        request = request.header(crate::CALLER_HEADER, crate::PHONE);
    }
    let response = app.clone().oneshot(request.body(Body::empty()).expect("a well-formed request")).await.expect("an answer");
    let status = response.status();
    let bytes = response.into_body().collect().await.expect("a body").to_bytes();
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&bytes));
    ipc::decode("a Job map", &bytes).expect("decodes")
}

fn ids(map: &JobMap) -> Vec<&str> {
    map.nodes.iter().map(|node| node.id.as_str()).collect()
}

fn edges(map: &JobMap) -> Vec<(&str, &str)> {
    map.edges.iter().map(|edge| (edge.from.as_str(), edge.to.as_str())).collect()
}

#[tokio::test]
async fn the_phone_reads_no_child_job_it_does_not_see_nor_anything_below_it() {
    let app = wired();

    let bridge = map(&app, "01PARENT", false).await;
    assert_eq!(ids(&bridge), ["01KID", THE_UNSHARED_JOB, "01GRANDKID", "plan:01UNSHARED:g1"]);

    let phone = map(&app, "01PARENT", true).await;
    assert_eq!(ids(&phone), ["01KID"], "the unshared Job, its child and its plan group are cut");
    assert_eq!(edges(&phone), [("01PARENT", "01KID")], "no wait names a node that went");
}

#[tokio::test]
async fn the_phone_asking_for_the_map_of_a_job_it_does_not_see_reads_nothing_below_it() {
    let app = wired();

    assert_eq!(ids(&map(&app, THE_UNSHARED_JOB, false).await), ["01GRANDKID"]);

    let phone = map(&app, THE_UNSHARED_JOB, true).await;
    assert!(phone.nodes.is_empty() && phone.edges.is_empty(), "{:?}", ids(&phone));
}
