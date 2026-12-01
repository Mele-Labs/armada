//! Bringing in the folders a person already works in with their agent CLI: which they are, how one
//! was run, and installing Fleet's mod into the CLI.

use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;

use crate::answers::{answer, refused, undecodable};
use crate::served::Served;

/// The folders the CLI kept sessions for.
pub(crate) async fn list_import_folders(State(served): State<Served>) -> Response {
    match served.queries().list_import_folders().await {
        Ok(folders) => answer(StatusCode::OK, &folders, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?path=` on `get_import_runs`: a folder `list_import_folders` answered.
#[derive(serde::Deserialize)]
pub(crate) struct OfFolder {
    path: String,
}

/// How one of them was run.
pub(crate) async fn get_import_runs(
    State(served): State<Served>,
    Query(OfFolder { path }): Query<OfFolder>,
) -> Response {
    match served.queries().get_import_runs(path).await {
        Ok(runs) => answer(StatusCode::OK, &runs, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 200 whether the CLI installed it or not: the answer says which, in the CLI's words.
pub(crate) async fn install_agent_mod(State(served): State<Served>, body: Bytes) -> Response {
    let asked: ipc::InstallAgentMod = match ipc::decode_body("a request to install the mod", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.commands().install_agent_mod(asked).await {
        Ok(installed) => answer(StatusCode::OK, &installed, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}
