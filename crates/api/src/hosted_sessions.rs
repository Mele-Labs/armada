//! The routes of a session Bridge hosts. Since 23.49.
//! `docs/concepts/session.md`.

use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::Extension;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;

use crate::answers::{answer, refused, undecodable};
use crate::mac_acts::across;
use crate::door::DoorCalled;
use crate::receipts::Receipt;
use crate::served::Served;

pub(crate) async fn start_session(
    State(served): State<Served>,
    door: Option<Extension<DoorCalled>>,
    body: Bytes,
) -> Response {
    let on: ipc::StartOn = match ipc::decode_body("a job to start", &body) {
        Ok(on) => on,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    let mut start = on.start;
    // A Job on your words may act as the person, so only Bridge may start one: a body that came
    // through the agent door is read as a plain Job whatever it says.
    if door.is_some() {
        start.on_your_words = None;
    }
    if let Some(mac) = on.mac {
        return across(&served, mac, ipc::JobAct::Start(start)).await;
    }
    match served.hosted_sessions_shared().start_session_reading(start).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The person dispatches work: a Job, or the Operator's hold of it. 200 with `JobDispatched`.
pub(crate) async fn dispatch_job(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let on: ipc::DispatchOn = match ipc::decode_body("work to dispatch", &body) {
        Ok(on) => on,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    let dispatch = on.job;
    if let Some(mac) = on.mac {
        return across(&served, mac, ipc::JobAct::Dispatch(dispatch)).await;
    }
    match served.hosted_sessions_shared().dispatch_job(dispatch).await {
        Ok(dispatched) => answer(StatusCode::OK, &dispatched, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The dispatches kept for later. 200 with `ParkedIdeas`.
pub(crate) async fn list_parked_ideas(State(served): State<Served>) -> Response {
    match served.hosted_sessions_shared().list_parked_ideas().await {
        Ok(ideas) => answer(StatusCode::OK, &ideas, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// One press removes an idea. 200 with the ideas left; 422 where none is kept under the id.
pub(crate) async fn remove_parked_idea(State(served): State<Served>, body: Bytes) -> Response {
    let remove: ipc::RemoveParkedIdea = match ipc::decode_body("an idea to remove", &body) {
        Ok(remove) => remove,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().remove_parked_idea(remove).await {
        Ok(ideas) => answer(StatusCode::OK, &ideas, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The person hands a group of a Session's plan to a linked Session. 200 with `SessionHeld`.
pub(crate) async fn hand_to_session(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let hand: ipc::HandToSession = match ipc::decode_body("a group to hand to a job", &body) {
        Ok(hand) => hand,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().hand_to_session(hand).await {
        Ok(held) => answer(StatusCode::OK, &held, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The proposer reads a brief that tags a Session for the wait it names. 200 with `WaitReading`.
pub(crate) async fn read_session_wait(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let read: ipc::ReadSessionWait = match ipc::decode_body("a brief to read for a wait", &body) {
        Ok(read) => read,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().read_session_wait(read).await {
        Ok(reading) => answer(StatusCode::OK, &reading, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The person starts a waiting Session at once. 200 with the `SessionRecord`.
pub(crate) async fn start_waiting_now(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let start: ipc::StartWaitingNow = match ipc::decode_body("a waiting job to start", &body) {
        Ok(start) => start,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().start_waiting_now(start).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Whether a Job may send its `SendMessage`, asked by the mod before the tool runs. **Placed by
/// the connection**, or by the body's `session_id` for a Job in a terminal.
pub(crate) async fn message_reach(
    State(served): State<Served>,
    peer: Option<axum::extract::ConnectInfo<std::net::SocketAddr>>,
    body: Bytes,
) -> Response {
    let to: ipc::MessageTo = match ipc::decode_body("an address to message", &body) {
        Ok(to) => to,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    let caller = peer.map_or_else(crate::Caller::unplaceable, |peer| crate::Caller::at(peer.0));
    match served.hosted_sessions_shared().message_reach(caller, to).await {
        Ok(reach) => answer(StatusCode::OK, &reach, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The live Jobs with no process that the CLI's own `ListAgents` leaves out. **Placed by the
/// connection**, or by `?session_id=` for a Job in a terminal, so the asking Job is not among them.
pub(crate) async fn quiet_jobs(
    State(served): State<Served>,
    peer: Option<axum::extract::ConnectInfo<std::net::SocketAddr>>,
    Query(of): Query<ipc::QuietJobsOf>,
) -> Response {
    let caller = peer.map_or_else(crate::Caller::unplaceable, |peer| crate::Caller::at(peer.0));
    match served.hosted_sessions_shared().quiet_jobs(caller, of).await {
        Ok(quiet) => answer(StatusCode::OK, &quiet, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The most a message may weigh. Its pictures and files ride inside it as base64, and one
/// Retina screenshot is past axum's 2 MB default on its own.
pub(crate) const MOST_A_MESSAGE_MAY_BE: usize = 64 * 1024 * 1024;

/// **202**: the message is taken and the reply is not here yet.
pub(crate) async fn send_session_message(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let sent: ipc::SendSessionMessageBody = match ipc::decode_body("a message to a job", &body) {
        Ok(sent) => sent,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    if let Some(mac) = served.other_macs().mac_holding_job(sent.message.session_id.as_str()).await {
        return across(&served, mac, ipc::JobAct::Message(sent)).await;
    }
    match served.hosted_sessions_shared().send_session_message_aiming(sent.message, sent.aim).await {
        Ok(record) => answer(StatusCode::ACCEPTED, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// **202**, as a message is: the edit is taken, and the reply is the thread's.
pub(crate) async fn edit_session_message(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let edit: ipc::EditSessionMessage = match ipc::decode_body("an edit to a message", &body) {
        Ok(edit) => edit,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().edit_session_message(edit).await {
        Ok(record) => answer(StatusCode::ACCEPTED, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// **202**, as a message is: the note is taken, with the lines it was handed, and the reply is the
/// thread's.
pub(crate) async fn send_session_note(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let note: ipc::SendSessionNote = match ipc::decode_body("a note to a session", &body) {
        Ok(note) => note,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().send_session_note(note).await {
        Ok(sent) => answer(StatusCode::ACCEPTED, &sent, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// **202**, as one note is: the notes are taken as one turn, with each note's lines. **Passed on to
/// the Mac that holds the Job**, as a message is.
pub(crate) async fn send_session_notes(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let notes: ipc::SendSessionNotes = match ipc::decode_body("notes to a session", &body) {
        Ok(notes) => notes,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    if let Some(mac) = served.other_macs().mac_holding_job(notes.session_id.as_str()).await {
        return across(&served, mac, ipc::JobAct::Notes(notes)).await;
    }
    match served.hosted_sessions_shared().send_session_notes(notes).await {
        Ok(sent) => answer(StatusCode::ACCEPTED, &sent, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// **202**: notes on a screen, sent to the live Jobs on the features that own its files, or to a Job started for them.
pub(crate) async fn send_notes_to_features(State(served): State<Served>, body: Bytes) -> Response {
    let sent: ipc::SendNotesToFeatures = match ipc::decode_body("notes to a screen's features", &body) {
        Ok(sent) => sent,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().send_notes_to_features(sent).await {
        Ok(routed) => answer(StatusCode::ACCEPTED, &routed, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn answer_session_ask(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let said: ipc::AnswerSessionAsk = match ipc::decode_body("an answer to a job's ask", &body) {
        Ok(said) => said,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    if let Some(mac) = served.other_macs().mac_holding_job(said.session_id.as_str()).await {
        return across(&served, mac, ipc::JobAct::AskAnswer(said)).await;
    }
    match served.hosted_sessions().answer_session_ask(said).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The person settles one thing a session waits on. 200 with the row; 409 where nothing holds it.
pub(crate) async fn answer_waiting(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let said: ipc::AnswerWaiting = match ipc::decode_body("an answer to what a job waits on", &body) {
        Ok(said) => said,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    if let Some(mac) = served.other_macs().mac_holding_job(said.session_id.as_str()).await {
        return across(&served, mac, ipc::JobAct::WaitingAnswer(said)).await;
    }
    match served.hosted_sessions_shared().answer_waiting(said).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The person answers a thing a session waits on by parts picked across its pictures. 200 with the row; 409
/// where nothing holds it; 422 for no part or a part the item's pictures lack.
pub(crate) async fn answer_waiting_parts(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let said: ipc::AnswerWaitingParts = match ipc::decode_body("parts picked for what a job waits on", &body) {
        Ok(said) => said,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    if let Some(mac) = served.other_macs().mac_holding_job(said.session_id.as_str()).await {
        return across(&served, mac, ipc::JobAct::WaitingAnswerParts(said)).await;
    }
    match served.hosted_sessions_shared().answer_waiting_parts(said).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The person gives back a slot another Job holds, to the Job whose full-pool call lists it. 200 with the
/// waiting Job's row; 409 where the call is gone, the holder runs or holds work, or the slot changed hands.
pub(crate) async fn free_slot(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let free: ipc::FreeSlot = match ipc::decode_body("the freeing of a held slot", &body) {
        Ok(free) => free,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().free_slot(free).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The person moves a Job waiting to start to another place. 200 with its row; 422 while the
/// Operator is off, where it is not waiting, or where the place is not in its line.
pub(crate) async fn move_in_line(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let moved: ipc::MoveInLine = match ipc::decode_body("a move in Waiting to start", &body) {
        Ok(moved) => moved,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().move_in_line(moved).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// One message from the person to the Operator. 200 with what it said; 422 while it is off, at the
/// day's ceiling, or where the call came back with nothing.
pub(crate) async fn talk_to_operator(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let talk: ipc::operator_talk::TalkToOperator = match ipc::decode_body("a message to the Operator", &body) {
        Ok(talk) => talk,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().talk_to_operator(talk).await {
        Ok(said) => answer(StatusCode::OK, &said, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The conversation with the Operator so far.
pub(crate) async fn operator_talk(State(served): State<Served>) -> Response {
    match served.hosted_sessions_shared().operator_talk().await {
        Ok(talk) => answer(StatusCode::OK, &talk, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The Operator's page: Your turn and the digest beside it.
pub(crate) async fn operator_page(State(served): State<Served>) -> Response {
    match served.hosted_sessions_shared().operator_page().await {
        Ok(page) => answer(StatusCode::OK, &page, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// One press on an item of Your turn. 200 with what it did and the page; 404 where no open item has the
/// id, 422 where the answer is not offered on it or the Operator is off.
pub(crate) async fn operator_answer(State(served): State<Served>, body: Bytes) -> Response {
    let press: ipc::operator_page::OperatorAnswerPress = match ipc::decode_body("an answer to an item of Your turn", &body) {
        Ok(press) => press,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().operator_answer(press).await {
        Ok(answered) => answer(StatusCode::OK, &answered, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Your turn as he dragged it. 200 with the page.
pub(crate) async fn operator_turn_order(State(served): State<Served>, body: Bytes) -> Response {
    let order: ipc::operator_page::OperatorTurnOrder = match ipc::decode_body("an order of Your turn", &body) {
        Ok(order) => order,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().operator_turn_order(order).await {
        Ok(page) => answer(StatusCode::OK, &page, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// One item goes last for the rest of the local day. 200 with the page; 404 where no open item has the id.
pub(crate) async fn operator_later(State(served): State<Served>, body: Bytes) -> Response {
    let later: ipc::operator_page::OperatorLater = match ipc::decode_body("an item put Later", &body) {
        Ok(later) => later,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().operator_later(later).await {
        Ok(page) => answer(StatusCode::OK, &page, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Bridge's window came to the front. 200 at once, saying whether the page's top line is being rewritten.
pub(crate) async fn operator_in_front(State(served): State<Served>) -> Response {
    match served.hosted_sessions_shared().operator_in_front().await {
        Ok(front) => answer(StatusCode::OK, &front, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// An error Bridge showed the person, handed to the Operator. 200 whatever became of it: `repeated` says
/// whether it was already with the Operator that day.
pub(crate) async fn report_bridge_error(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let error: ipc::operator_errors::ReportBridgeError = match ipc::decode_body("an error Bridge showed the person", &body) {
        Ok(error) => error,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().report_bridge_error(error).await {
        Ok(taken) => answer(StatusCode::OK, &taken, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The person presses to have an order stand. 200 with the orders; 422 while the Operator is off, or
/// where the form names what Fleet does not know.
pub(crate) async fn confirm_operator_order(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let confirm: ipc::operator_talk::ConfirmOperatorOrder = match ipc::decode_body("a standing order", &body) {
        Ok(confirm) => confirm,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().confirm_operator_order(confirm).await {
        Ok(orders) => answer(StatusCode::OK, &orders, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The standing orders in force now.
pub(crate) async fn operator_orders(State(served): State<Served>) -> Response {
    match served.hosted_sessions_shared().operator_orders().await {
        Ok(orders) => answer(StatusCode::OK, &orders, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// One press removes an order. 200 with the orders; 422 where it is not standing.
pub(crate) async fn remove_operator_order(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let remove: ipc::operator_talk::RemoveOperatorOrder = match ipc::decode_body("a standing order's removal", &body) {
        Ok(remove) => remove,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().remove_operator_order(remove).await {
        Ok(orders) => answer(StatusCode::OK, &orders, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The person drops one thing a session waits on for good. 200 with the row; 409 where nothing holds it.
pub(crate) async fn dismiss_waiting(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let dismiss: ipc::DismissWaiting = match ipc::decode_body("a dismissal of what a job waits on", &body) {
        Ok(dismiss) => dismiss,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().dismiss_waiting(dismiss).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// His verdict on several items that ask for his approval. 200 with one outcome per item, even where some are refused;
/// 422 for a body that does not decode. **An item whose Job another Mac holds is refused here**, not sent on.
pub(crate) async fn answer_items(State(served): State<Served>, body: Bytes) -> Response {
    let said: ipc::AnswerItems = match ipc::decode_body("verdicts on waiting items", &body) {
        Ok(said) => said,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    let elsewhere = held_elsewhere(&served, said.items.iter().map(|one| one.session_id.as_str())).await;
    answer(StatusCode::OK, &served.hosted_sessions_shared().answer_items(said, elsewhere).await, served.run_id())
}

/// Several items that ask for his approval, off his list with no verdict. 200 and 422 as for [`answer_items`].
pub(crate) async fn dismiss_items(State(served): State<Served>, body: Bytes) -> Response {
    let said: ipc::DismissItems = match ipc::decode_body("waiting items to pass on", &body) {
        Ok(said) => said,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    let elsewhere = held_elsewhere(&served, said.items.iter().map(|one| one.session_id.as_str())).await;
    answer(StatusCode::OK, &served.hosted_sessions_shared().dismiss_items(said, elsewhere).await, served.run_id())
}

/// Per item, the refusal for a Job another of his Macs holds: a batch is not sent on in pieces.
async fn held_elsewhere<'a>(served: &Served, jobs: impl Iterator<Item = &'a str>) -> Vec<Option<ipc::ItemSettled>> {
    let mut refused = Vec::new();
    for job in jobs {
        refused.push(served.other_macs().mac_holding_job(job).await.map(|mac| ipc::ItemSettled::Refused {
            code: String::from("fleet.items_on_another_mac"),
            message: format!("the Job is held on {mac}: answer it there"),
        }));
    }
    refused
}

/// The person did what an agent's item asked of him. 200 with the row; 409 where nothing holds the item, 422 for an item the
/// agent did not state.
pub(crate) async fn done_waiting(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let done: ipc::DoneWaiting = match ipc::decode_body("that a thing a job waits on is done", &body) {
        Ok(done) => done,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().done_waiting(done).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The person turns a draft into a Document. 200 with the page's name and path; 404 for a draft the job has
/// none of, 409 for one settled or a job with no worktree, 422 for a proposal's draft.
pub(crate) async fn convert_draft_to_document(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let convert: ipc::ConvertDraftToDocument = match ipc::decode_body("a draft to turn into a document", &body) {
        Ok(convert) => convert,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().convert_draft_to_document(convert).await {
        Ok(page) => answer(StatusCode::OK, &page, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The Job sends one round of a quiz. 200 with the round's id and number, which `next` says to end the turn on; 422 for a
/// round that breaks a rule, naming each, or a call that places no session. **The session is placed by the connection.**
pub(crate) async fn quiz<D: HostedSessions>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let send: ipc::SendQuizRound = match ipc::decode_body("a quiz round to send", &body) {
        Ok(send) => send,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.shared().send_quiz_round(crate::acting::asking(), send).await {
        Ok(sent) => answer(StatusCode::OK, &sent, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The person sends a round of a quiz back, with how he ends it. 200 with the row; 404 for a round the job has none of,
/// 409 for one answered already, 422 for an answer to no question of the round.
pub(crate) async fn answer_quiz_round<D: HostedSessions>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let said: ipc::AnswerQuizRound = match ipc::decode_body("an answer to a round of a quiz", &body) {
        Ok(said) => said,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.shared().answer_quiz_round(said).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The person talks to the job about one question of a quiz. 200 with the row; 404 for a round or question the job has
/// none of, 422 for no words.
pub(crate) async fn discuss_quiz_question<D: HostedSessions>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let said: ipc::DiscussQuizQuestion = match ipc::decode_body("words on a question of a quiz", &body) {
        Ok(said) => said,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.shared().discuss_quiz_question(said).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The person lets an item he closed wait again. 200 with the row; 409 where no closed item has the id;
/// 422 where it would not wait again.
pub(crate) async fn reopen_waiting(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let reopen: ipc::ReopenWaiting = match ipc::decode_body("a reopening of what a job waited on", &body) {
        Ok(reopen) => reopen,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().reopen_waiting(reopen).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The person says a question Fleet read from a reply is one. 200 with the row; 409 where nothing holds
/// the item, and where it was not read from a reply.
pub(crate) async fn confirm_waiting(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let confirm: ipc::ConfirmWaiting = match ipc::decode_body("a confirmation of what a job waits on", &body) {
        Ok(confirm) => confirm,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().confirm_waiting(confirm).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The person says a follow-up is one. 200 with the row; 409 where nothing open holds it.
pub(crate) async fn confirm_later(State(served): State<Served>, body: Bytes) -> Response {
    let confirm: ipc::ConfirmLater = match ipc::decode("a confirmation of a follow-up", &body) {
        Ok(confirm) => confirm,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().confirm_later(confirm).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The newest reading of the plan's windows.
pub(crate) async fn get_plan_usage(State(served): State<Served>) -> Response {
    match served.hosted_sessions().get_plan_usage().await {
        Ok(usage) => answer(StatusCode::OK, &usage, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Where the default model's step down stands.
pub(crate) async fn get_model_downshift(State(served): State<Served>) -> Response {
    match served.hosted_sessions().get_model_downshift().await {
        Ok(state) => answer(StatusCode::OK, &state, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The owner takes the lower default. 200 with the state; 409 where nothing is offered.
pub(crate) async fn accept_downshift(State(served): State<Served>) -> Response {
    match served.hosted_sessions().accept_downshift().await {
        Ok(state) => answer(StatusCode::OK, &state, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The owner puts the default back. 200 with the state; 409 unless shifted or reset.
pub(crate) async fn restore_downshift(State(served): State<Served>) -> Response {
    match served.hosted_sessions().restore_downshift().await {
        Ok(state) => answer(StatusCode::OK, &state, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The owner keeps the lower default after the reset. 200 with the state; 409 unless reset.
pub(crate) async fn keep_downshift(State(served): State<Served>) -> Response {
    match served.hosted_sessions().keep_downshift().await {
        Ok(state) => answer(StatusCode::OK, &state, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The owner sets the default by hand. 200 with the state; 409 unless offered.
pub(crate) async fn settle_downshift(State(served): State<Served>) -> Response {
    match served.hosted_sessions().settle_downshift().await {
        Ok(state) => answer(StatusCode::OK, &state, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Whether the agents' account is signed out, and whether Fleet is signing it in.
pub(crate) async fn get_agent_sign_in(State(served): State<Served>) -> Response {
    match served.hosted_sessions().get_agent_sign_in().await {
        Ok(state) => answer(StatusCode::OK, &state, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Fleet runs the agents' sign-in. 200 with the state, `signing_in` set.
pub(crate) async fn start_agent_sign_in(State(served): State<Served>) -> Response {
    match served.hosted_sessions_shared().start_agent_sign_in().await {
        Ok(state) => answer(StatusCode::OK, &state, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn tune_session(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let tuned: ipc::TuneSession = match ipc::decode_body("a job's tuning", &body) {
        Ok(tuned) => tuned,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions().tune_session(tuned).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn run_session_command(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let run: ipc::RunSessionCommand = match ipc::decode_body("a job's command", &body) {
        Ok(run) => run,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions().run_session_command(run).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn close_session(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let closed: ipc::CloseSession = match ipc::decode_body("a job to close", &body) {
        Ok(closed) => closed,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    if let Some(mac) = served.other_macs().mac_holding_job(closed.session_id.as_str()).await {
        return across(&served, mac, ipc::JobAct::Close(closed)).await;
    }
    match served.hosted_sessions_shared().close_session(closed).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A Session moved to another repository. 200 with the new Session; 404 for an unknown Session or
/// repository, 409 for its own repository or a terminal Session still listening.
pub(crate) async fn move_session(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let moved: ipc::MoveSession = match ipc::decode_body("a job to move", &body) {
        Ok(moved) => moved,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().move_session(moved).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn stop_session(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let stopped: ipc::StopSession = match ipc::decode_body("a job to stop", &body) {
        Ok(stopped) => stopped,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    if let Some(mac) = served.other_macs().mac_holding_job(stopped.session_id.as_str()).await {
        return across(&served, mac, ipc::JobAct::Stop(stopped)).await;
    }
    match served.hosted_sessions().stop_session(stopped).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn retry_handoff(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let asked: ipc::RetryHandoff = match ipc::decode_body("a hand off to retry", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().retry_handoff(asked).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A Job came on screen, or left it. 200 with the Job; 404 for one Fleet does not know.
pub(crate) async fn view_session(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let asked: ipc::ViewSession = match ipc::decode_body("a job on screen or off it", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions().view_session(asked).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Every call standing on the person.
pub(crate) async fn get_calls(State(served): State<Served>) -> Response {
    match served.hosted_sessions().get_calls().await {
        Ok(calls) => answer(StatusCode::OK, &calls, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A main or pull request call he opened. 200 with the calls as they stand.
pub(crate) async fn open_call(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let asked: ipc::OpenStandingCall = match ipc::decode_body("a call opened", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions().open_call(asked).await {
        Ok(calls) => answer(StatusCode::OK, &calls, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn pause_session(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let asked: ipc::PauseSession = match ipc::decode_body("a job to pause", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions().pause_session(asked).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn snooze_session(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let asked: ipc::SnoozeSession = match ipc::decode_body("a job to snooze", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().snooze_session(asked).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn prioritise_session(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let asked: ipc::PrioritiseSession = match ipc::decode_body("a job to prioritise", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions().prioritise_session(asked).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn set_session_auto_land(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let asked: ipc::SetSessionAutoLand = match ipc::decode_body("an Auto land setting", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().set_session_auto_land(asked).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Jobs moved into a project, or out of any. 200 with the Jobs; 404 for a Job Fleet does not host or a
/// project he has none of, 422 for no Job, a Job with no repository or a project whose file did not read.
pub(crate) async fn set_session_project(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let asked: ipc::SetSessionProject = match ipc::decode_body("a project for jobs", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions().set_session_project(asked).await {
        Ok(moved) => answer(StatusCode::OK, &moved, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_session_mcp(
    State(served): State<Served>,
    Query(which): Query<Which>,
) -> Response {
    match served
        .hosted_sessions()
        .get_session_mcp(ipc::SessionId::carried(which.session_id))
        .await
    {
        Ok(servers) => answer(StatusCode::OK, &servers, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_session_quick(
    State(served): State<Served>,
    Query(which): Query<Which>,
) -> Response {
    match served
        .hosted_sessions()
        .get_session_quick(ipc::SessionId::carried(which.session_id))
        .await
    {
        Ok(quick) => answer(StatusCode::OK, &quick, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_job_artifacts(
    State(served): State<Served>,
    Query(which): Query<Which>,
) -> Response {
    match served
        .hosted_sessions()
        .get_job_artifacts(ipc::SessionId::carried(which.session_id))
        .await
    {
        Ok(artifacts) => answer(StatusCode::OK, &artifacts, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The Mac that holds the Job an artifact act names, where the act is the person's: **an agent's call through the door
/// is never passed on**, so a Job cannot fold away or open an artifact on another Mac as him.
pub(crate) async fn held_artifact_mac(served: &Served, job: Option<&ipc::SessionId>) -> Option<String> {
    if crate::acting::asking().is_some() {
        return None;
    }
    served.other_macs().mac_holding_job(job?.as_str()).await
}

/// The agent or the person archives a stale artifact. 200 with the artifact; 422 for an id the Job does not hold, one
/// archived already, or a call that places no Job. **Who pressed it is read off the door it came through**: a person's
/// own press is his, and every other caller is the agent.
pub(crate) async fn archive_artifact(State(served): State<Served>, body: Bytes) -> Response {
    let archive: ipc::ArtifactRef = match ipc::decode_body("an artifact to archive", &body) {
        Ok(archive) => archive,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    if let Some(mac) = held_artifact_mac(&served, archive.session_id.as_ref()).await {
        return across(&served, mac, ipc::JobAct::ArtifactArchive(archive)).await;
    }
    let pressed = [crate::acting::BRIDGE, crate::acting::PHONE, crate::acting::MAC];
    let by = match crate::acting::via().is_some_and(|via| pressed.contains(&via.as_wire())) {
        true => ipc::ArtifactBy::Owner,
        false => ipc::ArtifactBy::Agent,
    };
    match served.hosted_sessions_shared().archive_artifact(crate::acting::asking(), by, archive).await {
        Ok(artifact) => answer(StatusCode::OK, &artifact, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// An archived artifact is brought back. 200 with the artifact; 422 for an id the Job does not hold, one not archived, or a
/// call that places no Job.
pub(crate) async fn restore_artifact(State(served): State<Served>, body: Bytes) -> Response {
    let restore: ipc::ArtifactRef = match ipc::decode_body("an artifact to restore", &body) {
        Ok(restore) => restore,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    if let Some(mac) = held_artifact_mac(&served, restore.session_id.as_ref()).await {
        return across(&served, mac, ipc::JobAct::ArtifactRestore(restore)).await;
    }
    match served.hosted_sessions().restore_artifact(crate::acting::asking(), restore).await {
        Ok(artifact) => answer(StatusCode::OK, &artifact, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// His Edit of a page's or a draft's words. 200 with the artifact; 409 for a revision not the newest; 422 for a sketch,
/// an edit that is not words alone, or an artifact archived, settled or not held.
pub(crate) async fn save_artifact_edit(State(served): State<Served>, body: Bytes) -> Response {
    let edit: ipc::SaveArtifactEdit = match ipc::decode_body("an edit to save", &body) {
        Ok(edit) => edit,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().save_artifact_edit(edit).await {
        Ok(artifact) => answer(StatusCode::OK, &artifact, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// His press of a page's action. 200 with the press; 422 for an action the revision does not hold, an act off the
/// list, an ask no longer open, or a page archived or not held.
pub(crate) async fn press_page_action(State(served): State<Served>, body: Bytes) -> Response {
    let press: ipc::PressPageAction = match ipc::decode_body("a press of a page's action", &body) {
        Ok(press) => press,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    if let Some(mac) = held_artifact_mac(&served, Some(&press.session_id)).await {
        return across(&served, mac, ipc::JobAct::ArtifactPress(press)).await;
    }
    match served.hosted_sessions_shared().press_page_action(press).await {
        Ok(pressed) => answer(StatusCode::OK, &pressed, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// His vote on a page's vote. 200 with the cast; 422 for a vote the revision does not hold, a result of another
/// form, a take or part the vote does not hold, or a page archived or not held.
pub(crate) async fn cast_page_vote(State(served): State<Served>, body: Bytes) -> Response {
    let cast: ipc::CastPageVote = match ipc::decode_body("a vote on a page", &body) {
        Ok(cast) => cast,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    if let Some(mac) = held_artifact_mac(&served, Some(&cast.session_id)).await {
        return across(&served, mac, ipc::JobAct::ArtifactVote(cast)).await;
    }
    match served.hosted_sessions_shared().cast_page_vote(cast).await {
        Ok(cast) => answer(StatusCode::OK, &cast, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The Job puts a part on the artifact that asks him. 200 with the row, or a [`Receipt`] through the agent's door; 422 for a
/// part that breaks a rule, naming each, or a call that places no session. **The session is placed by the connection.**
pub(crate) async fn add_part(
    State(served): State<Served>,
    door: Option<Extension<DoorCalled>>,
    body: Bytes,
) -> Response {
    let add: ipc::AddPart = match ipc::decode_body("a part to add", &body) {
        Ok(add) => add,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions().add_part(crate::acting::asking(), add.clone()).await {
        Ok(record) if door.is_some() => answer(StatusCode::OK, &Receipt::part(&record, &add), served.run_id()),
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The Job shows a scene it wrote. 200 with the row, or a [`Receipt`] through the agent's door; 422 for a call that breaks a
/// rule or names a file Fleet cannot read, or one that places no session. **The session is placed by the connection.**
pub(crate) async fn show_prototype(
    State(served): State<Served>,
    door: Option<Extension<DoorCalled>>,
    body: Bytes,
) -> Response {
    let show: ipc::ShowPrototype = match ipc::decode_body("a prototype to show", &body) {
        Ok(show) => show,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().show_prototype(crate::acting::asking(), show.clone()).await {
        Ok(record) if door.is_some() => answer(StatusCode::OK, &Receipt::prototype(&record, &show), served.run_id()),
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// He answers one asking part of an artifact. 200 with the artifact; 409 for a part put again since he read it; 422 for a part
/// not open to an answer, a way it does not take, or a send back with no note.
pub(crate) async fn answer_part(State(served): State<Served>, body: Bytes) -> Response {
    let said: ipc::AnswerPart = match ipc::decode_body("an answer to a part", &body) {
        Ok(said) => said,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    if let Some(mac) = held_artifact_mac(&served, Some(&said.session_id)).await {
        return across(&served, mac, ipc::JobAct::ArtifactPartAnswer(said)).await;
    }
    match served.hosted_sessions_shared().answer_part(said).await {
        Ok(artifact) => answer(StatusCode::OK, &artifact, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// One kept revision of a page as the Job wrote it. 200 with the HTML as `text/html`; 422 for an artifact the Job does not
/// hold as a page or a revision never kept.
pub(crate) async fn get_artifact_page_source(
    State(served): State<Served>,
    Query(which): Query<WhichPage>,
) -> Response {
    let asked = served.hosted_sessions().get_artifact_page_source(ipc::SessionId::carried(which.session_id), which.artifact, which.revision).await;
    match asked {
        Ok(html) => {
            let mut headers = HeaderMap::new();
            headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
            headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
            (StatusCode::OK, headers, html).into_response()
        }
        Err(refusal) => refused(refusal),
    }
}

/// He opened a revision of an artifact. 200 with the newest he has opened, an older revision included; 422 for a
/// revision never kept or an artifact not held.
pub(crate) async fn mark_artifact_seen(State(served): State<Served>, body: Bytes) -> Response {
    let mark: ipc::MarkArtifactSeen = match ipc::decode_body("an artifact he opened", &body) {
        Ok(mark) => mark,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    if let Some(mac) = held_artifact_mac(&served, Some(&mark.session_id)).await {
        return across(&served, mac, ipc::JobAct::ArtifactSeen(mark)).await;
    }
    match served.hosted_sessions_shared().mark_artifact_seen(mark).await {
        Ok(seen) => answer(StatusCode::OK, &seen, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?session_id=`, `?artifact=`, `?revision=` and `?host_kit=` on `get_artifact_page`.
#[derive(Deserialize)]
pub(crate) struct WhichPage {
    session_id: String,
    artifact: String,
    revision: Option<u32>,
    /// The host draws the kit itself, so the page's own inline scripts run and the kit's script is left out.
    #[serde(default)]
    host_kit: bool,
}

/// One kept revision of a page, sealed. 200 with the page as `text/html`, its policy sent again as the header, as
/// `get_session_file` answers its bytes; 422 for an artifact the Job does not hold as a page or a revision never kept.
pub(crate) async fn get_artifact_page(
    State(served): State<Served>,
    Query(which): Query<WhichPage>,
) -> Response {
    let id = ipc::SessionId::carried(which.session_id);
    let asked = match which.host_kit {
        true => served.hosted_sessions().get_hosted_artifact_page(id, which.artifact, which.revision).await,
        false => served.hosted_sessions().get_artifact_page(id, which.artifact, which.revision).await,
    };
    match asked {
        Ok(page) => {
            let mut headers = HeaderMap::new();
            headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
            headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
            // Base64 and plain words, which always make a header. The page carries the policy either way.
            if let Ok(policy) = HeaderValue::from_str(&page.policy) {
                headers.insert(header::CONTENT_SECURITY_POLICY, policy);
            }
            (StatusCode::OK, headers, page.html).into_response()
        }
        Err(refusal) => refused(refusal),
    }
}

/// `?session_id=`, `?artifact=`, `?part=`, `?revision=` and, for one picture, `?state=` on `get_prototype_pictures` and
/// `get_prototype_picture`.
#[derive(Deserialize)]
pub(crate) struct WhichPrototype {
    session_id: String,
    artifact: String,
    part: String,
    revision: u32,
    #[serde(default)]
    state: Option<String>,
}

/// Whether a prototype part's revision is drawn, which the first ask starts.
pub(crate) async fn get_prototype_pictures(
    State(served): State<Served>,
    Query(which): Query<WhichPrototype>,
) -> Response {
    let id = ipc::SessionId::carried(which.session_id);
    match served.hosted_sessions().get_prototype_pictures(id, which.artifact, which.part, which.revision).await {
        Ok(pictures) => answer(StatusCode::OK, &pictures, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// One state of a drawn prototype part, as a PNG.
pub(crate) async fn get_prototype_picture(
    State(served): State<Served>,
    Query(which): Query<WhichPrototype>,
) -> Response {
    let id = ipc::SessionId::carried(which.session_id);
    let state = which.state.unwrap_or_default();
    match served.hosted_sessions().get_prototype_picture(id, which.artifact, which.part, which.revision, state).await {
        Ok(bytes) => crate::answers::file("picture.png", bytes),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn act_on_session_mcp(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let asked: ipc::ActOnSessionMcp = match ipc::decode_body("an act on a job's MCP server", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions().act_on_session_mcp(asked).await {
        Ok(acted) => answer(StatusCode::OK, &acted, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn mend_session_tools(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let asked: ipc::MendSessionTools = match ipc::decode_body("a job's tools to mend", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().mend_session_tools(asked).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn start_again(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let asked: ipc::StartAgain = match ipc::decode_body("a job to start again", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().start_again(asked).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn resume_session(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let asked: ipc::ResumeSession = match ipc::decode_body("a job to resume", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().resume_session(asked).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A Job's workflow set, by the person or by the Job itself. **Through the door the answer is a
/// [`Receipt`]**, since the row is the agent's to keep for good.
pub(crate) async fn set_session_workflow(
    State(served): State<Served>,
    door: Option<Extension<DoorCalled>>,
    body: Bytes,
) -> Response {
    let set: ipc::SetSessionWorkflow = match ipc::decode_body("a workflow for a job", &body) {
        Ok(set) => set,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().set_session_workflow(set).await {
        Ok(record) if door.is_some() => answer(StatusCode::OK, &Receipt::workflow(&record), served.run_id()),
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A Job's step skipped, by the person or by the Job itself.
pub(crate) async fn skip_session_step(
    State(served): State<Served>,
    door: Option<Extension<DoorCalled>>,
    body: Bytes,
) -> Response {
    let skip: ipc::SkipSessionStep = match ipc::decode_body("a step to skip", &body) {
        Ok(skip) => skip,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().skip_session_step(skip).await {
        Ok(record) if door.is_some() => answer(StatusCode::OK, &Receipt::workflow(&record), served.run_id()),
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A Job moved straight to a step to come, by the person. Not on the door, so the answer is the row.
pub(crate) async fn jump_session_step(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let jump: ipc::JumpSessionStep = match ipc::decode_body("a step to jump to", &body) {
        Ok(jump) => jump,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().jump_session_step(jump).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?workflow_id=`, `?source=` and `?project=` on `get_affected_jobs`, beside `?manifest_id=`.
#[derive(Deserialize)]
pub(crate) struct AffectedOf {
    workflow_id: String,
    source: String,
    #[serde(default)]
    project: Option<String>,
    #[serde(default)]
    manifest_id: Option<String>,
}

/// The live Jobs a publish of one workflow in one place would pin, or has pinned.
pub(crate) async fn get_affected_jobs(State(served): State<Served>, Query(asked): Query<AffectedOf>) -> Response {
    match served
        .hosted_sessions_shared()
        .get_affected_jobs(ipc::WorkflowId::carried(asked.workflow_id), asked.source, asked.project, asked.manifest_id.map(ipc::ManifestId::carried))
        .await
    {
        Ok(found) => answer(StatusCode::OK, &found, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Jobs moved to the published workflow, by the person. **200 whatever each Job's result is**: a Job that cannot move says so in its own.
pub(crate) async fn migrate_jobs(
    State(served): State<Served>,
    Query(scope): Query<crate::scoped::InManifest>,
    body: Bytes,
) -> Response {
    let migrate: ipc::MigrateJobs = match ipc::decode_body("jobs to move to a workflow", &body) {
        Ok(migrate) => migrate,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().migrate_jobs(migrate, scope.manifest()).await {
        Ok(moved) => answer(StatusCode::OK, &moved, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A step added, moved, reworded or dropped in a Job's own copy of its workflow. 200 with the `JobCopy`,
/// or a [`Receipt`] through the door.
pub(crate) async fn change_session_steps(
    State(served): State<Served>,
    door: Option<Extension<DoorCalled>>,
    body: Bytes,
) -> Response {
    let change: ipc::ChangeSessionSteps = match ipc::decode_body("a change to a job's steps", &body) {
        Ok(change) => change,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().change_session_steps(change).await {
        Ok(copy) if door.is_some() => answer(StatusCode::OK, &Receipt::copy(&copy), served.run_id()),
        Ok(copy) => answer(StatusCode::OK, &copy, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A lifecycle or a rule put in a Job's own copy, or taken out of it. 200 with the `JobCopy`, or a
/// [`Receipt`] through the door.
pub(crate) async fn change_job_copy(
    State(served): State<Served>,
    door: Option<Extension<DoorCalled>>,
    body: Bytes,
) -> Response {
    let change: ipc::ChangeJobCopy = match ipc::decode_body("a change to a job's copy", &body) {
        Ok(change) => change,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().change_job_copy(change).await {
        Ok(copy) if door.is_some() => answer(StatusCode::OK, &Receipt::copy(&copy), served.run_id()),
        Ok(copy) => answer(StatusCode::OK, &copy, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?session_id=`, read only where the connection places no Job.
#[derive(Deserialize)]
pub(crate) struct ForJobCopy {
    #[serde(default)]
    session_id: Option<String>,
}

/// What a Job holds of its workflow, lifecycles and rules. **The Job is placed by the connection**, as a
/// watch's is.
pub(crate) async fn get_job_copy(State(served): State<Served>, Query(asked): Query<ForJobCopy>) -> Response {
    let named = asked.session_id.filter(|id| !id.trim().is_empty()).map(|id| ipc::SessionId::carried(id.trim()));
    match served.hosted_sessions_shared().get_job_copy(named).await {
        Ok(copy) => answer(StatusCode::OK, &copy, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A Job's own For you. **The Job is placed by the connection**, else `?session_id=`.
pub(crate) async fn get_for_you(State(served): State<Served>, Query(asked): Query<ForJobCopy>) -> Response {
    let named = asked.session_id.filter(|id| !id.trim().is_empty()).map(|id| ipc::SessionId::carried(id.trim()));
    match served.hosted_sessions_shared().get_for_you(named).await {
        Ok(view) => answer(StatusCode::OK, &view, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A row off a Job's For you, for good. 200 with the view after it.
pub(crate) async fn withdraw_for_you(State(served): State<Served>, body: Bytes) -> Response {
    let withdraw: ipc::WithdrawForYou = match ipc::decode_body("a For you row to withdraw", &body) {
        Ok(withdraw) => withdraw,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().withdraw_for_you(withdraw).await {
        Ok(view) => answer(StatusCode::OK, &view, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The order of a Job's open asks, each with why. 200 with the row, or a [`Receipt`] of the order through the door;
/// 422 naming ids that are not open asks.
pub(crate) async fn order_waiting(
    State(served): State<Served>,
    door: Option<Extension<DoorCalled>>,
    body: Bytes,
) -> Response {
    let order: ipc::OrderWaiting = match ipc::decode_body("an order of a job's asks", &body) {
        Ok(order) => order,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().order_waiting(order).await {
        Ok(record) if door.is_some() => answer(StatusCode::OK, &Receipt::needs_first(&record), served.run_id()),
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The order of a Job's For you rows. 200 with the view after it; 422 naming ids that are not rows.
pub(crate) async fn order_for_you(State(served): State<Served>, body: Bytes) -> Response {
    let order: ipc::OrderForYou = match ipc::decode_body("an order of For you rows", &body) {
        Ok(order) => order,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().order_for_you(order).await {
        Ok(view) => answer(StatusCode::OK, &view, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The line under one For you row. 200 with the view after it; 422 for an id that is not a row.
pub(crate) async fn line_for_you(State(served): State<Served>, body: Bytes) -> Response {
    let line: ipc::LineForYou = match ipc::decode_body("a line for a For you row", &body) {
        Ok(line) => line,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().line_for_you(line).await {
        Ok(view) => answer(StatusCode::OK, &view, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A row added to a Job's For you. 200 with its id.
pub(crate) async fn add_for_you(State(served): State<Served>, body: Bytes) -> Response {
    let add: ipc::AddForYou = match ipc::decode_body("a For you row to add", &body) {
        Ok(add) => add,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().add_for_you(add).await {
        Ok(added) => answer(StatusCode::OK, &added, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The owner presses Keep for every Job: the Job's workflow proposed as a change. 200 with the
/// `WorkflowChange` kept.
pub(crate) async fn keep_job_workflow(State(served): State<Served>, body: Bytes) -> Response {
    let keep: ipc::KeepJobWorkflow = match ipc::decode_body("a job's workflow to keep", &body) {
        Ok(keep) => keep,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().keep_job_workflow(keep).await {
        Ok(change) => answer(StatusCode::OK, &change, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The owner presses Keep on a rule or a lifecycle the Job changed: it is proposed as a file in Kit. 200 with
/// the `JobPieceProposed` kept.
pub(crate) async fn keep_job_piece(State(served): State<Served>, body: Bytes) -> Response {
    let keep: ipc::KeepJobPiece = match ipc::decode_body("a job's piece to keep", &body) {
        Ok(keep) => keep,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().keep_job_piece(keep).await {
        Ok(proposed) => answer(StatusCode::OK, &proposed, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn begin_session(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let begin: ipc::BeginSession = match ipc::decode_body("a job to begin", &body) {
        Ok(begin) => begin,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().begin_session(begin).await {
        Ok(record) => answer(StatusCode::OK, &record, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// What a Session held, given back or handed over. 200 with what moved and what stayed; 422 for a
/// Session Fleet has no row for, 409 for a target that cannot take them.
pub(crate) async fn release_session_holds(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let release: ipc::ReleaseSessionHolds = match ipc::decode_body("a job's holds to release", &body) {
        Ok(release) => release,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions().release_session_holds(release).await {
        Ok(released) => answer(StatusCode::OK, &released, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?session_id=` on `get_session`.
#[derive(Deserialize)]
pub(crate) struct Which {
    session_id: String,
}

/// `?session_id=` on `get_session`, and `?last=` and `?before=` where the reader wants a window of it. `before` with no
/// `last` is not read.
#[derive(Deserialize)]
pub(crate) struct WhichSession {
    session_id: String,
    last: Option<usize>,
    before: Option<String>,
}

pub(crate) async fn get_session(
    State(served): State<Served>,
    Query(which): Query<WhichSession>,
) -> Response {
    let id = ipc::SessionId::carried(which.session_id);
    let read = match which.last {
        Some(last) => served.hosted_sessions_shared().get_session_window(id, ipc::SessionWindow { last, before: which.before }).await,
        None => served.hosted_sessions_shared().get_session(id).await,
    };
    match read {
        Ok(thread) => answer(StatusCode::OK, &thread, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?session_id=`, `?before=`, `?limit=` and `?upto=` on `get_job_thread`.
#[derive(Deserialize)]
pub(crate) struct WhichThread {
    session_id: String,
    before: Option<String>,
    limit: Option<u32>,
    upto: Option<String>,
}

pub(crate) async fn get_job_thread(
    State(served): State<Served>,
    Query(which): Query<WhichThread>,
) -> Response {
    let read = ipc::JobThreadRead {
        session_id: ipc::SessionId::carried(which.session_id),
        before: which.before,
        limit: which.limit,
        upto: which.upto,
    };
    match served.hosted_sessions_shared().get_job_thread(read).await {
        Ok(thread) => answer(StatusCode::OK, &thread, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?session_id=` and `?subagent_id=` on `get_session_subagent`.
#[derive(Deserialize)]
pub(crate) struct WhichSubagent {
    session_id: String,
    subagent_id: String,
}

pub(crate) async fn get_session_subagent(
    State(served): State<Served>,
    Query(which): Query<WhichSubagent>,
) -> Response {
    match served
        .hosted_sessions()
        .get_session_subagent(ipc::SessionId::carried(which.session_id), which.subagent_id)
        .await
    {
        Ok(thread) => answer(StatusCode::OK, &thread, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?session_id=` and `?path=` on `get_repository_file`.
#[derive(Deserialize)]
pub(crate) struct WhichRepositoryFile {
    session_id: String,
    path: String,
}

pub(crate) async fn get_repository_file(
    State(served): State<Served>,
    Query(which): Query<WhichRepositoryFile>,
) -> Response {
    match served
        .hosted_sessions()
        .get_repository_file(ipc::SessionId::carried(which.session_id), which.path)
        .await
    {
        Ok(file) => answer(StatusCode::OK, &file, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_session_branch_patch(
    State(served): State<Served>,
    Query(which): Query<Which>,
) -> Response {
    match served.hosted_sessions().get_session_branch_patch(ipc::SessionId::carried(which.session_id)).await {
        Ok(patch) => answer(StatusCode::OK, &patch, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?session_id=` and `?file=` on `get_session_file`.
#[derive(Deserialize)]
pub(crate) struct WhichFile {
    session_id: String,
    file: String,
}

/// The bytes, with the type they were sent as.
pub(crate) async fn get_session_file(
    State(served): State<Served>,
    Query(which): Query<WhichFile>,
) -> Response {
    match served
        .hosted_sessions()
        .get_session_file(ipc::SessionId::carried(which.session_id), which.file)
        .await
    {
        Ok(stored) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, stored.media_type)],
            stored.bytes,
        )
            .into_response(),
        Err(refusal) => refused(refusal),
    }
}

/// The terminal session's mod, asking what a person sent it.
pub(crate) async fn take_held_messages(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let ask: ipc::TakeHeld = match ipc::decode_body("a terminal job's ask for held messages", &body)
    {
        Ok(ask) => ask,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions().take_held_messages(ask).await {
        Ok(held) => answer(StatusCode::OK, &held, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The terminal session's mod, putting a question to Bridge. Held open until
/// it is answered, so it ends when the person does.
pub(crate) async fn ask_from_terminal(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let ask: ipc::TerminalAsk = match ipc::decode_body("a terminal job's question", &body) {
        Ok(ask) => ask,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions().ask_from_terminal(ask).await {
        Ok(asked) => answer(StatusCode::OK, &asked, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The hook a hosted session runs before a tool. **Always 200**: a refusal is
/// the answer's own `deny`, in the shape the harness reads.
pub(crate) async fn gate_session_call(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let gate: ipc::SessionGate = match ipc::decode_body("a job's tool gate", &body) {
        Ok(gate) => gate,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.hosted_sessions_shared().gate_session_call(gate).await {
        Ok(decided) => answer(StatusCode::OK, &decided, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}
