//! The Job browser: the agent's acts through the door, each held until Bridge answers it, and
//! Bridge's answer. `docs/practices/protocol/the-job-browser.md`.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use serde::de::DeserializeOwned;

use crate::answers::{answer, refused, undecodable};
use crate::daemon::Sessions;
use crate::served::Served;

/// Decode `body` as `T` and hand its Job and act to the daemon. **The Job is placed by the
/// connection** where the call came through the agent's door, as `type_in_terminal`'s is.
async fn driven<D: Sessions, T: DeserializeOwned>(
    served: &Served<D>,
    expected: &'static str,
    body: &Bytes,
    act: impl FnOnce(T) -> (Option<ipc::SessionId>, ipc::BrowserAct),
) -> Response {
    let asked: T = match ipc::decode_body(expected, body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    let (session_id, act) = act(asked);
    match served.daemon().drive_browser(crate::acting::asking(), session_id, act).await {
        Ok(done) => answer(StatusCode::OK, &done, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn browser_open<D: Sessions>(State(served): State<Served<D>>, body: Bytes) -> Response {
    driven(&served, "a page to open", &body, |open: ipc::BrowserOpen| {
        (open.session_id, ipc::BrowserAct::Open { url: open.url })
    })
    .await
}

pub(crate) async fn browser_click<D: Sessions>(State(served): State<Served<D>>, body: Bytes) -> Response {
    driven(&served, "a target to press", &body, |click: ipc::BrowserClick| {
        (click.session_id, ipc::BrowserAct::Click { target: click.target })
    })
    .await
}

pub(crate) async fn browser_type<D: Sessions>(State(served): State<Served<D>>, body: Bytes) -> Response {
    driven(&served, "words to type into a target", &body, |typed: ipc::BrowserType| {
        // A secret is named, never sent: Fleet swaps the name for a ticket only Bridge can take.
        let act = match (typed.secret, typed.text.is_empty()) {
            (None, _) => ipc::BrowserAct::Type { target: typed.target, text: typed.text, submit: typed.submit },
            (Some(secret), only) => {
                let ticket = match (secret, only) {
                    (_, false) => "secret:both",
                    (ipc::AccountSecret::Password, true) => "secret:password",
                    (ipc::AccountSecret::Code, true) => "secret:code",
                };
                ipc::BrowserAct::TypeSecret { target: typed.target, ticket: ticket.to_string(), submit: typed.submit }
            }
        };
        (typed.session_id, act)
    })
    .await
}

pub(crate) async fn browser_snapshot<D: Sessions>(State(served): State<Served<D>>, body: Bytes) -> Response {
    driven(&served, "a snapshot to take", &body, |look: ipc::BrowserLook| (look.session_id, ipc::BrowserAct::Snapshot))
        .await
}

pub(crate) async fn browser_screenshot<D: Sessions>(State(served): State<Served<D>>, body: Bytes) -> Response {
    driven(&served, "a screenshot to take", &body, |look: ipc::BrowserLook| {
        (look.session_id, ipc::BrowserAct::Screenshot { path: String::new() })
    })
    .await
}

pub(crate) async fn browser_wait_for<D: Sessions>(State(served): State<Served<D>>, body: Bytes) -> Response {
    driven(&served, "words or a target to wait for", &body, |wait: ipc::BrowserWaitFor| {
        let act = ipc::BrowserAct::WaitFor { text: wait.text, target: wait.target, timeout_ms: wait.timeout_ms.unwrap_or(0) };
        (wait.session_id, act)
    })
    .await
}

pub(crate) async fn browser_evaluate<D: Sessions>(State(served): State<Served<D>>, body: Bytes) -> Response {
    driven(&served, "an expression to run", &body, |evaluate: ipc::BrowserEvaluate| {
        (evaluate.session_id, ipc::BrowserAct::Evaluate { expression: evaluate.expression })
    })
    .await
}

/// 200 with the call it answered. 404 for an id Fleet never minted, 409 for one withdrawn or
/// answered already, 422 for an answer that does not fit the act.
pub(crate) async fn answer_browser_request<D: Sessions>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let said: ipc::AnswerBrowserRequest = match ipc::decode_body("an answer to a browser request", &body) {
        Ok(said) => said,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.daemon().answer_browser_request(said).await {
        Ok(answered) => answer(StatusCode::OK, &answered, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 200 with where the sign-in stands. 404 for an environment or account the project does not hold.
pub(crate) async fn sign_in<D: Sessions>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let asked: ipc::AccountSignIn = match ipc::decode_body("a test account to sign in", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.daemon().sign_in_account(crate::acting::asking(), asked).await {
        Ok(answered) => answer(StatusCode::OK, &answered, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 200 with the ticket's value, once. 404 for a ticket unknown, taken or stale.
pub(crate) async fn take_browser_secret<D: Sessions>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let asked: ipc::TakeBrowserSecret = match ipc::decode_body("a secret's ticket", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.daemon().take_browser_secret(asked).await {
        Ok(taken) => answer(StatusCode::OK, &taken, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 200 with the Job's sign-ins, oldest first.
pub(crate) async fn get_sign_ins<D: Sessions>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let asked: ipc::GetAccountSignIns = match ipc::decode_body("a Job's sign-ins", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.daemon().get_sign_ins(crate::acting::asking(), asked).await {
        Ok(listed) => answer(StatusCode::OK, &listed, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 200 with the ask it kept. Fleet holds it in memory and lists it in the Job's Needs you.
pub(crate) async fn raise_browser_ask<D: Sessions>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let raised: ipc::RaiseBrowserAsk = match ipc::decode_body("a page's ask", &body) {
        Ok(raised) => raised,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.daemon().raise_browser_ask(raised).await {
        Ok(noted) => answer(StatusCode::OK, &noted, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 200 with the ask it named, whether or not Fleet still held it.
pub(crate) async fn end_browser_ask<D: Sessions>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let ended: ipc::EndBrowserAsk = match ipc::decode_body("the end of a page's ask", &body) {
        Ok(ended) => ended,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.daemon().end_browser_ask(ended).await {
        Ok(noted) => answer(StatusCode::OK, &noted, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}
