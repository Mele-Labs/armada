//! The repositories a Fleet serves, and adding one by folder.

use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use ipc::{AddRepository, CloneRepository, CreateProject, LinkRepository};

use crate::answers::{answer, refused, undecodable};
use crate::scoped::InManifest;
use crate::served::Served;

pub(crate) async fn list_repositories(State(served): State<Served>) -> Response {
    match served.queries().list_repositories().await {
        Ok(listed) => answer(StatusCode::OK, &listed, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?q=` on `read_request_repository`: the words typed so far, absent reading as none.
#[derive(serde::Deserialize)]
pub(crate) struct OfRequest {
    #[serde(default)]
    q: String,
}

/// Which served repository a request's words are about. Never refuses.
pub(crate) async fn read_request_repository(
    State(served): State<Served>,
    Query(OfRequest { q }): Query<OfRequest>,
) -> Response {
    match served.queries().read_request_repository(q).await {
        Ok(read) => answer(StatusCode::OK, &read, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?q=` on `list_forge_repositories`: words to narrow by, absent for every one.
#[derive(serde::Deserialize)]
pub(crate) struct ForgeAsk {
    #[serde(default)]
    q: Option<String>,
}

/// The repositories the person's forge account can see, to clone one.
pub(crate) async fn list_forge_repositories(
    State(served): State<Served>,
    Query(ForgeAsk { q }): Query<ForgeAsk>,
) -> Response {
    match served.queries().list_forge_repositories(q).await {
        Ok(listed) => answer(StatusCode::OK, &listed, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Each served repository's merge line, where it has one.
pub(crate) async fn get_merge_lines(State(served): State<Served>) -> Response {
    match served.queries().get_merge_lines().await {
        Ok(lines) => answer(StatusCode::OK, &lines, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Each served repository's merge line as a screen draws it, read by Fleet.
pub(crate) async fn get_merge_line_view(State(served): State<Served>) -> Response {
    match served.queries().get_merge_line_view().await {
        Ok(view) => answer(StatusCode::OK, &view, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?manifest_id=&path=`, both asked for.
#[derive(serde::Deserialize)]
pub(crate) struct CheckoutDiffQuery {
    manifest_id: String,
    path: String,
}

/// One uncommitted file of a held checkout, as a diff: `Queries::checkout_diff`.
pub(crate) async fn checkout_diff(
    State(served): State<Served>,
    Query(asked): Query<CheckoutDiffQuery>,
) -> Response {
    let ask = ipc::CheckoutDiffAsk { manifest_id: ipc::ManifestId::carried(asked.manifest_id), path: asked.path };
    match served.queries().checkout_diff(ask).await {
        Ok(diff) => answer(StatusCode::OK, &diff, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 201: the repository is served when this answers.
pub(crate) async fn add_repository(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let asked: AddRepository = match ipc::decode_body("a folder to serve", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.commands().add_repository(asked).await {
        Ok(added) => answer(StatusCode::CREATED, &added, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 201: the repository a pull request link names, served unlisted, or the one served already.
pub(crate) async fn link_repository(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let asked: LinkRepository = match ipc::decode_body("a repository to link", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.commands_shared().link_repository(asked).await {
        Ok(linked) => answer(StatusCode::CREATED, &linked, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 201: cloned and served when this answers, which may be minutes.
pub(crate) async fn clone_repository(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let asked: CloneRepository = match ipc::decode_body("a repository to clone", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.commands_shared().clone_repository(asked).await {
        Ok(added) => answer(StatusCode::CREATED, &added, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// 201: the folder is made, started as a repository and served when this answers.
pub(crate) async fn create_project(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let asked: CreateProject = match ipc::decode_body("a project to create", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.commands_shared().create_project(asked).await {
        Ok(added) => answer(StatusCode::CREATED, &added, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Check one workflow definition against the repository and write it in the
/// scope named — protocol 23.26. **200 and not 201**, for `save_manifest_file`'s
/// reason: the file is on disk and held when this answers.
pub(crate) async fn save_workflow(
    State(served): State<Served>,
    Query(scope): Query<InManifest>,
    body: Bytes,
) -> Response {
    let asked: ipc::SaveWorkflow = match ipc::decode_body("a workflow definition to save", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.authoring().save_workflow(asked, scope.manifest()).await {
        Ok(saved) => answer(StatusCode::OK, &saved, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?workflow_id=` and `?source=` on `get_workflow`, beside `?manifest_id=`. `?of=` and `?project=` are read only where the
/// source is `base`, which is a copy's base and so names the copy's place.
#[derive(serde::Deserialize)]
pub(crate) struct OneWorkflow {
    workflow_id: String,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    of: Option<String>,
    #[serde(default)]
    project: Option<String>,
    #[serde(default)]
    manifest_id: Option<String>,
}

/// One definition as its file holds it, or, for `source=base`, the text a copy began from. A 422 where this repository holds
/// none by that id and source, and a 404 where a copy has no base.
pub(crate) async fn get_workflow(
    State(served): State<Served>,
    Query(asked): Query<OneWorkflow>,
) -> Response {
    match served
        .queries()
        .get_workflow(
            ipc::WorkflowId::carried(asked.workflow_id),
            asked.source,
            asked.of,
            asked.project,
            asked.manifest_id.map(ipc::ManifestId::carried),
        )
        .await
    {
        Ok(found) => answer(StatusCode::OK, &found, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// One definition step by step: the words and what ends each.
/// A 422 where this repository holds none by that id and source.
pub(crate) async fn get_workflow_steps(
    State(served): State<Served>,
    Query(asked): Query<OneWorkflow>,
) -> Response {
    match served
        .queries()
        .get_workflow_steps(
            ipc::WorkflowId::carried(asked.workflow_id),
            asked.source,
            asked.manifest_id.map(ipc::ManifestId::carried),
        )
        .await
    {
        Ok(found) => answer(StatusCode::OK, &found, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Delete a repository's or Kit's copy of a workflow.
pub(crate) async fn delete_workflow_copy(
    State(served): State<Served>,
    Query(scope): Query<InManifest>,
    body: Bytes,
) -> Response {
    let asked: ipc::WorkflowCopy = match ipc::decode_body("a workflow copy to delete", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.authoring().delete_workflow_copy(asked, scope.manifest()).await {
        Ok(deleted) => answer(StatusCode::OK, &deleted, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Rewrite a copy with Armada's definition of the same id. **200**, for `save_workflow`'s reason.
pub(crate) async fn reset_workflow_copy(
    State(served): State<Served>,
    Query(scope): Query<InManifest>,
    body: Bytes,
) -> Response {
    let asked: ipc::WorkflowCopy = match ipc::decode_body("a workflow copy to reset", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.authoring().reset_workflow_copy(asked, scope.manifest()).await {
        Ok(saved) => answer(StatusCode::OK, &saved, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?workflow_id=` and `?source=` on `list_workflow_changes`, beside `?project=` and `?manifest_id=`. **Also what the
/// draft routes' reads and discards are asked by**, since a draft is one workflow in one place as a change list is.
#[derive(serde::Deserialize)]
pub(crate) struct ChangesOf {
    workflow_id: String,
    source: String,
    #[serde(default)]
    project: Option<String>,
    #[serde(default)]
    manifest_id: Option<String>,
}

/// The open changes to one workflow in one place.
pub(crate) async fn list_workflow_changes(
    State(served): State<Served>,
    Query(asked): Query<ChangesOf>,
) -> Response {
    match served
        .authoring()
        .list_workflow_changes(
            ipc::WorkflowId::carried(asked.workflow_id),
            asked.source,
            asked.project,
            asked.manifest_id.map(ipc::ManifestId::carried),
        )
        .await
    {
        Ok(found) => answer(StatusCode::OK, &found, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The draft of one workflow in one place.
pub(crate) async fn get_workflow_draft(State(served): State<Served>, Query(asked): Query<ChangesOf>) -> Response {
    match served
        .authoring()
        .get_workflow_draft(
            ipc::WorkflowId::carried(asked.workflow_id),
            asked.source,
            asked.project,
            asked.manifest_id.map(ipc::ManifestId::carried),
        )
        .await
    {
        Ok(draft) => answer(StatusCode::OK, &draft, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Keep the owner's text as a workflow's draft. **200**: the draft is kept when this answers.
pub(crate) async fn put_workflow_draft(
    State(served): State<Served>,
    Query(scope): Query<InManifest>,
    body: Bytes,
) -> Response {
    let asked: ipc::PutWorkflowDraft = match ipc::decode_body("a workflow draft to keep", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.authoring().put_workflow_draft(asked, scope.manifest()).await {
        Ok(draft) => answer(StatusCode::OK, &draft, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Throw away a workflow's draft.
pub(crate) async fn discard_workflow_draft(
    State(served): State<Served>,
    Query(asked): Query<ChangesOf>,
) -> Response {
    match served
        .authoring()
        .discard_workflow_draft(
            ipc::WorkflowId::carried(asked.workflow_id),
            asked.source,
            asked.project,
            asked.manifest_id.map(ipc::ManifestId::carried),
        )
        .await
    {
        Ok(discarded) => answer(StatusCode::OK, &discarded, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Write a workflow's draft through the save path. **200**, for `save_workflow`'s reason.
pub(crate) async fn publish_workflow_draft(
    State(served): State<Served>,
    Query(scope): Query<InManifest>,
    body: Bytes,
) -> Response {
    let asked: ipc::PublishWorkflowDraft = match ipc::decode_body("a workflow draft to publish", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.authoring().publish_workflow_draft(asked, scope.manifest()).await {
        Ok(published) => answer(StatusCode::OK, &published, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Ask an agent to rewrite a workflow as the owner words it. **200**: the change is drafting.
pub(crate) async fn ask_workflow_change(
    State(served): State<Served>,
    Query(scope): Query<InManifest>,
    body: Bytes,
) -> Response {
    let asked: ipc::AskWorkflowChange = match ipc::decode_body("a change to ask for", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.authoring_shared().ask_workflow_change(asked, scope.manifest()).await {
        Ok(change) => answer(StatusCode::OK, &change, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Keep a workflow a Job proposes, ready for the owner to approve.
pub(crate) async fn propose_new_workflow(
    State(served): State<Served>,
    Query(scope): Query<InManifest>,
    body: Bytes,
) -> Response {
    let asked: ipc::ProposeNewWorkflow = match ipc::decode_body("a workflow to propose", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.authoring_shared().propose_new_workflow(asked, scope.manifest()).await {
        Ok(change) => answer(StatusCode::OK, &change, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Keep a Job's proposal of new text for a workflow that exists, ready for the owner to approve.
pub(crate) async fn propose_workflow_change(
    State(served): State<Served>,
    Query(scope): Query<InManifest>,
    body: Bytes,
) -> Response {
    let asked: ipc::ProposeWorkflowChange = match ipc::decode_body("a change to propose", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.authoring_shared().propose_workflow_change(asked, scope.manifest()).await {
        Ok(change) => answer(StatusCode::OK, &change, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Write a ready change.
pub(crate) async fn approve_workflow_change(State(served): State<Served>, body: Bytes) -> Response {
    let asked: ipc::WorkflowChangeRef = match ipc::decode_body("a change to approve", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.authoring().approve_workflow_change(asked).await {
        Ok(approved) => answer(StatusCode::OK, &approved, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Put an open change aside.
pub(crate) async fn dismiss_workflow_change(State(served): State<Served>, body: Bytes) -> Response {
    let asked: ipc::WorkflowChangeRef = match ipc::decode_body("a change to dismiss", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.authoring().dismiss_workflow_change(asked).await {
        Ok(change) => answer(StatusCode::OK, &change, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Send a change back with notes.
pub(crate) async fn send_back_workflow_change(State(served): State<Served>, body: Bytes) -> Response {
    let asked: ipc::SendBackWorkflowChange = match ipc::decode_body("a change to send back", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.authoring_shared().send_back_workflow_change(asked).await {
        Ok(change) => answer(StatusCode::OK, &change, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Start a Job on Armada's own repository that lands a definition.
pub(crate) async fn propose_workflow_to_armada(State(served): State<Served>, body: Bytes) -> Response {
    let asked: ipc::ProposeToArmada = match ipc::decode_body("a workflow to propose", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.authoring_shared().propose_workflow_to_armada(asked).await {
        Ok(proposed) => answer(StatusCode::OK, &proposed, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Start a Job on Armada's own repository that builds what a change lacks.
pub(crate) async fn build_workflow_support(State(served): State<Served>, body: Bytes) -> Response {
    let asked: ipc::WorkflowChangeRef = match ipc::decode_body("a change to build support for", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.authoring_shared().build_workflow_support(asked).await {
        Ok(building) => answer(StatusCode::OK, &building, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// What one repository's catalogue left out of its workflows, each with why — #425.
pub(crate) async fn list_left_out_workflows(
    State(served): State<Served>,
    Query(scope): Query<InManifest>,
) -> Response {
    match served
        .queries()
        .list_left_out_workflows(scope.manifest())
        .await
    {
        Ok(left_out) => answer(StatusCode::OK, &left_out, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The versions of one workflow in one place, newest first.
pub(crate) async fn get_workflow_versions(State(served): State<Served>, Query(asked): Query<ChangesOf>) -> Response {
    match served
        .authoring()
        .get_workflow_versions(
            ipc::WorkflowId::carried(asked.workflow_id),
            asked.source,
            asked.project,
            asked.manifest_id.map(ipc::ManifestId::carried),
        )
        .await
    {
        Ok(found) => answer(StatusCode::OK, &found, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Put one version's text in the draft. **200**: the draft holds it when this answers, and nothing is published.
pub(crate) async fn revert_workflow(State(served): State<Served>, Query(scope): Query<InManifest>, body: Bytes) -> Response {
    let asked: ipc::RevertWorkflow = match ipc::decode_body("a workflow version to go back to", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.authoring().revert_workflow(asked, scope.manifest()).await {
        Ok(draft) => answer(StatusCode::OK, &draft, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}
