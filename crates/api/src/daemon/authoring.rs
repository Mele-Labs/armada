//! Saving a workflow definition. Since 23.28.
//!
//! **Its own surface, and not a method of [`Commands`](super::Commands)**, which
//! was at the line the gate refuses a file over when this arrived. The reason
//! that stands without the line count is the one [`Retros`](super::Retros)
//! gives: this is whole on its own, one act with one body, and a handler that
//! takes only this cannot reach for anything else a command does.

use std::future::Future;

use std::sync::Arc;

use ipc::{
    ArmadaProposed, AskWorkflowChange, ManifestId, ProposeNewWorkflow, ProposeToArmada, ProposeWorkflowChange, PublishWorkflowDraft, RevertWorkflow,
    PutWorkflowDraft, SaveWorkflow, SendBackWorkflowChange, WorkflowChange, WorkflowChangeApproved, WorkflowChangeRef, WorkflowChanges,
    WorkflowCopy, WorkflowCopyDeleted, WorkflowDraft, WorkflowDraftDiscarded, WorkflowId, WorkflowPublished, WorkflowSaved, WorkflowVersions,
    WorkflowSupportBuilding,
};

use crate::daemon::Refusal;

#[api_twin::twin]
pub trait Authoring: Send + Sync + 'static {
    /// `save_workflow` — check one workflow definition against the repository's
    /// Checks and this machine's models, and write it in the scope named.
    ///
    /// **Checked before anything is written**, with the rules a loader applies,
    /// so a definition that is saved is one that loads. [`Refusal::Unacceptable`]
    /// with the loader's reason where it does not fit, where its id cannot be a
    /// file's name, and where the scope already holds the id and `overwrite` was
    /// not set; nothing is written in any of them. [`Refusal::Fault`] where the
    /// file will not be written. The definition is held when this answers.
    fn save_workflow(
        &self,
        save: SaveWorkflow,
        manifest_id: Option<ManifestId>,
    ) -> impl Future<Output = Result<WorkflowSaved, Refusal>> + Send;

    /// `delete_workflow_copy` — delete the file in a repository's or Kit's folder that defines
    /// one workflow. [`Refusal::Unacceptable`] for Armada's own, which is carried in the binary,
    /// and where that place holds no such definition. The three places are read again first.
    fn delete_workflow_copy(
        &self,
        copy: WorkflowCopy,
        manifest_id: Option<ManifestId>,
    ) -> impl Future<Output = Result<WorkflowCopyDeleted, Refusal>> + Send;

    /// `reset_workflow_copy` — rewrite a copy's file with Armada's definition of the same id,
    /// checked as [`Authoring::save_workflow`] checks. [`Refusal::Unacceptable`] for Armada's own,
    /// where Armada carries no such id, and where that place holds no copy.
    fn reset_workflow_copy(
        &self,
        copy: WorkflowCopy,
        manifest_id: Option<ManifestId>,
    ) -> impl Future<Output = Result<WorkflowSaved, Refusal>> + Send;

    /// `ask_workflow_change` — begin a change an agent drafts from the owner's words, and answer it
    /// `drafting` at once. **Takes the `Arc`** because the draft is a task of its own.
    /// [`Refusal::Unacceptable`] for a place that holds none of the id (Armada's own is held), blank words,
    /// and where no model could be asked. The result lands in the owner's draft where it still can.
    fn ask_workflow_change(
        self: Arc<Self>,
        asked: AskWorkflowChange,
        manifest_id: Option<ManifestId>,
    ) -> impl Future<Output = Result<WorkflowChange, Refusal>> + Send;

    /// `propose_new_workflow` — keep a workflow a Job proposes as a change that is ready at once and
    /// writes nothing until approved. [`Refusal::Unacceptable`] for a blank definition and for an id
    /// the scope already holds.
    fn propose_new_workflow(
        &self,
        proposed: ProposeNewWorkflow,
        manifest_id: Option<ManifestId>,
    ) -> impl Future<Output = Result<WorkflowChange, Refusal>> + Send;

    /// `propose_workflow_change` — keep a Job's new text for a workflow that exists as a change that is
    /// ready at once and writes nothing until approved. [`Refusal::NotFound`] for a workflow the place does
    /// not hold, [`Refusal::Unacceptable`] for a definition that does not read.
    fn propose_workflow_change(
        &self,
        proposed: ProposeWorkflowChange,
        manifest_id: Option<ManifestId>,
    ) -> impl Future<Output = Result<WorkflowChange, Refusal>> + Send;

    /// `list_workflow_changes` — the open changes to one workflow in one place, a project's by `project`.
    fn list_workflow_changes(
        &self,
        workflow_id: WorkflowId,
        source: String,
        project: Option<String>,
        manifest_id: Option<ManifestId>,
    ) -> impl Future<Output = Result<WorkflowChanges, Refusal>> + Send;

    /// `approve_workflow_change` — write a ready change through the save path, with overwrite.
    /// [`Refusal::NotFound`] for an unknown change, [`Refusal::IllegalMove`] for one that is not ready or
    /// whose file changed since it began.
    fn approve_workflow_change(
        &self,
        change: WorkflowChangeRef,
    ) -> impl Future<Output = Result<WorkflowChangeApproved, Refusal>> + Send;

    /// `dismiss_workflow_change` — put an open change aside.
    fn dismiss_workflow_change(
        &self,
        change: WorkflowChangeRef,
    ) -> impl Future<Output = Result<WorkflowChange, Refusal>> + Send;

    /// `send_back_workflow_change` — draft a ready or failed change again with the owner's notes.
    fn send_back_workflow_change(
        self: Arc<Self>,
        back: SendBackWorkflowChange,
    ) -> impl Future<Output = Result<WorkflowChange, Refusal>> + Send;

    /// `propose_workflow_to_armada` — start a Job on Armada's own repository that lands a definition.
    /// [`Refusal::Unacceptable`] where this Fleet does not serve it.
    fn propose_workflow_to_armada(
        self: Arc<Self>,
        proposed: ProposeToArmada,
    ) -> impl Future<Output = Result<ArmadaProposed, Refusal>> + Send;

    /// `build_workflow_support` — start a Job on Armada's own repository that builds what a `cannot`
    /// change lacks, and close the change. [`Refusal::IllegalMove`] for a change that is not `cannot`,
    /// [`Refusal::Unacceptable`] where this Fleet does not serve Armada's own repository.
    fn build_workflow_support(
        self: Arc<Self>,
        change: WorkflowChangeRef,
    ) -> impl Future<Output = Result<WorkflowSupportBuilding, Refusal>> + Send;

    /// `get_workflow_draft` — the draft of one workflow in one place, with its changes oldest first.
    /// [`Refusal::NotFound`] where none is kept.
    fn get_workflow_draft(
        &self,
        workflow_id: WorkflowId,
        source: String,
        project: Option<String>,
        manifest_id: Option<ManifestId>,
    ) -> impl Future<Output = Result<WorkflowDraft, Refusal>> + Send;

    /// `put_workflow_draft` — keep the owner's text as the draft, beginning it from what is published where there is
    /// none. **Any text is kept**; `unfit` on the answer says where it would not load.
    fn put_workflow_draft(
        &self,
        put: PutWorkflowDraft,
        manifest_id: Option<ManifestId>,
    ) -> impl Future<Output = Result<WorkflowDraft, Refusal>> + Send;

    /// `discard_workflow_draft` — throw away a draft and its changes. [`Refusal::NotFound`] where none is kept.
    fn discard_workflow_draft(
        &self,
        workflow_id: WorkflowId,
        source: String,
        project: Option<String>,
        manifest_id: Option<ManifestId>,
    ) -> impl Future<Output = Result<WorkflowDraftDiscarded, Refusal>> + Send;

    /// `publish_workflow_draft` — write the draft through the save path with overwrite, then delete it.
    /// [`Refusal::Unacceptable`] for a scope an Armada draft lacks or another draft differs in, and for what the loader
    /// refuses; [`Refusal::IllegalMove`] where what is published is no longer what the draft began from.
    fn publish_workflow_draft(
        &self,
        publish: PublishWorkflowDraft,
        manifest_id: Option<ManifestId>,
    ) -> impl Future<Output = Result<WorkflowPublished, Refusal>> + Send;

    /// `get_workflow_versions` — the versions of one workflow in one place, newest first. Empty, not
    /// [`Refusal::NotFound`], where nothing was published there.
    fn get_workflow_versions(
        &self,
        workflow_id: WorkflowId,
        source: String,
        project: Option<String>,
        manifest_id: Option<ManifestId>,
    ) -> impl Future<Output = Result<WorkflowVersions, Refusal>> + Send;

    /// `revert_workflow` — put one version's text in the draft as a change by `you`, beginning the draft where there is none.
    /// Nothing is published. [`Refusal::NotFound`] where the place has no such version.
    fn revert_workflow(
        &self,
        revert: RevertWorkflow,
        manifest_id: Option<ManifestId>,
    ) -> impl Future<Output = Result<WorkflowDraft, Refusal>> + Send;
}
