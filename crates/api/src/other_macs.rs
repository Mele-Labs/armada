//! His other Macs over the router: what this Mac's Phone Gateway reads to send the other Mac, and what it hands
//! in from it. **Mounted whole by `crate::routes`**, which sits at the line count the gate reports.

use axum::body::Bytes;
use axum::extract::ws::{WebSocket, WebSocketUpgrade};
use axum::extract::{DefaultBodyLimit, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::Router;
use ipc::{Delivered, Missed, StreamMessage};
use serde::Deserialize;

use crate::answers::{answer, refused, undecodable};
use crate::served::Served;
use crate::sockets::{resync, send};
use crate::stream::Next;

/// The most a list handed in from another Mac may weigh: that Mac's whole list of Jobs, projects or reports, or one
/// event, which carries a Job's row whole. **Its every attachment rides in a Job's row**, so on 19 Nov one Mac's
/// Job list was 5 MB, past axum's 2 MB default, and nothing after it crossed.
pub(crate) const MOST_A_MAC_LIST_MAY_BE: usize = 64 * 1024 * 1024;

pub(crate) fn mounted() -> Router<Served> {
    Router::new()
        .route("/other_mac/sessions", get(share_sessions))
        .route("/other_mac/bug_reports", get(share_bug_reports))
        .route("/other_mac/preview_offers", get(share_preview_offers))
        .route("/other_mac/projects", get(share_projects))
        .route("/other_mac/project_act", post(project_act_from_mac).layer(DefaultBodyLimit::max(crate::hosted_sessions::MOST_A_MESSAGE_MAY_BE)))
        .route("/other_mac/act", post(crate::mac_acts::act_from_mac).layer(DefaultBodyLimit::max(crate::hosted_sessions::MOST_A_MESSAGE_MAY_BE)))
        .route("/other_mac/refresh_claim", post(hold_refresh_claim))
        .route("/other_mac/kit", get(share_kit))
        .route("/other_mac/kit_settle", post(kit_settle_from_mac))
        .route("/other_mac/home_layout", get(share_home_layout))
        .route("/other_macs/home_layout", put(hold_other_mac_home_layout))
        .route("/other_macs/kit", put(hold_other_mac_kit).layer(DefaultBodyLimit::max(MOST_A_MAC_LIST_MAY_BE)))
        .route("/other_mac/conversation", get(crate::mac_acts::share_job_conversation))
        .route("/sessions/move_to_mac", post(crate::mac_acts::move_job_to_mac))
        .route("/queued", get(crate::mac_acts::list_queued))
        .route("/queued/take_back", post(crate::mac_acts::take_back_queued))
        .route("/other_mac/events", get(share_events))
        .route("/other_mac/thread", get(share_job_thread))
        .route("/other_mac/first_mate_acts", get(share_first_mate_acts))
        .route("/other_mac/first_mate_undo", post(undo_first_mate_act_from_mac))
        .route("/other_mac/session", get(share_job_session))
        .route("/other_mac/artifacts", get(share_job_artifacts))
        .route("/other_mac/artifact_page", get(share_job_artifact_page))
        .route("/other_mac/margin", get(share_job_margin))
        .route("/other_mac/page", get(share_job_page))
        .route("/sessions/other_mac_page", post(open_other_mac_page))
        .route("/other_macs/sessions", put(hold_other_mac_sessions).layer(DefaultBodyLimit::max(MOST_A_MAC_LIST_MAY_BE)))
        .route("/other_macs/bug_reports", put(hold_other_mac_bug_reports).layer(DefaultBodyLimit::max(MOST_A_MAC_LIST_MAY_BE)))
        .route("/other_macs/preview_offers", put(hold_other_mac_preview_offers).layer(DefaultBodyLimit::max(MOST_A_MAC_LIST_MAY_BE)))
        .route("/other_macs/projects", put(hold_other_mac_projects).layer(DefaultBodyLimit::max(MOST_A_MAC_LIST_MAY_BE)))
        .route("/other_macs/event", post(hold_other_mac_event).layer(DefaultBodyLimit::max(MOST_A_MAC_LIST_MAY_BE)))
        .route("/other_macs/forget", post(forget_other_mac))
        .route("/other_macs/claims", put(hold_mac_claims))
        .merge(crate::mac_terminals::mounted())
}

async fn share_sessions(State(served): State<Served>) -> Response {
    match served.other_macs().share_sessions().await {
        Ok(list) => answer(StatusCode::OK, &list, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

async fn share_bug_reports(State(served): State<Served>) -> Response {
    match served.other_macs().share_bug_reports().await {
        Ok(reports) => answer(StatusCode::OK, &reports, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

async fn share_preview_offers(State(served): State<Served>) -> Response {
    match served.other_macs().share_preview_offers().await {
        Ok(offers) => answer(StatusCode::OK, &offers, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

async fn share_projects(State(served): State<Served>) -> Response {
    match served.other_macs().share_projects().await {
        Ok(projects) => answer(StatusCode::OK, &projects, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

async fn project_act_from_mac(State(served): State<Served>, body: Bytes) -> Response {
    let sent: ipc::ProjectActFromMac = match ipc::decode_body("a task act from another Mac", &body) {
        Ok(sent) => sent,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.other_macs().project_act_from_mac(sent).await {
        Ok(projects) => answer(StatusCode::OK, &projects, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `POST /other_mac/refresh_claim`: the Refresh the Mac named in `x-armada-mac` has under way, or word it ended.
async fn hold_refresh_claim(State(served): State<Served>, headers: axum::http::HeaderMap, body: Bytes) -> Response {
    let sent: ipc::RefreshClaimSent = match ipc::decode_body("a Refresh another Mac has under way", &body) {
        Ok(sent) => sent,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    let named = headers.get(crate::acting::MAC_HEADER).and_then(|one| one.to_str().ok()).map(str::trim).filter(|one| !one.is_empty());
    let Some(mac) = named else {
        return undecodable("a Refresh another Mac has under way names the Mac in x-armada-mac", served.run_id());
    };
    match served.other_macs().hold_refresh_claim(mac.to_string(), sent).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(refusal) => refused(refusal),
    }
}

async fn share_kit(State(served): State<Served>, headers: axum::http::HeaderMap) -> Response {
    let asking = headers.get(crate::acting::MAC_HEADER).and_then(|one| one.to_str().ok()).map(str::trim).filter(|one| !one.is_empty());
    match served.other_macs().share_kit(asking.map(str::to_string)).await {
        Ok(offer) => answer(StatusCode::OK, &offer, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

async fn hold_other_mac_kit(State(served): State<Served>, body: Bytes) -> Response {
    let held: ipc::OtherMacKit = match ipc::decode_body("another Mac's Kit", &body) {
        Ok(held) => held,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.other_macs_shared().hold_other_mac_kit(held).await {
        Ok(named) => answer(StatusCode::OK, &named, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

async fn share_home_layout(State(served): State<Served>) -> Response {
    match served.other_macs().share_home_layout().await {
        Ok(home) => answer(StatusCode::OK, &home, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

async fn hold_other_mac_home_layout(State(served): State<Served>, body: Bytes) -> Response {
    let held: ipc::OtherMacHomeLayout = match ipc::decode_body("another Mac's home layout", &body) {
        Ok(held) => held,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.other_macs().hold_other_mac_home_layout(held).await {
        Ok(named) => answer(StatusCode::OK, &named, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `POST /other_mac/kit_settle`: a Kit clash the Mac named in `x-armada-mac` settled.
async fn kit_settle_from_mac(State(served): State<Served>, headers: axum::http::HeaderMap, body: Bytes) -> Response {
    let settled: ipc::KitSettled = match ipc::decode_body("a Kit clash another Mac settled", &body) {
        Ok(settled) => settled,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    let named = headers.get(crate::acting::MAC_HEADER).and_then(|one| one.to_str().ok()).map(str::trim).filter(|one| !one.is_empty());
    let Some(mac) = named else {
        return undecodable("a Kit clash another Mac settled names the Mac in x-armada-mac", served.run_id());
    };
    match served.other_macs().kit_settle_from_mac(mac.to_string(), settled).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(refusal) => refused(refusal),
    }
}

/// `/events`, each event passed through the share filter: framed alike, so the Gateway reads both one way.
async fn share_events(State(served): State<Served>, upgrade: WebSocketUpgrade) -> Response {
    upgrade.on_upgrade(move |socket| watch(socket, served))
}

async fn watch(mut socket: WebSocket, served: Served) {
    // `/events`' order: subscribe, then resync.
    let mut subscription = served.events().subscribe();
    if !resync(&mut socket, &served).await {
        return;
    }
    while let Some(next) = subscription.next().await {
        let delivered = match next {
            Next::Send(Delivered { cursor, event }) => match served.other_macs().share_event(event).await {
                Some(event) => send(&mut socket, &StreamMessage::Event(Delivered { cursor, event })).await,
                None => true,
            },
            Next::Missed(dropped) => {
                send(&mut socket, &StreamMessage::Missed(Missed { dropped })).await && resync(&mut socket, &served).await
            }
        };
        if !delivered {
            return;
        }
    }
}

/// `?session_id=`, `?before=`, `?limit=` and `?upto=` on `share_job_thread`, as on `get_job_thread`.
#[derive(Deserialize)]
struct WhichThread {
    session_id: String,
    before: Option<String>,
    limit: Option<u32>,
    upto: Option<String>,
}

#[derive(Deserialize)]
struct WhichRecord {
    project: String,
    since: Option<String>,
}

async fn share_first_mate_acts(State(served): State<Served>, Query(which): Query<WhichRecord>) -> Response {
    match served.other_macs().share_first_mate_acts(which.project, which.since).await {
        Ok(acts) => answer(StatusCode::OK, &acts, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

async fn undo_first_mate_act_from_mac(State(served): State<Served>, body: Bytes) -> Response {
    let sent: ipc::FirstMateUndoFromMac = match ipc::decode_body("an Undo from another Mac", &body) {
        Ok(sent) => sent,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.other_macs_shared().undo_first_mate_act_from_mac(sent).await {
        Ok(act) => answer(StatusCode::OK, &act, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

async fn share_job_thread(State(served): State<Served>, Query(which): Query<WhichThread>) -> Response {
    let read = ipc::JobThreadRead {
        session_id: ipc::SessionId::carried(which.session_id),
        before: which.before,
        limit: which.limit,
        upto: which.upto,
    };
    match served.other_macs_shared().share_job_thread(read).await {
        Ok(thread) => answer(StatusCode::OK, &thread, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?session_id=`, `?last=` and `?before=` on `share_job_session`, as on `get_session`.
#[derive(Deserialize)]
struct WhichSession {
    session_id: String,
    last: Option<usize>,
    before: Option<String>,
}

async fn share_job_session(State(served): State<Served>, Query(which): Query<WhichSession>) -> Response {
    let window = which.last.map(|last| ipc::SessionWindow { last, before: which.before });
    match served.other_macs_shared().share_job_session(ipc::SessionId::carried(which.session_id), window).await {
        Ok(thread) => answer(StatusCode::OK, &thread, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?session_id=` on `share_job_artifacts`.
#[derive(Deserialize)]
struct WhichArtifacts {
    session_id: String,
}

async fn share_job_artifacts(State(served): State<Served>, Query(which): Query<WhichArtifacts>) -> Response {
    match served.other_macs().share_job_artifacts(ipc::SessionId::carried(which.session_id)).await {
        Ok(artifacts) => answer(StatusCode::OK, &artifacts, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?session_id=`, `?artifact=`, `?revision=` and `?host_kit=` on `share_job_artifact_page`, as on `get_artifact_page`.
#[derive(Deserialize)]
struct WhichArtifactPage {
    session_id: String,
    artifact: String,
    revision: Option<u32>,
    #[serde(default)]
    host_kit: bool,
}

async fn share_job_artifact_page(State(served): State<Served>, Query(which): Query<WhichArtifactPage>) -> Response {
    let job = ipc::SessionId::carried(which.session_id);
    match served.other_macs().share_job_artifact_page(job, which.artifact, which.revision, which.host_kit).await {
        Ok(page) => answer(StatusCode::OK, &page, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?session_id=` and `?document=` on `share_job_margin`, as on `get_margin_threads`.
#[derive(Deserialize)]
struct WhichMargin {
    session_id: String,
    document: String,
}

async fn share_job_margin(State(served): State<Served>, Query(which): Query<WhichMargin>) -> Response {
    let get = ipc::GetMarginThreads { session_id: ipc::SessionId::carried(which.session_id), document: which.document };
    match served.other_macs().share_job_margin(get).await {
        Ok(threads) => answer(StatusCode::OK, &threads, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?session_id=` and `?port=` on `share_job_page`.
#[derive(Deserialize)]
struct WhichPage {
    session_id: String,
    port: u16,
}

async fn share_job_page(State(served): State<Served>, Query(which): Query<WhichPage>) -> Response {
    match served.other_macs().share_job_page(ipc::SessionId::carried(which.session_id), which.port).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(refusal) => refused(refusal),
    }
}

async fn open_other_mac_page(State(served): State<Served>, body: Bytes) -> Response {
    let open: ipc::OpenOtherMacPage = match ipc::decode_body("a page of another Mac's Job to open", &body) {
        Ok(open) => open,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.other_macs().open_other_mac_page(open).await {
        Ok(opened) => answer(StatusCode::OK, &opened, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

async fn hold_other_mac_sessions(State(served): State<Served>, body: Bytes) -> Response {
    let held: ipc::OtherMacSessions = match ipc::decode_body("another Mac's Job rows", &body) {
        Ok(held) => held,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.other_macs().hold_other_mac_sessions(held).await {
        Ok(mac) => answer(StatusCode::OK, &mac, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

async fn hold_other_mac_projects(State(served): State<Served>, body: Bytes) -> Response {
    let held: ipc::OtherMacProjects = match ipc::decode_body("another Mac's projects", &body) {
        Ok(held) => held,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.other_macs_shared().hold_other_mac_projects(held).await {
        Ok(mac) => answer(StatusCode::OK, &mac, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

async fn hold_other_mac_bug_reports(State(served): State<Served>, body: Bytes) -> Response {
    let held: ipc::OtherMacBugReports = match ipc::decode_body("another Mac's bug reports", &body) {
        Ok(held) => held,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.other_macs().hold_other_mac_bug_reports(held).await {
        Ok(mac) => answer(StatusCode::OK, &mac, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

async fn hold_other_mac_preview_offers(State(served): State<Served>, body: Bytes) -> Response {
    let held: ipc::OtherMacPreviewOffers = match ipc::decode_body("another Mac's preview offers", &body) {
        Ok(held) => held,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.other_macs_shared().hold_other_mac_preview_offers(held).await {
        Ok(mac) => answer(StatusCode::OK, &mac, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

async fn hold_other_mac_event(State(served): State<Served>, body: Bytes) -> Response {
    let event: ipc::OtherMacEvent = match ipc::decode_body("an event from another Mac", &body) {
        Ok(event) => event,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.other_macs_shared().hold_other_mac_event(event).await {
        Ok(mac) => answer(StatusCode::OK, &mac, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

async fn forget_other_mac(State(served): State<Served>, body: Bytes) -> Response {
    let named: ipc::MacNamed = match ipc::decode_body("the Mac to forget", &body) {
        Ok(named) => named,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.other_macs().forget_other_mac(named).await {
        Ok(mac) => answer(StatusCode::OK, &mac, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

async fn hold_mac_claims(State(served): State<Served>, body: Bytes) -> Response {
    let held: ipc::MacClaimsWaiting = match ipc::decode_body("the Macs waiting to pair", &body) {
        Ok(held) => held,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.other_macs().hold_mac_claims(held).await {
        Ok(held) => answer(StatusCode::OK, &held, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}
