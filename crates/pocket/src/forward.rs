//! The thread and reply routes: each a listed `/api/<path>` sent to Fleet's
//! `/<path>` with its query and body as the phone signed them, and Fleet's
//! status, type and body handed back as they came.
//!
//! **Nothing here reads the body.** Fleet decodes it and refuses what it does
//! not take, so a field Fleet adds reaches the phone without a change here.

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{header, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;

use crate::reads::{port, refusal, NOT_ANSWERING};
use crate::{fleet_client, Gateway};

/// Every phone path handed to Fleet as it is, with its method. **Fleet's phone filter rules on each by its path
/// without `/api`**, and a Fleet test asks each through a real Gateway, so a path added here with no ruling fails
/// there and not on his phone, as Refresh preview did: an empty 404 the phone read as a Mac not answering.
pub const FORWARDED: &[(Method, &str)] = &[
    // What waits for a Mac asleep, and taking it back: Fleet's own lists and refusals, as they are.
    (Method::GET, "/api/queued"),
    (Method::POST, "/api/queued/take_back"),
    (Method::GET, "/api/sessions/shown"),
    (Method::GET, "/api/sessions/kept_styles"),
    (Method::POST, "/api/sessions/ask/answer"),
    (Method::POST, "/api/sessions/waiting/answer"),
    // A Job's quiz round: the round sent back, and the person's words on one question.
    (Method::POST, "/api/sessions/quiz/answer"),
    (Method::POST, "/api/sessions/quiz/discuss"),
    (Method::POST, "/api/sessions/plan/approve"),
    (Method::POST, "/api/sessions/plan/changes"),
    (Method::POST, "/api/sessions/sketch/answer"),
    (Method::POST, "/api/sessions/document/answer"),
    (Method::POST, "/api/sessions/message"),
    (Method::POST, "/api/sessions/begin"),
    (Method::POST, "/api/sessions/stop"),
    (Method::POST, "/api/sessions/stop_running"),
    (Method::POST, "/api/sessions/pause"),
    (Method::POST, "/api/sessions/resume"),
    (Method::POST, "/api/sessions/close"),
    (Method::POST, "/api/sessions/tune"),
    (Method::POST, "/api/sessions/run/start"),
    (Method::POST, "/api/sessions/waiting/dismiss"),
    (Method::POST, "/api/sessions/change_waiting"),
    (Method::POST, "/api/sessions/start_waiting"),
    (Method::POST, "/api/sessions/change_places"),
    // A Job's artifacts, drawn and answered on the phone. The page is sealed `text/html`, and `forward` hands its type back.
    (Method::GET, "/api/sessions/artifacts"),
    (Method::GET, "/api/sessions/artifacts/page"),
    // A page written as blocks, as the Job wrote it, which the phone draws itself.
    (Method::GET, "/api/sessions/artifacts/page/source"),
    // A prototype the Mac drew as a PNG a state: whether it is drawn, then each picture, its `image/png` handed back as it came.
    (Method::GET, "/api/sessions/artifacts/prototype"),
    (Method::GET, "/api/sessions/artifacts/prototype/picture"),
    (Method::POST, "/api/sessions/artifacts/part/answer"),
    (Method::POST, "/api/sessions/artifacts/press"),
    (Method::POST, "/api/sessions/artifacts/vote"),
    (Method::POST, "/api/sessions/artifacts/seen"),
    (Method::GET, "/api/sessions/thread"),
    (Method::GET, "/api/sessions/job_map"),
    (Method::GET, "/api/sessions/repository_file"),
    (Method::POST, "/api/sessions/ready_to_try/answer"),
    // To review: every Job's asks in one list, and the two answers no other phone route carries.
    (Method::GET, "/api/sessions/to_review"),
    (Method::POST, "/api/sessions/items/answer"),
    (Method::POST, "/api/sessions/waiting/done"),
    // A pick on one of Fleet's own asks in To review, which no Job holds.
    (Method::POST, "/api/sessions/fleet_asks/answer"),
    // The Judge on demand: a press, a note sent or dismissed, a reading opened, and the judge types a press offers.
    (Method::POST, "/api/sessions/judge"),
    (Method::POST, "/api/sessions/judge/send"),
    (Method::POST, "/api/sessions/judge/dismiss"),
    (Method::POST, "/api/sessions/judge/read"),
    (Method::GET, "/api/judge_types/:repository"),
    (Method::GET, "/api/plan_usage"),
    // Refresh preview: Fleet's own refusals and its both-Macs refresh, as they are.
    (Method::POST, "/api/fleet/build/change"),
    // What each offered branch's check found and whether the running build holds it, cut to the Jobs it sees.
    (Method::GET, "/api/fleet/build/offers"),
    // Bridge's model list reads Fleet's `/models` too, so the path maps as it is.
    (Method::GET, "/api/models"),
    // A project's features, which a Job's message box offers on `@`, and with them the design catalogue the Job reads and
    // the live artifacts of its project's Jobs.
    (Method::GET, "/api/features"),
    (Method::GET, "/api/sessions/design_catalogue"),
    (Method::GET, "/api/sessions/project_artifacts"),
    // A project's first mate, as he reads and sets it: its contract and the examples it wrote for each line, its
    // errands, the reminders it keeps, what it did and his Undo, the starts it holds, his notes, and an item put Later.
    // Its own acts, such as settling a note or a start, stay off the phone.
    (Method::GET, "/api/projects/project/:project/first_mate"),
    (Method::POST, "/api/projects/project/:project/first_mate"),
    (Method::GET, "/api/projects/project/:project/first_mate/brings_examples"),
    (Method::GET, "/api/projects/project/:project/first_mate/errands"),
    (Method::GET, "/api/projects/project/:project/first_mate/reminders"),
    (Method::GET, "/api/projects/project/:project/first_mate/acts"),
    (Method::POST, "/api/projects/project/:project/first_mate/acts/:act/undo"),
    (Method::GET, "/api/projects/project/:project/first_mate/starts"),
    // A project's ideas: the projects that carry them, an idea's page, and a new one added.
    (Method::GET, "/api/projects"),
    (Method::GET, "/api/projects/:project/pages/:page"),
    (Method::POST, "/api/projects/tasks"),
    (Method::GET, "/api/first_mate/notes"),
    (Method::POST, "/api/sessions/waiting/later"),
];

/// [`FORWARDED`], each to [`forward`].
pub(crate) fn routes() -> Router<Gateway> {
    FORWARDED.iter().fold(Router::new(), |router, (method, path)| {
        // A message and an answer carry the pictures attached to them, past axum's 2 MB default, as far as the signing reads.
        let handler = (if *method == Method::GET { get(forward) } else { post(forward) })
            .layer(DefaultBodyLimit::max(crate::signing::BODY_LIMIT));
        router.route(path, handler)
    })
}

/// Fleet's path for a listed phone path: the same, without `/api`.
pub(crate) fn fleet_target(uri: &Uri) -> &str {
    let whole = uri.path_and_query().map_or(uri.path(), |p| p.as_str());
    whole.strip_prefix("/api").unwrap_or(whole)
}

pub async fn forward(State(gateway): State<Gateway>, method: Method, uri: Uri, body: Bytes) -> Response {
    send_to(&gateway, &method, fleet_target(&uri), &body).await
}

/// [`forward`] to a Fleet path the phone's own does not map to: its body only for a POST.
pub(crate) async fn send_to(gateway: &Gateway, method: &Method, target: &str, body: &[u8]) -> Response {
    let port = match port(gateway) {
        Ok(port) => port,
        Err(refused) => return refused,
    };
    let sent = (*method == Method::POST).then_some(body);
    let answer = match fleet_client::send(port, method.as_str(), target, sent).await {
        Ok(answer) => answer,
        Err(_) => return refusal(StatusCode::SERVICE_UNAVAILABLE, NOT_ANSWERING),
    };
    let status = StatusCode::from_u16(answer.status).unwrap_or(StatusCode::BAD_GATEWAY);
    let kind = answer.content_type.unwrap_or_else(|| String::from("application/json"));
    (status, [(header::CONTENT_TYPE, kind)], answer.body).into_response()
}
