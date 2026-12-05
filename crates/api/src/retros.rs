//! `list_lessons`, and the acts on a Lesson. Since 23.12;
//! the acts and `?state=` since 23.26. `docs/concepts/retro.md`.

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use serde::Deserialize;

use crate::answers::{answer, refused, undecodable};
use crate::served::Served;

/// How many items `list_lessons` answers where `?most=` is absent.
const MOST: u32 = 200;

/// `?manifest_id=`, `?lands_in=`, `?state=` and `?most=` on `list_lessons`. A
/// `lands_in` or `state` that is not one of its values is refused, as any
/// query that will not read is. **`state` absent is `open`**: what a person has
/// not answered yet, and a Lesson once answered is listed where it was sent.
#[derive(Deserialize)]
pub(crate) struct Listing {
    #[serde(default)]
    manifest_id: Option<String>,
    #[serde(default)]
    lands_in: Option<ipc::LandsIn>,
    #[serde(default)]
    state: Option<ipc::LessonState>,
    #[serde(default)]
    most: Option<u32>,
}

/// The item an act names, by `Lesson::id`.
#[derive(Deserialize)]
pub(crate) struct NamedLesson {
    lesson_id: String,
}

/// The session a retro route names.
#[derive(Deserialize)]
pub(crate) struct NamedSession {
    session_id: String,
}

/// `?n=` on `get_session_retro`: the retro's number, as an item's id names it.
#[derive(Deserialize)]
pub(crate) struct WhichRetro {
    #[serde(default)]
    n: Option<i64>,
}

/// A retro of a Session: the one `?n=` names, or the newest.
pub(crate) async fn get_session_retro(
    State(served): State<Served>,
    Path(NamedSession { session_id }): Path<NamedSession>,
    Query(which): Query<WhichRetro>,
) -> Response {
    match served.retros().get_session_retro(session_id, which.n).await {
        Ok(retro) => answer(StatusCode::OK, &retro, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Write a Session's retro now. **Answers when it is written**, which takes a
/// model call.
pub(crate) async fn write_session_retro(
    State(served): State<Served>,
    Path(NamedSession { session_id }): Path<NamedSession>,
) -> Response {
    match served.retros_shared().write_session_retro(session_id).await {
        Ok(retro) => answer(StatusCode::OK, &retro, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The newest retro's *What it worked with* part. Empty until a retro is written.
pub(crate) async fn get_retro_worked_with(
    State(served): State<Served>,
    Path(NamedSession { session_id }): Path<NamedSession>,
) -> Response {
    match served.retros().get_retro_worked_with(session_id).await {
        Ok(worked) => answer(StatusCode::OK, &worked, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Hand the updates he ticked to the Job, as one message of his.
pub(crate) async fn hand_retro_worked_with(
    State(served): State<Served>,
    Path(NamedSession { session_id }): Path<NamedSession>,
    body: Bytes,
) -> Response {
    let hand: ipc::HandWorked = match ipc::decode_body("a hand of a retro's updates", &body) {
        Ok(hand) => hand,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.retros_shared().hand_retro_worked_with(session_id, hand).await {
        Ok(worked) => answer(StatusCode::OK, &worked, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Every written retro's items in one state, newest first.
pub(crate) async fn list_lessons(
    State(served): State<Served>,
    Query(listing): Query<Listing>,
) -> Response {
    let manifest = listing.manifest_id.map(ipc::ManifestId::carried);
    match served
        .retros()
        .list_lessons(
            manifest,
            listing.lands_in,
            listing.state,
            listing.most.unwrap_or(MOST),
        )
        .await
    {
        Ok(lessons) => answer(StatusCode::OK, &lessons, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}


/// Agree with an item by starting a Session on it. **Nothing is sent**: the
/// answer carries the Session and the draft of its first message.
pub(crate) async fn start_lesson_session(
    State(served): State<Served>,
    Path(NamedLesson { lesson_id }): Path<NamedLesson>,
) -> Response {
    match served.retros_shared().start_lesson_session(lesson_id).await {
        Ok(started) => answer(StatusCode::OK, &started, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Agree with several items by starting one Session on them all.
pub(crate) async fn start_lessons_session(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let start: ipc::StartLessonsSession = match ipc::decode_body("the items one Job takes", &body) {
        Ok(start) => start,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.retros_shared().start_lessons_session(start.lesson_ids).await {
        Ok(started) => answer(StatusCode::OK, &started, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Disagree with an item. The row stays, `discarded`.
pub(crate) async fn disagree_lesson(
    State(served): State<Served>,
    Path(NamedLesson { lesson_id }): Path<NamedLesson>,
) -> Response {
    match served.retros().disagree_lesson(lesson_id).await {
        Ok(lesson) => answer(StatusCode::OK, &lesson, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// File an issue for an item.
pub(crate) async fn file_lesson(
    State(served): State<Served>,
    Path(NamedLesson { lesson_id }): Path<NamedLesson>,
) -> Response {
    match served.retros().file_lesson(lesson_id).await {
        Ok(lesson) => answer(StatusCode::OK, &lesson, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Keep an item's line: in the Logbook, or for the first mate.
pub(crate) async fn keep_lesson(
    State(served): State<Served>,
    Path(NamedLesson { lesson_id }): Path<NamedLesson>,
) -> Response {
    match served.retros().keep_lesson(lesson_id).await {
        Ok(lesson) => answer(StatusCode::OK, &lesson, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Read the open items together and say which are worth a person's time.
/// **One model call, nothing stored.** The body may be left out.
pub(crate) async fn review_lessons(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let review: ipc::ReviewLessons = if body.is_empty() {
        ipc::ReviewLessons::default()
    } else {
        match ipc::decode_body("a lesson review", &body) {
            Ok(review) => review,
            Err(why) => return undecodable(&why.to_string(), served.run_id()),
        }
    };
    let manifest = review.manifest_id.map(ipc::ManifestId::carried);
    match served.retros().review_lessons(manifest).await {
        Ok(review) => answer(StatusCode::OK, &review, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Ask a question about one item, answered from its record.
pub(crate) async fn ask_lesson(
    State(served): State<Served>,
    Path(NamedLesson { lesson_id }): Path<NamedLesson>,
    body: Bytes,
) -> Response {
    let ask: ipc::LessonAsk = match ipc::decode_body("a question about an item", &body) {
        Ok(ask) => ask,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.retros().ask_lesson(lesson_id, ask).await {
        Ok(answered) => answer(StatusCode::OK, &answered, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}
