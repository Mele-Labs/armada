//! Fleet's four changeable limits, four keys of settings.json: the read and the save, on one page for
//! [`crate::editing`]'s reason — a reader of one needs the other.
//!
//! **No `Resolved` extractor and no path parameter.** The limits are Fleet's
//! own, beside `/capacity` and for its reason: nothing about them is a Job's.

use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use ipc::SaveLimits;

use crate::answers::{answer, refused, undecodable};
use crate::served::Served;

/// The limits in force, and what shipped.
pub(crate) async fn get_limits(State(served): State<Served>) -> Response {
    match served.settings().get_limits().await {
        Ok(limits) => answer(StatusCode::OK, &limits, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Save any of the four, and answer with what is now in force.
///
/// **A value out of range is the 400 an undecodable body gets**, and the daemon
/// is never asked: `ipc::SaveLimits` cannot hold one, so nothing is saved.
pub(crate) async fn save_limits(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let save: SaveLimits = match ipc::decode_body("limits to save", &body) {
        Ok(save) => save,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.settings().save_limits(save).await {
        Ok(limits) => answer(StatusCode::OK, &limits, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?span=` and `?summary=` on `get_vitals`.
#[derive(serde::Deserialize)]
pub(crate) struct OfSpan {
    span: Option<String>,
    #[serde(default)]
    summary: bool,
}

/// The machine over the span, the limits that hold it and the change log. **A summary is the newest reading and the
/// gate alone**: a span's every reading weighs more than an agent's answer may.
pub(crate) async fn get_vitals(State(served): State<Served>, Query(asked): Query<OfSpan>) -> Response {
    match served.settings().get_vitals(asked.span).await {
        Ok(mut vitals) if asked.summary => {
            vitals.readings = vitals.readings.pop().into_iter().collect();
            vitals.limits.clear();
            vitals.changes.clear();
            answer(StatusCode::OK, &vitals, served.run_id())
        }
        Ok(vitals) => answer(StatusCode::OK, &vitals, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Change one limit, or undo a logged change, as the caller.
pub(crate) async fn change_limit(State(served): State<Served>, body: Bytes) -> Response {
    let change: ipc::ChangeLimit = match ipc::decode_body("a limit to change", &body) {
        Ok(change) => change,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.settings().change_limit(crate::acting::asking(), change).await {
        Ok(changed) => answer(StatusCode::OK, &changed, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Drop build output now, as Fleet's own sweep does, and answer what it freed.
pub(crate) async fn clean_disk(State(served): State<Served>) -> Response {
    match served.settings().clean_disk().await {
        Ok(cleaned) => answer(StatusCode::OK, &cleaned, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}
