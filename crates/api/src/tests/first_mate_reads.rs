//! The narrower answers a first mate reads by default: `get_vitals?summary=true` and `list_issues` with `state`, `q`
//! and `limit`. **Narrowed in the answer, never in what Fleet holds**, so Bridge's whole list is unchanged. Which
//! defaults a first mate gets is Fleet's: `fleet::project_session::defaults`.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use tower::ServiceExt;

use crate::issues::{narrowed, Refresh};
use crate::tests::fake::FakeDaemon;
use crate::tests::shapes::run_id;
use crate::{router, Broadcaster, Served};

async fn vitals(uri: &str) -> ipc::Vitals {
    let events = Broadcaster::new();
    let app: Router = router(Served::by(FakeDaemon::new(events.clone()), run_id(), events));
    let request = Request::builder().method("GET").uri(uri).body(Body::empty()).expect("a request");
    let response = app.oneshot(request).await.expect("an answer");
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.expect("a body").to_bytes();
    ipc::decode("vitals", &body).expect("vitals")
}

#[tokio::test]
async fn a_vitals_summary_is_the_newest_reading_and_the_gate_alone() {
    let whole = vitals("/vitals").await;
    assert_eq!(whole.readings.len(), 2, "the fake reads two");
    assert!(!whole.limits.is_empty());

    let summary = vitals("/vitals?span=15m&summary=true").await;
    assert_eq!(summary.readings.iter().map(|one| one.at_ms).collect::<Vec<_>>(), vec![2], "the newest alone");
    assert_eq!(summary.readings[0].load1, Some(3.5));
    assert!(summary.limits.is_empty() && summary.changes.is_empty(), "{summary:?}");
    assert_eq!((summary.gate, summary.cores), (whole.gate, whole.cores), "the verdict and the machine's size stay");
}

fn issue(reference: &str, title: &str, state: &str, labels: &[&str]) -> String {
    let labels = labels.iter().map(|one| format!("\"{one}\"")).collect::<Vec<_>>().join(",");
    format!(
        r#"{{"reference":"{reference}","title":"{title}","url":"u","labels":[{labels}],"assignees":[],"updated_at":"2026-12-03T00:00:00Z","excerpt":"","linked_pull_request":false,"state":"{state}","fields":[],"holders":[]}}"#
    )
}

fn listed() -> ipc::IssueList {
    let issues = [issue("#1", "Tabs jump", "open", &[]), issue("#2", "Tabs lose focus", "closed", &[]), issue("#3", "Menu", "open", &["tabs"]), issue("#4", "Menu bar", "open", &[])];
    let json = format!(r#"{{"manifest_id":"m","fetched_at":"2026-12-03T00:00:00Z","issues":[{}]}}"#, issues.join(","));
    ipc::decode("issues", json.as_bytes()).expect("a list")
}

fn references(list: &ipc::IssueList) -> Vec<&str> {
    list.issues.iter().map(|one| one.reference.as_str()).collect()
}

#[test]
fn an_issue_list_is_narrowed_by_state_words_and_limit_and_says_how_many_were_left_out() {
    let all = narrowed(listed(), &Refresh::default());
    assert_eq!((references(&all), all.left_out), (vec!["#1", "#2", "#3", "#4"], None), "nothing asked, nothing narrowed");

    let open = narrowed(listed(), &Refresh { state: Some(ipc::IssueState::Open), ..Refresh::default() });
    assert_eq!(references(&open), vec!["#1", "#3", "#4"]);

    let tabs = narrowed(listed(), &Refresh { q: Some(" TABS ".into()), state: Some(ipc::IssueState::Open), ..Refresh::default() });
    assert_eq!(references(&tabs), vec!["#1", "#3"], "a title or a label, any case");

    let capped = narrowed(listed(), &Refresh { limit: Some(1), state: Some(ipc::IssueState::Open), ..Refresh::default() });
    assert_eq!((references(&capped), capped.left_out), (vec!["#1"], Some(2)));
}
