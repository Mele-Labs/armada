//! `get_style_sources` and `get_kept_styles`: the stylesheets a `mock` node in a sketch is drawn
//! with, and the style set Fleet kept when it drew it.

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use serde::Deserialize;

use crate::answers::{answer, refused};
use crate::served::Served;

/// `?path=` to search from, and `?session_id=` read only where the connection places no Job.
#[derive(Deserialize)]
pub(crate) struct WhichStyles {
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    session_id: Option<String>,
}

pub(crate) async fn get_style_sources(
    State(served): State<Served>,
    Query(which): Query<WhichStyles>,
) -> Response {
    let named = which
        .session_id
        .filter(|id| !id.trim().is_empty())
        .map(|id| ipc::SessionId::carried(id.trim()));
    let path = which.path.map(|path| path.trim().to_string()).filter(|path| !path.is_empty());
    match served.sessions().get_style_sources(crate::acting::asking(), named, path).await {
        Ok(sources) => answer(StatusCode::OK, &sources, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?area=` (contents, tokens, components, icons, patterns), `?match=` to narrow it, `?repository=`
/// for another served repository than the Job's, and `?session_id=` where the connection places none.
#[derive(Deserialize)]
pub(crate) struct WhichCatalogue {
    #[serde(default)]
    area: Option<String>,
    #[serde(default, rename = "match")]
    matching: Option<String>,
    #[serde(default)]
    repository: Option<String>,
    #[serde(default)]
    session_id: Option<String>,
}

pub(crate) async fn get_design_catalogue(
    State(served): State<Served>,
    Query(which): Query<WhichCatalogue>,
) -> Response {
    let given = |one: Option<String>| one.map(|one| one.trim().to_string()).filter(|one| !one.is_empty());
    let named = given(which.session_id).map(|id| ipc::SessionId::carried(&id));
    let asked = ipc::CatalogueAsked {
        area: given(which.area),
        matching: given(which.matching),
        repository: given(which.repository),
    };
    match served.sessions().get_design_catalogue(crate::acting::asking(), named, asked).await {
        Ok(catalogue) => answer(StatusCode::OK, &catalogue, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?hash=`, the content hash a `mock` node's `kept` names.
#[derive(Deserialize)]
pub(crate) struct WhichKept {
    hash: String,
}

pub(crate) async fn get_kept_styles(
    State(served): State<Served>,
    Query(which): Query<WhichKept>,
) -> Response {
    match served.sessions().get_kept_styles(which.hash).await {
        Ok(kept) => answer(StatusCode::OK, &kept, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}
