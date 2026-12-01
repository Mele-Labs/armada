//! UAT rounds over the wire. `docs/practices/protocol/uat-rounds.md`.
//!
//! Every route is a decode and one call. **The caller is the connection** a Job's call arrived on: a session Job's
//! results are its own, and a waiver or a sign-off from inside a Job is refused at the door and by Fleet.

use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;

use crate::answers::{answer, refused, undecodable};
use crate::daemon::Features;
use crate::served::Served;

/// `?round=` on `get_uat_round`.
#[derive(serde::Deserialize)]
pub(crate) struct OfRound {
    round: String,
}

/// One round, whole.
pub(crate) async fn get_uat_round<D: Features>(State(served): State<Served<D>>, Query(asked): Query<OfRound>) -> Response {
    match served.daemon().get_uat_round(crate::acting::asking(), asked.round).await {
        Ok(round) => answer(StatusCode::OK, &round, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A project's rounds, or one suite's, newest first.
pub(crate) async fn list_uat_rounds<D: Features>(State(served): State<Served<D>>, Query(asked): Query<ipc::ListUatRounds>) -> Response {
    match served.daemon().list_uat_rounds(crate::acting::asking(), asked).await {
        Ok(rounds) => answer(StatusCode::OK, &rounds, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A round of a suite's confirmed cases, his from Bridge or a Job's on his words.
pub(crate) async fn start_uat_round<D: Features>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let start: ipc::StartUatRound = match ipc::decode_body("a UAT round to start", &body) {
        Ok(start) => start,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.daemon().start_uat_round(crate::acting::asking(), start).await {
        Ok(round) => answer(StatusCode::OK, &round, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A case left out of a round in Pre-flight, or put back.
pub(crate) async fn trim_round_case<D: Features>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let trim: ipc::TrimRoundCase = match ipc::decode_body("a round's case to trim", &body) {
        Ok(trim) => trim,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.daemon().trim_round_case(crate::acting::asking(), trim).await {
        Ok(round) => answer(StatusCode::OK, &round, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The round's next session, a Job on the `uat` workflow.
pub(crate) async fn start_uat_session<D: Features>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let start: ipc::StartUatSession = match ipc::decode_body("a UAT session to start", &body) {
        Ok(start) => start,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.shared().start_uat_session(crate::acting::asking(), start).await {
        Ok(started) => answer(StatusCode::OK, &started, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A session Job's result for one of its cases. **The session is placed by the connection.**
pub(crate) async fn record_case_result<D: Features>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let record: ipc::RecordCaseResult = match ipc::decode_body("a case's result", &body) {
        Ok(record) => record,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.daemon().record_case_result(crate::acting::asking(), record).await {
        Ok(round) => answer(StatusCode::OK, &round, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// His waiver of a case. **His alone.**
pub(crate) async fn waive_round_case<D: Features>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let waive: ipc::WaiveRoundCase = match ipc::decode_body("a case to waive", &body) {
        Ok(waive) => waive,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.daemon().waive_round_case(crate::acting::asking(), waive).await {
        Ok(round) => answer(StatusCode::OK, &round, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// His sign-off of a round. **His alone.**
pub(crate) async fn sign_off_uat_round<D: Features>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let sign: ipc::SignOffUatRound = match ipc::decode_body("a round to sign off", &body) {
        Ok(sign) => sign,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.daemon().sign_off_uat_round(crate::acting::asking(), sign).await {
        Ok(round) => answer(StatusCode::OK, &round, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// What the round's environment answers. **It only reads.**
pub(crate) async fn set_up_uat_round<D: Features>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let set: ipc::SetUpUatRound = match ipc::decode_body("a round to set up", &body) {
        Ok(set) => set,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.daemon().set_up_uat_round(crate::acting::asking(), set).await {
        Ok(set_up) => answer(StatusCode::OK, &set_up, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A session Job asks the person to run an allowed command. **The session is placed by the connection.**
pub(crate) async fn run_allowed_command<D: Features>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let run: ipc::RunAllowedCommand = match ipc::decode_body("an allowed command to run", &body) {
        Ok(run) => run,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.daemon().run_allowed_command(crate::acting::asking(), run).await {
        Ok(asked) => answer(StatusCode::OK, &asked, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A session Job's word on a change to the environment. **The session is placed by the connection.**
pub(crate) async fn record_environment_change<D: Features>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let record: ipc::RecordEnvironmentChange = match ipc::decode_body("an environment change", &body) {
        Ok(record) => record,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.daemon().record_environment_change(crate::acting::asking(), record).await {
        Ok(round) => answer(StatusCode::OK, &round, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}
