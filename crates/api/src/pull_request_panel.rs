//! `get_pull_request_detail`, `get_pull_request_file`, `get_pull_request_patches`,
//! `get_pull_request_commit_patches` and `write_pull_request`. Since 23.83; the file read since 23.87. `get_review_lists` and `resolve_review_thread` beside them.

use std::net::SocketAddr;

use axum::body::Bytes;
use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use ipc::ManifestId;

use crate::answers::{answer, refused, undecodable};
use crate::mcp::Caller;
use crate::served::Served;

/// **A page answered to a caller no Job holds is him opening the pull request**, since Bridge reads it
/// when he does; a Job reading the pull request it reviews says nothing of whether he has.
pub(crate) async fn get_pull_request_detail(
    State(served): State<Served>,
    peer: Option<ConnectInfo<SocketAddr>>,
    Path((repository, number)): Path<(String, u64)>,
) -> Response {
    let manifest_id = ManifestId::carried(repository);
    match served.pull_request_panel().get_pull_request_detail(manifest_id.clone(), number).await {
        Ok(page) => {
            let by_a_job = match peer {
                Some(ConnectInfo(peer)) => served.admitting().job_at(Caller::at(peer)).await,
                None => false,
            };
            if !by_a_job {
                served.pull_request_panel().pull_request_opened(manifest_id, number).await;
            }
            answer(StatusCode::OK, &page, served.run_id())
        }
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_pull_request_file(
    State(served): State<Served>,
    Path((repository, number)): Path<(String, u64)>,
    Query(of): Query<ipc::PullRequestFileOf>,
) -> Response {
    match served
        .pull_request_panel()
        .get_pull_request_file(ManifestId::carried(repository), number, of.path)
        .await
    {
        Ok(file) => answer(StatusCode::OK, &file, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_pull_request_file_content(
    State(served): State<Served>,
    Path((repository, number)): Path<(String, u64)>,
    Query(of): Query<ipc::PullRequestFileContentOf>,
) -> Response {
    match served
        .pull_request_panel()
        .get_pull_request_file_content(ManifestId::carried(repository), number, of.path, of.side)
        .await
    {
        Ok(file) => answer(StatusCode::OK, &file, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_pull_request_patches(
    State(served): State<Served>,
    Path((repository, number)): Path<(String, u64)>,
) -> Response {
    match served
        .pull_request_panel()
        .get_pull_request_patches(ManifestId::carried(repository), number)
        .await
    {
        Ok(files) => answer(StatusCode::OK, &files, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_pull_request_commit_patches(
    State(served): State<Served>,
    Path((repository, number, commit)): Path<(String, u64, String)>,
) -> Response {
    match served
        .pull_request_panel()
        .get_pull_request_commit_patches(ManifestId::carried(repository), number, commit)
        .await
    {
        Ok(files) => answer(StatusCode::OK, &files, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 422 for a comment or a request for changes with no body, and for a Session
/// the ledger does not know.
pub(crate) async fn write_pull_request(
    State(served): State<Served>,
    Path(repository): Path<String>,
    body: Bytes,
) -> Response {
    let write: ipc::WritePullRequest = match ipc::decode_body("a write on a pull request", &body) {
        Ok(write) => write,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served
        .pull_request_panel()
        .write_pull_request(ManifestId::carried(repository), write)
        .await
    {
        Ok(page) => answer(StatusCode::OK, &page, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?project=` on `GET /review_lists`: the lists keep only that project's members.
#[derive(serde::Deserialize)]
pub(crate) struct InProject {
    #[serde(default)]
    project: Option<String>,
}

pub(crate) async fn get_review_lists(
    State(served): State<Served>,
    Query(scope): Query<InProject>,
) -> Response {
    match served.pull_request_panel_shared().get_review_lists(scope.project).await {
        Ok(lists) => answer(StatusCode::OK, &lists, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 422 for a repository Fleet does not serve; 409 with the forge's sentence where it would not
/// take the act.
pub(crate) async fn resolve_review_thread(
    State(served): State<Served>,
    Path(repository): Path<String>,
    body: Bytes,
) -> Response {
    let resolve: ipc::ResolvePullThread = match ipc::decode_body("a resolve on a review thread", &body) {
        Ok(resolve) => resolve,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served
        .pull_request_panel()
        .resolve_review_thread(ManifestId::carried(repository), resolve)
        .await
    {
        Ok(resolved) => answer(StatusCode::OK, &resolved, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn list_review_tools(
    State(served): State<Served>,
    Path(repository): Path<String>,
) -> Response {
    match served.pull_request_panel().list_review_tools(ManifestId::carried(repository)).await {
        Ok(tools) => answer(StatusCode::OK, &tools, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 422 for a blank or wordless name, a blank prompt, and an id the scope already defines.
pub(crate) async fn save_review_tool(
    State(served): State<Served>,
    Path(repository): Path<String>,
    body: Bytes,
) -> Response {
    let save: ipc::SaveReviewTool = match ipc::decode_body("a review tool to save", &body) {
        Ok(save) => save,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served
        .pull_request_panel()
        .save_review_tool(ManifestId::carried(repository), save)
        .await
    {
        Ok(tools) => answer(StatusCode::OK, &tools, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 422 for a name no definition has or a blank question; 500 where the forge would not give the
/// pull request.
pub(crate) async fn start_review_run(
    State(served): State<Served>,
    Path(repository): Path<String>,
    body: Bytes,
) -> Response {
    let start: ipc::StartReviewRun = match ipc::decode_body("a review run to start", &body) {
        Ok(start) => start,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served
        .pull_request_panel_shared()
        .start_review_run(ManifestId::carried(repository), start)
        .await
    {
        Ok(run) => answer(StatusCode::OK, &run, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 422 `fleet.review_run_unknown` where no run of that kind and name was ever kept.
pub(crate) async fn stop_review_run(
    State(served): State<Served>,
    Path(repository): Path<String>,
    body: Bytes,
) -> Response {
    let stop: ipc::StopReviewRun = match ipc::decode_body("a review run to stop", &body) {
        Ok(stop) => stop,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served
        .pull_request_panel()
        .stop_review_run(ManifestId::carried(repository), stop)
        .await
    {
        Ok(run) => answer(StatusCode::OK, &run, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 422 `fleet.check_act_refused` for a repository, pull request or finding that is not so, a tool
/// still going, or a blank or over-long reason.
pub(crate) async fn waive_check_finding(State(served): State<Served>, body: Bytes) -> Response {
    let waive: ipc::WaiveCheckFinding = match ipc::decode_body("a review finding to waive", &body) {
        Ok(waive) => waive,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.pull_request_panel().waive_check_finding(waive).await {
        Ok(marked) => answer(StatusCode::OK, &marked, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Refused as `waive_check_finding` is.
pub(crate) async fn send_back_check_finding(State(served): State<Served>, body: Bytes) -> Response {
    let back: ipc::SendBackCheckFinding = match ipc::decode_body("a review finding to send back", &body) {
        Ok(back) => back,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.pull_request_panel_shared().send_back_check_finding(back).await {
        Ok(marked) => answer(StatusCode::OK, &marked, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Refused as `waive_check_finding` is. Answered with the body it was sent.
pub(crate) async fn dismiss_check_finding(State(served): State<Served>, body: Bytes) -> Response {
    let dismiss: ipc::DismissCheckFinding = match ipc::decode_body("a review finding to dismiss", &body) {
        Ok(dismiss) => dismiss,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    if let Some((mac, session_id)) = served.other_macs().mac_holding_check_card(&dismiss.repository, dismiss.number).await {
        let ipc::DismissCheckFinding { repository, number, finding } = dismiss;
        return crate::mac_acts::across(&served, mac, ipc::JobAct::FindingDismiss { session_id, repository, number, finding }).await;
    }
    match served.pull_request_panel().dismiss_check_finding(dismiss).await {
        Ok(dismissed) => answer(StatusCode::OK, &dismissed, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Refused as `waive_check_finding` is, and for a finding the Job did not dispute.
pub(crate) async fn rule_on_dispute(State(served): State<Served>, body: Bytes) -> Response {
    let ruling: ipc::RuleOnDispute = match ipc::decode_body("a ruling on a disputed review finding", &body) {
        Ok(ruling) => ruling,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.pull_request_panel_shared().rule_on_dispute(ruling).await {
        Ok(marked) => answer(StatusCode::OK, &marked, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 422 `fleet.check_act_refused` for a repository that is not served or a head the forge will not say.
pub(crate) async fn release_check_cap(State(served): State<Served>, body: Bytes) -> Response {
    let release: ipc::ReleaseCheckCap = match ipc::decode_body("a pull request whose review cap to let go", &body) {
        Ok(release) => release,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.pull_request_panel_shared().release_check_cap(release).await {
        Ok(started) => answer(StatusCode::OK, &started, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 422 `fleet.check_act_refused` for a repository that is not served or a pull request with no ask open.
pub(crate) async fn run_asked_checks(State(served): State<Served>, body: Bytes) -> Response {
    let run: ipc::RunAskedChecks = match ipc::decode_body("the asked review checks to run", &body) {
        Ok(run) => run,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.pull_request_panel_shared().run_asked_checks(run).await {
        Ok(answered) => answer(StatusCode::OK, &answered, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 422 `fleet.check_act_refused` for a repository that is not served or a pull request with no ask open.
pub(crate) async fn skip_asked_checks(State(served): State<Served>, body: Bytes) -> Response {
    let skip: ipc::SkipAskedChecks = match ipc::decode_body("the asked review checks to skip", &body) {
        Ok(skip) => skip,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.pull_request_panel_shared().skip_asked_checks(skip).await {
        Ok(answered) => answer(StatusCode::OK, &answered, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_review_runs(
    State(served): State<Served>,
    Path((repository, number)): Path<(String, u64)>,
) -> Response {
    match served
        .pull_request_panel()
        .get_review_runs(ManifestId::carried(repository), number)
        .await
    {
        Ok(runs) => answer(StatusCode::OK, &runs, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}
