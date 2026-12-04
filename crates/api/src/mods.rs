//! The mod operations, and the start of a Mod Job. `docs/concepts/mods.md`.

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use serde::Deserialize;

use crate::answers::{answer, refused, undecodable};
use crate::served::Served;

pub(crate) async fn list_mods(State(served): State<Served>) -> Response {
    match served.mods().list_mods().await {
        Ok(list) => answer(StatusCode::OK, &list, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 200 with where the mod is; 422 for a name that is not a slug or a mod that exists.
pub(crate) async fn scaffold_mod(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let scaffold: ipc::ScaffoldMod = match ipc::decode_body("a mod to make", &body) {
        Ok(scaffold) => scaffold,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.mods().scaffold_mod(scaffold).await {
        Ok(made) => answer(StatusCode::OK, &made, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn set_mod_enabled(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let set: ipc::SetModEnabled = match ipc::decode_body("a mod switch", &body) {
        Ok(set) => set,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.mods().set_mod_enabled(set).await {
        Ok(summary) => answer(StatusCode::OK, &summary, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?name=` on `validate_mod`.
#[derive(Deserialize)]
pub(crate) struct Named {
    name: String,
}

pub(crate) async fn validate_mod(
    State(served): State<Served>,
    Query(named): Query<Named>,
) -> Response {
    match served.mods().validate_mod(named.name).await {
        Ok(checked) => answer(StatusCode::OK, &checked, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 200 with how the try went, passed or not; 422 for a mod that is not a tracker.
pub(crate) async fn try_tracker_mod(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let asked: ipc::TryTrackerMod = match ipc::decode_body("a tracker mod to try", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.mods().try_tracker_mod(asked).await {
        Ok(tried) => answer(StatusCode::OK, &tried, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 200 once the token is kept and the tracker tried with it; 422 for a blank token or one that cannot be kept.
pub(crate) async fn save_tracker_token(State(served): State<Served>, body: Bytes) -> Response {
    let save: ipc::SaveTrackerToken = match ipc::decode_body("a tracker's token", &body) {
        Ok(save) => save,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.mods().save_tracker_token(save).await {
        Ok(saved) => answer(StatusCode::OK, &saved, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn list_tracker_tokens(State(served): State<Served>) -> Response {
    match served.mods().list_tracker_tokens().await {
        Ok(tokens) => answer(StatusCode::OK, &tokens, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 200 with the list read again; 422 for a tracker whose token Fleet cannot remove.
pub(crate) async fn remove_tracker_token(State(served): State<Served>, Path(tracker): Path<String>) -> Response {
    match served.mods().remove_tracker_token(tracker).await {
        Ok(tokens) => answer(StatusCode::OK, &tokens, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 200 with the Job started; 422 where this Fleet does not serve Armada's own repository.
pub(crate) async fn start_mod_session(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let start: ipc::StartModSession = match ipc::decode_body("a Mod Job to start", &body) {
        Ok(start) => start,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.mods_shared().start_mod_session(start).await {
        Ok(started) => answer(StatusCode::OK, &started, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn promote_mod(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let promote: ipc::PromoteMod = match ipc::decode_body("a mod to promote", &body) {
        Ok(promote) => promote,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.mods_shared().promote_mod(promote).await {
        Ok(promoted) => answer(StatusCode::OK, &promoted, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}
