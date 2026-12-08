//! The build Fleet runs on: the read, the restart onto another, the revert to the one before, and the
//! snapshot of picked Jobs with its swap and keep.
//!
//! **No `Resolved` extractor and no path parameter**, `limiting`'s reason:
//! the build is Fleet's own, and no Job's. The change answers 202, because it
//! starts a restart that stops the Fleet answering it.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use ipc::{
    AnswerReadyToTry, ChangeFleetBuild, MarkBuildNoteLookedAt, PickFleetBuildJob, SendBuildNoteFeedback, SkipPreviewRefresh, SwitchOffCar, TryReadyToTry, UpdateMac,
};

use crate::answers::{answer, refused, undecodable};
use crate::served::Served;

/// Which build Fleet runs on, and where it stands against `origin/main`.
pub(crate) async fn get_fleet_build(State(served): State<Served>) -> Response {
    match served.queries().get_fleet_build().await {
        Ok(report) => answer(StatusCode::OK, &report, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The branches Jobs offered for the preview and the one Refresh row.
pub(crate) async fn get_preview_offers(State(served): State<Served>) -> Response {
    match served.queries().get_preview_offers().await {
        Ok(offers) => answer(StatusCode::OK, &offers, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Skip the Refresh row with this id until the set of ready offers changes.
pub(crate) async fn skip_preview_refresh(State(served): State<Served>, body: Bytes) -> Response {
    let asked: SkipPreviewRefresh = match ipc::decode_body("a Refresh row to skip", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.commands().skip_preview_refresh(asked).await {
        Ok(skipped) => answer(StatusCode::OK, &skipped, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The notes of the branches the running preview build holds.
pub(crate) async fn get_build_notes(State(served): State<Served>) -> Response {
    match served.queries().get_build_notes().await {
        Ok(notes) => answer(StatusCode::OK, &notes, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Mark the note of a (branch, tip) looked at, and answer the notes now.
pub(crate) async fn mark_build_note_looked_at(State(served): State<Served>, body: Bytes) -> Response {
    let asked: MarkBuildNoteLookedAt = match ipc::decode_body("a note to mark looked at", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.commands_shared().mark_build_note_looked_at(asked).await {
        Ok(notes) => answer(StatusCode::OK, &notes, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Send the owner's words on a note to its Job, or to a new one where it has ended.
pub(crate) async fn send_build_note_feedback(State(served): State<Served>, body: Bytes) -> Response {
    let asked: SendBuildNoteFeedback = match ipc::decode_body("feedback on a note", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.commands_shared().send_build_note_feedback(asked).await {
        Ok(sent) => answer(StatusCode::OK, &sent, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// His answer on a Ready to try card in a Job's thread, and the card as it stands after. **A card of a Job another Mac
/// holds is answered there**, where the build he runs here holds its branch at its tip. The route is his alone, so no
/// Job's call reaches this.
pub(crate) async fn answer_ready_to_try(State(served): State<Served>, body: Bytes) -> Response {
    let asked: AnswerReadyToTry = match ipc::decode_body("an answer on a ready to try card", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    if let Some(mac) = served.other_macs().mac_holding_job(asked.session_id.as_str()).await {
        let act = match served.other_macs().ready_in_this_build(&mac, &asked).await {
            Ok(false) => ipc::JobAct::ReadyAnswer(asked),
            Ok(true) => ipc::JobAct::ReadyAnswerUnread(asked),
            Err(refusal) => return refused(refusal),
        };
        return crate::mac_acts::across(&served, mac, act).await;
    }
    match served.commands_shared().answer_ready_to_try(asked).await {
        Ok(card) => answer(StatusCode::OK, &card, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// His switch that takes a car off the train, so the next build leaves it out. The route is his alone, so no Job's call
/// reaches this.
pub(crate) async fn switch_off_car(State(served): State<Served>, body: Bytes) -> Response {
    let asked: SwitchOffCar = match ipc::decode_body("a car to switch off the train", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.commands_shared().switch_off_car(asked).await {
        Ok(switched) => answer(StatusCode::OK, &switched, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// His press of Try it on a Ready to try card, answered once its steps have begun. **Served only by the Fleet that
/// holds the Job**: a card of a Job another Mac holds is tried there, so no Mac is forwarded to. The route is his
/// alone, so no Job's call reaches this.
pub(crate) async fn try_ready_to_try(State(served): State<Served>, body: Bytes) -> Response {
    let asked: TryReadyToTry = match ipc::decode_body("a press of Try it on a ready to try card", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.commands_shared().try_ready_to_try(asked).await {
        Ok(started) => answer(StatusCode::OK, &started, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Start a restart onto `main` or the preview, and answer that it has begun.
pub(crate) async fn change_fleet_build(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let asked: ChangeFleetBuild = match ipc::decode_body("build to change to", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.commands().change_fleet_build(asked).await {
        Ok(changing) => answer(StatusCode::ACCEPTED, &changing, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Move this Mac, another of his Macs, or both onto one build, keeping running Jobs, and answer that it has begun.
pub(crate) async fn update_mac(State(served): State<Served>, body: Bytes) -> Response {
    let asked: UpdateMac = match ipc::decode_body("a Mac to update", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.commands().update_mac(asked).await {
        Ok(changing) => answer(StatusCode::ACCEPTED, &changing, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Start the undo of the last restart, and answer that it has begun. No body: the build reverted
/// to is the one `builds/previous` names.
pub(crate) async fn revert_fleet_build(State(served): State<Served>) -> Response {
    match served.commands().revert_fleet_build().await {
        Ok(reverting) => answer(StatusCode::ACCEPTED, &reverting, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Pick a Job's branch for the next snapshot, or take it out, and start building the snapshot.
pub(crate) async fn pick_fleet_build_job(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let asked: PickFleetBuildJob = match ipc::decode_body("a branch to pick for the snapshot", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.commands().pick_fleet_build_job(asked).await {
        Ok(snapshotting) => answer(StatusCode::ACCEPTED, &snapshotting, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Start the swap onto the kept snapshot, and answer that it has begun. No body: the build swapped
/// onto is the one `snapshot` names.
pub(crate) async fn swap_fleet_build(State(served): State<Served>) -> Response {
    match served.commands().swap_fleet_build().await {
        Ok(swapping) => answer(StatusCode::ACCEPTED, &swapping, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Keep the running build's tried Jobs, and answer the titles of the Jobs told to land them.
pub(crate) async fn keep_fleet_build(State(served): State<Served>) -> Response {
    match served.commands_shared().keep_fleet_build().await {
        Ok(kept) => answer(StatusCode::OK, &kept, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}
