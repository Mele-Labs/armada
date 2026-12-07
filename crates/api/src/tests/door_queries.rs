//! Every GET tool the door offers takes the query fields its route reads. The door's query table is written by hand,
//! and a route's query type is visible only to the compiler, so the router itself is asked: a field the type reads
//! refuses a second copy of itself, and a field the type needs is named when it is left out.

use std::collections::BTreeMap;

use axum::body::Body;
use axum::http::Request;
use axum::Router;
use http_body_util::BodyExt;
use tower::ServiceExt;

use crate::door::offered;
use crate::tests::fake::FakeDaemon;
use crate::tests::shapes::run_id;
use crate::{router, Broadcaster, Served};

/// Query fields a route reads that an agent is never offered: the scope the door stands in, the `list_sessions` and
/// `list_features` views it forces, and a workflow copy's place, which its operation documents leave to Bridge.
const NOT_OFFERED: &[(&str, &str)] = &[
    ("*", "manifest_id"),
    ("list_sessions", "view"),
    ("list_features", "view"),
    ("get_workflow", "of"),
    ("get_workflow", "project"),
    ("list_workflow_changes", "project"),
];

/// What axum's `Query` answers when the type refuses the query string.
const REFUSED: &str = "Failed to deserialize query string";

fn app() -> Router {
    let events = Broadcaster::new();
    router(Served::by(FakeDaemon::new(events.clone()), run_id(), events))
}

async fn answered(app: &Router, uri: &str) -> String {
    let request = Request::builder().method("GET").uri(uri).body(Body::empty()).expect("a well-formed request");
    let response = app.clone().oneshot(request).await.expect("an answer");
    let said = response.into_body().collect().await.expect("a body").to_bytes();
    String::from_utf8_lossy(&said).into_owned()
}

/// The path with each `:segment` filled.
fn filled(path: &str) -> String {
    path.split('/')
        .map(|part| if part.starts_with(':') { "x" } else { part })
        .collect::<Vec<_>>()
        .join("/")
}

/// Whether `name` is a field of the route's query type. A field it reads refuses a second copy, or refuses the
/// value; one it does not read is ignored whatever it holds.
async fn reads(app: &Router, path: &str, name: &str) -> bool {
    let said = answered(app, &format!("{path}?{name}=1&{name}=1")).await;
    said.starts_with(REFUSED) && !said.contains("missing field")
}

/// The field the route's query type needs and the empty query left out, if any.
async fn needs(app: &Router, path: &str) -> Option<String> {
    let said = answered(app, path).await;
    let named = said.strip_prefix(REFUSED)?.split("missing field `").nth(1)?;
    Some(named.split('`').next()?.to_string())
}

/// The query names each operation's own document gives on its `GET /path?a=&b=` line.
fn documented() -> BTreeMap<String, Vec<String>> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../ipc/operations");
    let mut names = BTreeMap::new();
    for entry in std::fs::read_dir(folder).expect("the operations folder") {
        let text = std::fs::read_to_string(entry.expect("an entry").path()).expect("an operation file");
        for section in text.split("[operations.").skip(1) {
            let operation = section.split(']').next().unwrap_or_default().to_string();
            let Some(query) = section
                .split("`GET /")
                .nth(1)
                .and_then(|line| line.split('`').next())
                .and_then(|line| line.split_once('?'))
                .map(|(_, query)| query)
            else {
                continue;
            };
            let said = query
                .split('&')
                .filter_map(|pair| pair.split('=').next())
                .filter(|name| !name.is_empty())
                .map(str::to_string)
                .collect();
            names.insert(operation, said);
        }
    }
    names
}

fn not_offered(operation: &str, name: &str) -> bool {
    NOT_OFFERED
        .iter()
        .any(|(one, field)| (*one == "*" || *one == operation) && *field == name)
}

/// **An agent can set every field a GET route reads, and nothing it does not.** `get_feature_brief` and
/// `get_features_of_path` were offered with no fields while their routes needed `feature` and `path`, so no agent
/// could call either.
#[tokio::test]
async fn each_get_tool_takes_the_fields_its_route_reads() {
    let app = app();
    let documented = documented();
    let mut wrong = Vec::new();
    for shape in offered().into_iter().filter(|shape| shape.method == "GET" && !shape.path.is_empty()) {
        let path = filled(shape.path);
        for name in shape.query {
            if !reads(&app, &path, name).await {
                wrong.push(format!("{}: offers `{name}`, which {} does not read", shape.operation, shape.path));
            }
        }
        if let Some(name) = needs(&app, &path).await {
            if !shape.query.contains(&name.as_str()) && !not_offered(shape.operation, &name) {
                wrong.push(format!("{}: {} needs `{name}`, which is not offered", shape.operation, shape.path));
            }
        }
        for name in documented.get(shape.operation).into_iter().flatten() {
            if shape.query.contains(&name.as_str()) || not_offered(shape.operation, name) {
                continue;
            }
            if reads(&app, &path, name).await {
                wrong.push(format!("{}: {} reads `{name}`, which is not offered", shape.operation, shape.path));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
