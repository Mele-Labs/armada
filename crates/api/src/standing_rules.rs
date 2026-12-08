//! Standing rules' acts and read.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;

use crate::answers::{answer, refused, undecodable};
use crate::served::Served;

/// Keep a standing rule.
pub(crate) async fn add_standing_rule(State(served): State<Served>, body: Bytes) -> Response {
    let add: ipc::AddStandingRule = match ipc::decode_body("a standing rule", &body) {
        Ok(add) => add,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.standing_rules().add_standing_rule(add).await {
        Ok(rule) => answer(StatusCode::OK, &rule, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Retire a standing rule.
pub(crate) async fn retire_standing_rule(State(served): State<Served>, body: Bytes) -> Response {
    let retire: ipc::RetireStandingRule = match ipc::decode_body("a standing rule to retire", &body) {
        Ok(retire) => retire,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.standing_rules().retire_standing_rule(retire).await {
        Ok(rule) => answer(StatusCode::OK, &rule, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The standing rules not retired.
pub(crate) async fn list_standing_rules(State(served): State<Served>) -> Response {
    match served.standing_rules().list_standing_rules().await {
        Ok(rules) => answer(StatusCode::OK, &rules, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}
