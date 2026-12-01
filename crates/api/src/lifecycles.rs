//! Lifecycles and rules over the router: what applies to a repository, what a Job
//! holds, and saving or deleting one piece in Kit.

use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use serde::Deserialize;

use crate::answers::{answer, refused, undecodable};
use crate::daemon::Lifecycles;
use crate::scoped::InManifest;
use crate::served::Served;

/// The lifecycles that apply to one repository.
pub(crate) async fn list_lifecycles<D: Lifecycles>(
    State(served): State<Served<D>>,
    Query(scope): Query<InManifest>,
) -> Response {
    match served.daemon().list_lifecycles(scope.manifest()).await {
        Ok(list) => answer(StatusCode::OK, &list, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The lifecycle rules that apply to one repository.
pub(crate) async fn list_lifecycle_rules<D: Lifecycles>(
    State(served): State<Served<D>>,
    Query(scope): Query<InManifest>,
) -> Response {
    match served.daemon().list_lifecycle_rules(scope.manifest()).await {
        Ok(list) => answer(StatusCode::OK, &list, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?scope=` on `get_lifecycle_lanes`, beside `?manifest_id=`.
#[derive(Deserialize)]
pub(crate) struct LifecycleLanesAsked {
    #[serde(default)]
    scope: Option<String>,
    #[serde(default)]
    manifest_id: Option<String>,
}

/// The lifecycles and the rules of no workflow, as the Lifecycles page draws them. A 422 where `scope`
/// names a level nothing is kept at.
pub(crate) async fn get_lifecycle_lanes<D: Lifecycles>(
    State(served): State<Served<D>>,
    Query(asked): Query<LifecycleLanesAsked>,
) -> Response {
    match served.daemon().get_lifecycle_lanes(asked.scope, asked.manifest_id.map(ipc::ManifestId::carried)).await {
        Ok(lanes) => answer(StatusCode::OK, &lanes, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?workflow=` and `?scope=` on `get_workflow_lanes`, beside `?manifest_id=`.
#[derive(Deserialize)]
pub(crate) struct WorkflowLanesAsked {
    workflow: String,
    #[serde(default)]
    scope: Option<String>,
    #[serde(default)]
    manifest_id: Option<String>,
}

/// A workflow's lanes as its editor draws them. A 422 where the repository runs no such workflow,
/// or `scope` names a level not served yet.
pub(crate) async fn get_workflow_lanes<D: Lifecycles>(
    State(served): State<Served<D>>,
    Query(asked): Query<WorkflowLanesAsked>,
) -> Response {
    match served
        .daemon()
        .get_workflow_lanes(asked.workflow, asked.scope, asked.manifest_id.map(ipc::ManifestId::carried))
        .await
    {
        Ok(lanes) => answer(StatusCode::OK, &lanes, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The autonomy defaults that apply to one repository, layer by layer.
pub(crate) async fn list_autonomy_defaults<D: Lifecycles>(
    State(served): State<Served<D>>,
    Query(scope): Query<InManifest>,
) -> Response {
    match served.daemon().list_autonomy_defaults(scope.manifest()).await {
        Ok(list) => answer(StatusCode::OK, &list, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The rules and lifecycles Jobs kept for every Job in one repository, waiting on the owner's Approve.
pub(crate) async fn list_keep_drafts<D: Lifecycles>(
    State(served): State<Served<D>>,
    Query(scope): Query<InManifest>,
) -> Response {
    match served.daemon().list_keep_drafts(scope.manifest()).await {
        Ok(list) => answer(StatusCode::OK, &list, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?session_id=`, read only where the connection places no Job.
#[derive(Deserialize)]
pub(crate) struct ForJobLifecycles {
    #[serde(default)]
    session_id: Option<String>,
}

/// What a Job holds and where it stands. **The Job is placed by the connection**, as a watch's is.
pub(crate) async fn get_job_lifecycles<D: Lifecycles>(
    State(served): State<Served<D>>,
    Query(asked): Query<ForJobLifecycles>,
) -> Response {
    let named = asked
        .session_id
        .filter(|id| !id.trim().is_empty())
        .map(|id| ipc::SessionId::carried(id.trim()));
    match served.daemon().get_job_lifecycles(crate::acting::asking(), named).await {
        Ok(held) => answer(StatusCode::OK, &held, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Write one piece in Kit's folder. **200 and not 201**, for `save_workflow`'s reason: the file is
/// on disk, and read by the next read, when this answers.
pub(crate) async fn save_lifecycle_piece<D: Lifecycles>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let asked: ipc::SaveLifecyclePiece = match ipc::decode_body("a piece to save", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.daemon().save_lifecycle_piece(asked).await {
        Ok(saved) => answer(StatusCode::OK, &saved, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A tracker's status read as one Ticket state, in the Workspace's Ticket and every live Job's copy.
pub(crate) async fn teach_ticket_word<D: Lifecycles>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let asked: ipc::TeachTicketWord = match ipc::decode_body("a ticket's status to teach", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.daemon().teach_ticket_word(asked).await {
        Ok(taught) => answer(StatusCode::OK, &taught, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Delete the Kit file that declares one piece.
pub(crate) async fn delete_lifecycle_piece<D: Lifecycles>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let asked: ipc::DeleteLifecyclePiece = match ipc::decode_body("a piece to delete", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.daemon().delete_lifecycle_piece(asked).await {
        Ok(deleted) => answer(StatusCode::OK, &deleted, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?kind=&id=&within=` on `get_piece_draft` and `discard_piece_draft`: a piece as `delete_lifecycle_piece` keys it,
/// its scope as the id it is within, and absent is everywhere.
#[derive(Deserialize)]
pub(crate) struct PieceOf {
    kind: ipc::LifecyclePieceKind,
    id: String,
    #[serde(default)]
    within: Option<String>,
}

impl PieceOf {
    fn key(self) -> ipc::DeleteLifecyclePiece {
        let scope = match self.within {
            Some(id) => ipc::PieceScope::Within { id },
            None => ipc::PieceScope::Everywhere,
        };
        ipc::DeleteLifecyclePiece { kind: self.kind, id: self.id, scope }
    }
}

/// The draft of one piece.
pub(crate) async fn get_piece_draft<D: Lifecycles>(State(served): State<Served<D>>, Query(piece): Query<PieceOf>) -> Response {
    match served.daemon().get_piece_draft(piece.key()).await {
        Ok(draft) => answer(StatusCode::OK, &draft, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Keep the owner's text as a piece's draft.
pub(crate) async fn put_piece_draft<D: Lifecycles>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let asked: ipc::PutPieceDraft = match ipc::decode_body("a piece draft to keep", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.daemon().put_piece_draft(asked).await {
        Ok(draft) => answer(StatusCode::OK, &draft, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Throw away a piece's draft.
pub(crate) async fn discard_piece_draft<D: Lifecycles>(State(served): State<Served<D>>, Query(piece): Query<PieceOf>) -> Response {
    match served.daemon().discard_piece_draft(piece.key()).await {
        Ok(discarded) => answer(StatusCode::OK, &discarded, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Write a piece's draft through the piece save. 200, for `save_lifecycle_piece`'s reason.
pub(crate) async fn publish_piece_draft<D: Lifecycles>(State(served): State<Served<D>>, body: Bytes) -> Response {
    let asked: ipc::PublishPieceDraft = match ipc::decode_body("a piece draft to publish", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.daemon().publish_piece_draft(asked).await {
        Ok(published) => answer(StatusCode::OK, &published, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}
