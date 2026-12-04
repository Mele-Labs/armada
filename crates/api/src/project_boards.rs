//! A Job's proposals for its project's board, and his answers, pinned commands and decisions, over the router.
//! `docs/practices/protocol/projects.md`, *What a Job proposes*.
//!
//! **A Job act is placed by its connection** where Fleet hosts the Job, as a watch is; a body's `session_id` is read
//! only where the connection places none. Bridge's acts name the project in their path.

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::Router;
use axum::http::StatusCode;
use axum::response::Response;
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::answers::{answer, refused, undecodable};
use crate::daemon::Refusal;
use crate::served::Served;

fn decoded<T: DeserializeOwned>(served: &Served, what: &'static str, body: &Bytes) -> Result<T, Response> {
    ipc::decode_body(what, body).map_err(|why| undecodable(&why.to_string(), served.run_id()))
}

fn answered<T: Serialize>(served: &Served, result: Result<T, Refusal>) -> Response {
    match result {
        Ok(value) => answer(StatusCode::OK, &value, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A Job act: the body decoded, then one call placed by the connection.
macro_rules! job_act {
    ($name:ident, $what:literal, $call:ident) => {
        pub(crate) async fn $name(State(served): State<Served>, body: Bytes) -> Response {
            let asked = match decoded(&served, $what, &body) {
                Ok(asked) => asked,
                Err(response) => return response,
            };
            let result = served.project_boards().$call(crate::acting::asking(), asked).await;
            answered(&served, result)
        }
    };
    ($name:ident, $what:literal, $call:ident, shared) => {
        pub(crate) async fn $name(State(served): State<Served>, body: Bytes) -> Response {
            let asked = match decoded(&served, $what, &body) {
                Ok(asked) => asked,
                Err(response) => return response,
            };
            let result = served.project_boards_shared().$call(crate::acting::asking(), asked).await;
            answered(&served, result)
        }
    };
}

job_act!(propose_project_board, "a board layout to propose", propose_project_board);
job_act!(try_project_metric, "a metric recipe to try", try_project_metric);
job_act!(propose_metric, "a metric recipe to propose", propose_metric);
job_act!(propose_pinned_command, "a pinned command to propose", propose_pinned_command);
job_act!(note_decision, "a decision to note", note_decision);
job_act!(settle_decision, "a decision to settle", settle_decision, shared);

/// Read with its `session_id` in the query, where the connection places no Job.
pub(crate) async fn read_project_board(State(served): State<Served>, Query(read): Query<ipc::ReadProjectBoard>) -> Response {
    let result = served.project_boards().read_project_board(crate::acting::asking(), read).await;
    answered(&served, result)
}

/// The Job's acts under `/project_board`, and his under the project's own path.
pub(crate) fn mounted() -> Router<Served> {
    Router::new()
        .route("/project_board", get(read_project_board))
        .route("/project_board/propose", post(propose_project_board))
        .route("/project_board/metrics/try", post(try_project_metric))
        .route("/project_board/metrics/propose", post(propose_metric))
        .route("/project_board/pinned/propose", post(propose_pinned_command))
        .route("/project_board/decisions/note", post(note_decision))
        .route("/project_board/decisions/settle", post(settle_decision))
        .route("/projects/project/:project/proposals", get(list_board_proposals))
        .route("/projects/project/:project/proposals/:proposal/approve", post(approve_board_proposal))
        .route("/projects/project/:project/proposals/:proposal/dismiss", post(dismiss_board_proposal))
        .route("/projects/project/:project/pinned", get(list_pinned_commands))
        .route("/projects/project/:project/pinned/:command/run", post(run_pinned_command))
        .route("/projects/project/:project/decisions", get(list_project_decisions))
        .route("/projects/project/:project/decisions/:decision/settle", post(settle_project_decision))
}

pub(crate) async fn list_board_proposals(State(served): State<Served>, Path(project): Path<String>) -> Response {
    let result = served.project_boards().list_board_proposals(project).await;
    answered(&served, result)
}

pub(crate) async fn approve_board_proposal(State(served): State<Served>, Path((project, proposal)): Path<(String, String)>) -> Response {
    let result = served.project_boards_shared().approve_board_proposal(project, proposal).await;
    answered(&served, result)
}

pub(crate) async fn dismiss_board_proposal(State(served): State<Served>, Path((project, proposal)): Path<(String, String)>) -> Response {
    let result = served.project_boards_shared().dismiss_board_proposal(project, proposal).await;
    answered(&served, result)
}

pub(crate) async fn list_pinned_commands(State(served): State<Served>, Path(project): Path<String>) -> Response {
    let result = served.project_boards().list_pinned_commands(project).await;
    answered(&served, result)
}

pub(crate) async fn run_pinned_command(State(served): State<Served>, Path((project, command)): Path<(String, String)>, body: Bytes) -> Response {
    let run: ipc::RunPinnedCommand = match decoded(&served, "a pinned command's run", &body) {
        Ok(run) => run,
        Err(response) => return response,
    };
    let result = served.project_boards_shared().run_pinned_command(project, command, run).await;
    answered(&served, result)
}

pub(crate) async fn list_project_decisions(State(served): State<Served>, Path(project): Path<String>) -> Response {
    let result = served.project_boards().list_project_decisions(project).await;
    answered(&served, result)
}

pub(crate) async fn settle_project_decision(State(served): State<Served>, Path((project, decision)): Path<(String, String)>, body: Bytes) -> Response {
    let settle: ipc::SettleDecision = match decoded(&served, "a decision's outcome", &body) {
        Ok(settle) => settle,
        Err(response) => return response,
    };
    let result = served.project_boards_shared().settle_project_decision(project, decision, settle).await;
    answered(&served, result)
}
