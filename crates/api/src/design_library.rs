//! `get_design_library`: a project's components, as the Design place draws them. `propose_component`: a Job puts one
//! to the person. `answer_component`: his Approve or Ask for changes on its page.

use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Extension;
use serde::Deserialize;

use crate::answers::{answer, refused, undecodable};
use crate::door::DoorCalled;
use crate::receipts::Receipt;
use crate::served::Served;

/// `?project=` on `get_design_library`.
#[derive(Deserialize)]
pub(crate) struct WhichProject {
    project: String,
}

pub(crate) async fn get_design_library(State(served): State<Served>, Query(which): Query<WhichProject>) -> Response {
    match served.sessions().get_design_library(which.project).await {
        Ok(library) => answer(StatusCode::OK, &library, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 200 with the row, or a [`Receipt`] through the door; 422 for no name or a Job in no project; 409 for a name the
/// library holds or another Job proposed.
pub(crate) async fn propose_component(
    State(served): State<Served>,
    door: Option<Extension<DoorCalled>>,
    body: Bytes,
) -> Response {
    let proposed: ipc::ProposeComponent = match ipc::decode_body("a component to propose", &body) {
        Ok(proposed) => proposed,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.sessions().propose_component(crate::acting::asking(), proposed.clone()).await {
        Ok(record) if door.is_some() => answer(StatusCode::OK, &Receipt::proposed(&record, &proposed), served.run_id()),
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 204 once the proposing Job is told; 422 for a name no Job proposed, or changes asked with no words.
pub(crate) async fn answer_component(State(served): State<Served>, body: Bytes) -> Response {
    let said: ipc::AnswerComponent = match ipc::decode_body("an answer to a proposed component", &body) {
        Ok(said) => said,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.sessions_shared().answer_component(said).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(refusal) => refused(refusal),
    }
}
