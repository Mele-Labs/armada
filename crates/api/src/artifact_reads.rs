//! `get_artifact`: an agent reads one artifact of a Job in its own project. `get_project_artifacts`: a project's
//! live artifacts across its Jobs, for Bridge's `@` list.

use axum::extract::{OriginalUri, Query, State};
use axum::response::{IntoResponse, Response};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use serde::Deserialize;

use crate::answers::{answer, refused};
use crate::served::Served;

/// `?job=`, `?artifact=` and `?session_id=` on `get_artifact`.
#[derive(Deserialize)]
pub(crate) struct WhichArtifact {
    job: Option<String>,
    project: Option<String>,
    artifact: String,
    member: Option<String>,
    session_id: Option<String>,
}

pub(crate) async fn get_artifact(State(served): State<Served>, Query(which): Query<WhichArtifact>) -> Response {
    let asked = ipc::GetArtifact {
        job: ipc::SessionId::carried(which.job.unwrap_or_default()),
        project: which.project,
        artifact: which.artifact,
        member: which.member,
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

#[derive(Deserialize)]
pub(crate) struct ArtifactSearchQuery {
    project: String,
    words: Option<String>,
    kind: Option<String>,
    tags: Option<String>,
    inbox: Option<bool>,
    session_id: Option<String>,
}

pub(crate) async fn search_project_artifacts(
    State(served): State<Served>, Query(which): Query<ArtifactSearchQuery>,
) -> Response {
    let query = ipc::SearchProjectArtifacts {
        project: which.project,
        words: which.words.unwrap_or_default(),
        kind: which.kind,
        tags: which.tags.as_deref().unwrap_or_default().split(',').map(str::trim)
            .filter(|tag| !tag.is_empty()).map(str::to_string).collect(),
        inbox: which.inbox.unwrap_or_default(),
        session_id: which.session_id.map(ipc::SessionId::carried),
    };
    match served.hosted_sessions().search_project_artifacts(crate::asking(), query).await {
        Ok(hits) => answer(StatusCode::OK, &hits, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn organise_project_artifact(
    State(served): State<Served>, axum::Json(command): axum::Json<ipc::OrganiseProjectArtifact>,
) -> Response {
    organise(served, command).await
}

#[derive(Deserialize)]
pub(crate) struct ProjectTreeQuery {
    project: String,
    session_id: Option<String>,
}

pub(crate) async fn get_project_artifact_tree(
    State(served): State<Served>, Query(which): Query<ProjectTreeQuery>,
) -> Response {
    organise(served, ipc::OrganiseProjectArtifact {
        project: which.project, session_id: which.session_id.map(ipc::SessionId::carried),
        action: ipc::ProjectArtifactAction::Tree,
    }).await
}

pub(crate) async fn place_project_artifact(
    State(served): State<Served>, axum::Json(request): axum::Json<ipc::PlaceProjectArtifact>,
) -> Response {
    let ipc::PlaceProjectArtifact { project, artifact, parent, position, session_id } = request;
    organise(served, ipc::OrganiseProjectArtifact {
        project, session_id, action: ipc::ProjectArtifactAction::Place { artifact, parent, position },
    }).await
}

pub(crate) async fn move_project_artifact(
    State(served): State<Served>, axum::Json(request): axum::Json<ipc::PlaceProjectArtifact>,
) -> Response {
    let ipc::PlaceProjectArtifact { project, artifact, parent, position, session_id } = request;
    organise(served, ipc::OrganiseProjectArtifact {
        project, session_id, action: ipc::ProjectArtifactAction::Move { artifact, parent, position },
    }).await
}

pub(crate) async fn remove_project_artifact_placement(
    State(served): State<Served>, axum::Json(request): axum::Json<ipc::RemoveProjectArtifactPlacement>,
) -> Response {
    let ipc::RemoveProjectArtifactPlacement { project, artifact, session_id } = request;
    organise(served, ipc::OrganiseProjectArtifact {
        project, session_id, action: ipc::ProjectArtifactAction::Remove { artifact },
    }).await
}

async fn organise(served: Served, command: ipc::OrganiseProjectArtifact) -> Response {
    match served.hosted_sessions().organise_project_artifact(crate::asking(), command).await {
        Ok(tree) => answer(StatusCode::OK, &tree, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn share_project_file_set(
    State(served): State<Served>, axum::Json(share): axum::Json<ipc::ShareProjectFileSet>,
) -> Response {
    match served.hosted_sessions().share_project_file_set(crate::asking(), share).await {
        Ok(link) => answer(StatusCode::OK, &link, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_project_asset(State(served): State<Served>, OriginalUri(uri): OriginalUri) -> Response {
    let Some(asset) = ipc::ProjectAssetPath::parse(uri.path()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match served.hosted_sessions().get_project_asset(crate::asking(), asset).await {
        Ok((media_type, bytes)) => {
            let mut headers = HeaderMap::new();
            if ipc::inline_project_image(&media_type) {
                if let Ok(kind) = HeaderValue::from_str(&media_type) {
                    headers.insert(header::CONTENT_TYPE, kind);
                }
            } else {
                headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/octet-stream"));
                headers.insert(header::CONTENT_DISPOSITION, HeaderValue::from_static("attachment"));
            }
            headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
            headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
            headers.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("sandbox; default-src 'none'"));
            (headers, bytes).into_response()
        }
        Err(refusal) => refused(refusal),
    }
}
