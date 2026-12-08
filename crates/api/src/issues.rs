//! `list_issues`. #91, `docs/concepts/tracker.md`. Mounted with Autopilot's routes, which pick
//! from the same list: `crate::autopilots`.

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use serde::Deserialize;

use ipc::ManifestId;

use crate::answers::{answer, refused, undecodable};
use crate::autopilots as ap;
use crate::served::Served;

/// `?refresh=true` asks the tracker again whatever is held. `state`, `q` and `limit` narrow what is answered, never
/// what is held.
#[derive(Default, Deserialize)]
pub(crate) struct Refresh {
    #[serde(default)]
    pub(crate) refresh: bool,
    #[serde(default)]
    pub(crate) state: Option<ipc::IssueState>,
    #[serde(default)]
    pub(crate) q: Option<String>,
    #[serde(default)]
    pub(crate) limit: Option<usize>,
}

pub(crate) async fn list_issues(
    State(served): State<Served>,
    Path(repository): Path<String>,
    Query(asked): Query<Refresh>,
) -> Response {
    match served
        .issues()
        .list_issues(ManifestId::carried(repository), asked.refresh)
        .await
    {
        Ok(list) => answer(StatusCode::OK, &narrowed(list, &asked), served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `list` with only the issues in `state` whose reference, title, excerpt or a label holds `q`, any case, and at most
/// `limit` of them, saying how many more matched.
pub(crate) fn narrowed(mut list: ipc::IssueList, asked: &Refresh) -> ipc::IssueList {
    let words = asked.q.as_deref().map(str::trim).filter(|q| !q.is_empty()).map(str::to_lowercase);
    list.issues.retain(|issue| {
        let in_state = asked.state.is_none_or(|state| issue.state == state);
        let found = words.as_deref().is_none_or(|words| {
            [&issue.reference, &issue.title, &issue.excerpt].into_iter().chain(&issue.labels).any(|text| text.to_lowercase().contains(words))
        });
        in_state && found
    });
    if let Some(limit) = asked.limit.filter(|limit| *limit < list.issues.len()) {
        list.left_out = u32::try_from(list.issues.len() - limit).ok();
        list.issues.truncate(limit);
    }
    list
}

pub(crate) async fn get_issue(
    State(served): State<Served>,
    Path((repository, reference)): Path<(String, String)>,
) -> Response {
    match served
        .issues()
        .get_issue(ManifestId::carried(repository), reference)
        .await
    {
        Ok(read) => answer(StatusCode::OK, &read, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A query in the tracker's own language, run once. A POST because a query is typed text.
pub(crate) async fn search_issues(
    State(served): State<Served>,
    Path(repository): Path<String>,
    body: Bytes,
) -> Response {
    let search: ipc::SearchIssues = match ipc::decode_body("an issue search", &body) {
        Ok(search) => search,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.issues().search_issues(ManifestId::carried(repository), search).await {
        Ok(list) => answer(StatusCode::OK, &list, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Install the tool a refusal's `missing_tool` named. A POST because it changes the machine.
pub(crate) async fn install_tool(
    State(served): State<Served>,
    Path(repository): Path<String>,
    body: Bytes,
) -> Response {
    let install: ipc::InstallTool = match ipc::decode_body("a tool to install", &body) {
        Ok(install) => install,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.issues().install_tool(ManifestId::carried(repository), install).await {
        Ok(installed) => answer(StatusCode::OK, &installed, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn list_issue_queries(
    State(served): State<Served>,
    Path(repository): Path<String>,
) -> Response {
    match served.issues().list_issue_queries(ManifestId::carried(repository)).await {
        Ok(queries) => answer(StatusCode::OK, &queries, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn write_issue_query(
    State(served): State<Served>,
    Path(repository): Path<String>,
    body: Bytes,
) -> Response {
    let write: ipc::WriteIssueQuery = match ipc::decode_body("words for an issue query", &body) {
        Ok(write) => write,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.issues().write_issue_query(ManifestId::carried(repository), write).await {
        Ok(written) => answer(StatusCode::OK, &written, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn save_issue_query(
    State(served): State<Served>,
    Path(repository): Path<String>,
    body: Bytes,
) -> Response {
    let save: ipc::SaveIssueQuery = match ipc::decode_body("an issue query to save", &body) {
        Ok(save) => save,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.issues().save_issue_query(ManifestId::carried(repository), save).await {
        Ok(saved) => answer(StatusCode::OK, &saved, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn forget_issue_query(
    State(served): State<Served>,
    Path((repository, id)): Path<(String, String)>,
) -> Response {
    match served.issues().forget_issue_query(ManifestId::carried(repository), id).await {
        Ok(left) => answer(StatusCode::OK, &left, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The issues route and Autopilot's, as one router the surface merges.
pub(crate) fn mounted() -> Router<Served> {
    Router::new()
        .route("/issues/:repository", get(list_issues))
        .route("/issues/:repository/:reference", get(get_issue))
        .route("/issue_queries/:repository", get(list_issue_queries).post(save_issue_query))
        .route("/issue_queries/:repository/search", post(search_issues))
        .route("/issue_queries/:repository/install_tool", post(install_tool))
        .route("/issue_queries/:repository/write", post(write_issue_query))
        .route("/issue_queries/:repository/:id/forget", post(forget_issue_query))
        .route("/autopilots", get(ap::list_autopilots))
        .route(
            "/autopilots/:repository",
            get(ap::get_autopilot).post(ap::start_autopilot),
        )
        .route(
            "/autopilots/:repository/proposal",
            post(ap::propose_autopilot),
        )
        .route(
            "/autopilots/:repository/settings",
            post(ap::update_autopilot),
        )
        .route(
            "/autopilots/:repository/pause",
            post(ap::pause_autopilot),
        )
        .route(
            "/autopilots/:repository/resume",
            post(ap::resume_autopilot),
        )
        .route(
            "/autopilots/:repository/stop",
            post(ap::stop_autopilot),
        )
        .route(
            "/autopilots/:repository/picks/:pick_id/dispatch",
            post(ap::dispatch_set_aside),
        )
        .route(
            "/autopilots/:repository/picks/:pick_id/dismiss",
            post(ap::dismiss_set_aside),
        )
        .route("/autopilot/decisions", get(ap::get_autopilot_decisions))
        .route("/autopilot/decisions/review", post(ap::review_autopilot_decision))
        .route("/autopilot/decisions/override", post(ap::override_autopilot_decision))
}
