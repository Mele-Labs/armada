//! `get_artifact`: an agent reads one artifact of a Job in its own project. `get_project_artifacts`: a project's
//! live artifacts across its Jobs, for Bridge's `@` list.

use axum::extract::{Query, State};
use axum::response::Response;
use axum::http::StatusCode;
use serde::Deserialize;

use crate::answers::{answer, refused};
use crate::served::Served;

/// `?job=`, `?artifact=` and `?session_id=` on `get_artifact`.
#[derive(Deserialize)]
pub(crate) struct WhichArtifact {
    job: String,
    artifact: String,
    session_id: Option<String>,
}

pub(crate) async fn get_artifact(State(served): State<Served>, Query(which): Query<WhichArtifact>) -> Response {
    let asked = ipc::GetArtifact {
        job: ipc::SessionId::carried(which.job),
        artifact: which.artifact,
        session_id: which.session_id.map(ipc::SessionId::carried),
    };
    match served.hosted_sessions().get_artifact(crate::acting::asking(), asked).await {
        Ok(read) => answer(StatusCode::OK, &read, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?project=` on `get_project_artifacts`.
#[derive(Deserialize)]
pub(crate) struct WhichProject {
    project: String,
}

pub(crate) async fn get_project_artifacts(State(served): State<Served>, Query(which): Query<WhichProject>) -> Response {
    match served.hosted_sessions().get_project_artifacts(which.project).await {
        Ok(artifacts) => answer(StatusCode::OK, &artifacts, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}
