//! The transport, driven with **no network**.
//!
//! Nothing here binds a port, resolves a name or opens a socket. The HTTP half
//! calls the router as the `tower` service it is; the WebSocket half runs a
//! real upgrade over an in-memory pipe. That is possible only because `api`
//! does not depend on `fleet` — the step's claim about the dependency graph and
//! the step's claim about testability are the same claim, and these tests are
//! what makes the second one checkable.

/// The agent's door, over the router: a tool call reaches the route that
/// serves the operation.
/// Who the listener answers at all: a page in a browser, and everything that
/// is not one.
mod callers;
mod door;
mod door_features;
mod door_scope;
mod door_sessions;
mod door_without_manifest;
mod fake;
mod features;
mod following;
mod issue_reading;
mod first_mate_reads;
mod issue_queries;
mod projects;
mod operator_tells;
mod other_macs;
mod hosted_sessions;
mod started_jobs;
mod bug_reports;
mod job_asks;
mod lifecycle_routes;
mod draft_routes;
mod time_routes;
mod adjustment_routes;
mod waste_routes;
mod job_timeline_routes;
mod door_queries;
mod door_receipts;
mod accounts;
mod judge;
mod asides;
mod building;
mod preview_offers;
mod flight_controls;
mod sharing;
mod phone_job_map;
mod requests;
mod importing;
mod limits;
mod pull_requests;
mod settings;
mod the_persons_own;
mod pull_request_opened;
mod logbook;
mod teaching;
mod standing_rules;
mod preferences;
mod reconciling;
mod retros;
mod served;
mod shapes;
mod stream;
mod studios;
mod terminal_routes;
mod watching_run;
mod watch_routes;
mod app_run_routes;

use axum::Router;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use tokio::io::DuplexStream;
use tokio_tungstenite::WebSocketStream;
use tower::Service;

/// A connected client, over a pipe. `buffer` is the pipe's capacity, which is
/// how a test makes a client slow without making it wait.
///
/// Shared by both sockets on the listener: the global stream and one Job's
/// turns are the same upgrade on the same router, and a second copy of this
/// would be a second claim about that.
async fn connected(app: Router, path: &str, buffer: usize) -> WebSocketStream<DuplexStream> {
    let (client_side, server_side) = tokio::io::duplex(buffer);
    tokio::spawn(async move {
        let service = service_fn(move |request| app.clone().call(request));
        let _ = hyper::server::conn::http1::Builder::new()
            .serve_connection(TokioIo::new(server_side), service)
            .with_upgrades()
            .await;
    });
    // The host is never resolved — the stream is already open. It exists
    // because a WebSocket handshake is an HTTP request and one must say so.
    let (socket, _) =
        tokio_tungstenite::client_async(format!("ws://fleet.invalid{path}"), client_side)
            .await
            .expect("the upgrade is an extractor on the same router");
    socket
}
