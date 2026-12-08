//! Share: `share_package`, `read_package`, `add_package`, `list_unbound_pieces` and
//! `bind_unbound_piece`. `docs/concepts/kit.md`, *Share*.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;

use crate::answers::{answer, refused, undecodable};
use crate::served::Served;

/// Make one package from the pieces chosen.
pub(crate) async fn share_package(State(served): State<Served>, body: Bytes) -> Response {
    let asked: ipc::SharePieces = match ipc::decode_body("the pieces to share", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.commands().share_package(asked).await {
        Ok(made) => answer(StatusCode::OK, &made, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// List what a package would add. Writes nothing.
pub(crate) async fn read_package(State(served): State<Served>, body: Bytes) -> Response {
    let asked: ipc::PackageText = match ipc::decode_body("a package to read", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.commands().read_package(asked).await {
        Ok(read) => answer(StatusCode::OK, &read, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Add every piece a package holds to the person's Kit.
pub(crate) async fn add_package(State(served): State<Served>, body: Bytes) -> Response {
    let asked: ipc::AddPackage = match ipc::decode_body("a package to add", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.commands().add_package(asked).await {
        Ok(added) => answer(StatusCode::OK, &added, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The pieces kept unbound.
pub(crate) async fn list_unbound_pieces(State(served): State<Served>) -> Response {
    match served.queries().list_unbound_pieces().await {
        Ok(pieces) => answer(StatusCode::OK, &pieces, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Choose the repository an unbound piece is for.
pub(crate) async fn bind_unbound_piece(State(served): State<Served>, body: Bytes) -> Response {
    let asked: ipc::BindUnboundPiece = match ipc::decode_body("a piece to bind", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.commands().bind_unbound_piece(asked).await {
        Ok(added) => answer(StatusCode::OK, &added, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}
