//! A file in any copy, read and saved for the native file viewer, and an edit in his checkout handed to a
//! new Job: `read_file`, `save_file` and `start_job_with_edit`.
//!
//! **Bridge's alone.** None of the three is on the phone's list, a page's call is refused over the whole
//! listener, and the two writes are refused from inside a Job around the door.

use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use serde::Deserialize;

use crate::answers::{answer, refused, undecodable};
use crate::served::Served;

/// The most a save may weigh. Fleet refuses text over 8 MiB itself; JSON's escapes can make that text
/// heavier on the wire than on disk, so the cap is the message's and not 8 MiB.
pub(crate) const MOST_A_SAVE_MAY_BE: usize = crate::hosted_sessions::MOST_A_MESSAGE_MAY_BE;

/// `?manifest_id=`, `?session_id=` and `?path=` on `read_file`.
#[derive(Deserialize)]
pub(crate) struct WhichFile {
    #[serde(default)]
    manifest_id: Option<String>,
    #[serde(default)]
    session_id: Option<String>,
    path: String,
}

pub(crate) async fn read_file(State(served): State<Served>, Query(which): Query<WhichFile>) -> Response {
    match served
        .hosted_sessions()
        .read_file(
            which.manifest_id.map(ipc::ManifestId::carried),
            which.session_id.map(ipc::SessionId::carried),
            which.path,
        )
        .await
    {
        Ok(read) => answer(StatusCode::OK, &read, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn save_file(State(served): State<Served>, body: Bytes) -> Response {
    let save: ipc::SaveFile = match ipc::decode_body("a file to save", &body) {
        Ok(save) => save,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().save_file(save).await {
        Ok(saved) => answer(StatusCode::OK, &saved, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn start_job_with_edit(State(served): State<Served>, body: Bytes) -> Response {
    let start: ipc::StartJobWithEdit = match ipc::decode_body("an edit to hand to a job", &body) {
        Ok(start) => start,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().start_job_with_edit(start).await {
        Ok(started) => answer(StatusCode::OK, &started, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}
