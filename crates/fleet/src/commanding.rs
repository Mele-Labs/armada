//! `api::Commands`, implemented over a real Fleet: every act a person takes.
//!
//! **The write half of the seam `serving` holds the read half of**, split out
//! because `api::Daemon` is three traits and Rust takes one impl block per
//! trait. Nothing here decides: each method converts the request, calls the
//! `Fleet` method that moves it, and maps a refusal through `Fleet::refusal`.
//!
//! A method added here is a delegating line into whichever module already
//! holds its logic.

use std::sync::Arc;

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use api::{Commands, Refusal};

use crate::daemon::Fleet;

impl<H, V, W> Commands for Fleet<H, V, W>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    /// A corrected Manifest, written and nothing more —
    /// [`editing`](mod@crate::editing). Where a form's edit is pending, the
    /// text goes into its pull request instead.
    ///
    /// **Not `Arc`, because nothing outlives the call.** The bytes are on disk
    /// when this answers; what the re-read makes of them is the watch's, and
    /// arrives as `manifest.reread`.
    async fn save_manifest_file(
        &self,
        asked: ipc::SaveManifestFile,
        manifest_id: Option<ipc::ManifestId>,
    ) -> Result<ipc::ManifestSaved, Refusal> {
        self.write_manifest_file(asked, &self.served_named(manifest_id.as_ref())?)
            .await
    }

    /// A form's edits, placed and sent — [`amending`](mod@crate::amending).
    ///
    /// **Not `Arc`**, for [`Commands::save_manifest_file`]'s reason: the edit
    /// is on disk or on the remote when this answers.
    async fn edit_manifest(
        &self,
        asked: ipc::EditManifest,
        manifest_id: Option<ipc::ManifestId>,
    ) -> Result<ipc::ManifestEdited, Refusal> {
        self.edit_manifest_file(asked, &self.served_named(manifest_id.as_ref())?)
            .await
    }

    /// One edit to a Setup proposal. Held in memory, so nothing is written.
    async fn edit_manifest_proposal(
        &self,
        asked: ipc::EditManifestProposal,
        repository: Option<String>,
    ) -> Result<ipc::ManifestProposal, Refusal> {
        self.edit_manifest_proposal(
            asked,
            self.repository_named(repository.as_deref())?.as_ref(),
        )
    }

    /// A Setup proposal, created on disk and never over a file that is there.
    async fn write_manifest_proposal(
        &self,
        asked: ipc::WriteManifestProposal,
        repository: Option<String>,
    ) -> Result<ipc::ManifestProposal, Refusal> {
        self.write_manifest_proposal(
            asked,
            self.repository_named(repository.as_deref())?.as_ref(),
        )
    }

    /// A person starting a server, for a Job or the main checkout. **The `Arc`
    /// is handed on**, so the server is a task of its own — `crate::servers`.
    ///
    /// **Not [`budgeted`]**, for the reason `save_limits` states: a server
    /// answers through its own refusal.
    async fn start_server(
        self: std::sync::Arc<Self>,
        caller: Option<api::Caller>,
        asked: ipc::StartServer,
        manifest_id: Option<ipc::ManifestId>,
    ) -> Result<ipc::ServerState, Refusal> {
        Fleet::start_server_answered(self, caller, asked, manifest_id).await
    }

    /// A restart onto `main` or the preview, started detached —
    /// [`crate::building`]. **Not `budgeted`**, `save_limits`' reason: no Job is
    /// touched, and the answer is that the wrapper has started.
    async fn change_fleet_build(
        &self,
        asked: ipc::ChangeFleetBuild,
    ) -> Result<ipc::FleetBuildChanging, Refusal> {
        self.fleet_build_changed(&asked).await
    }

    /// Move his Macs onto one build — [`crate::mac_update`]. **Not `budgeted`**, `change_fleet_build`'s reason.
    async fn update_mac(&self, asked: ipc::UpdateMac) -> Result<ipc::FleetBuildChanging, Refusal> {
        self.mac_updated(asked).await
    }

    /// Start the undo of the last restart — [`crate::building`]. **Not `budgeted`**, for the same
    /// reason: no Job is touched, and the answer is that the undo has started.
    async fn revert_fleet_build(&self) -> Result<ipc::FleetBuildReverting, Refusal> {
        self.revert_fleet_build_now()
    }

    /// Pick a Job for the next snapshot and start building it — [`crate::building`]. **Not
    /// `budgeted`**, for the same reason: no Job is touched, and the answer is that the build has started.
    async fn pick_fleet_build_job(&self, asked: ipc::PickFleetBuildJob) -> Result<ipc::FleetBuildSnapshotting, Refusal> {
        self.pick_fleet_build_job_now(&asked).await
    }

    /// Keep the Refresh row's id skipped and say the answer moved — [`crate::previewing`].
    async fn skip_preview_refresh(&self, asked: ipc::SkipPreviewRefresh) -> Result<ipc::PreviewRefreshSkipped, Refusal> {
        self.preview_refresh_skipped_now(asked).await
    }

    /// Mark a note of the build looked at — [`crate::build_noting`].
    async fn mark_build_note_looked_at(self: Arc<Self>, asked: ipc::MarkBuildNoteLookedAt) -> Result<ipc::BuildNotes, Refusal> {
        self.build_note_looked_at(asked).await
    }

    /// His words on a note, to its Job or to a new one — [`crate::build_noting`].
    async fn send_build_note_feedback(self: Arc<Self>, asked: ipc::SendBuildNoteFeedback) -> Result<ipc::BuildNoteFeedbackSent, Refusal> {
        self.build_note_answered(asked).await
    }

    /// His answer on a Ready to try card — [`crate::build_noting`].
    async fn answer_ready_to_try(self: Arc<Self>, asked: ipc::AnswerReadyToTry) -> Result<ipc::ThreadReadyToTry, Refusal> {
        self.ready_to_try_answered(asked).await
    }

    /// His press of Try it on a Ready to try card — [`crate::try_running`].
    async fn try_ready_to_try(self: Arc<Self>, asked: ipc::TryReadyToTry) -> Result<ipc::ReadyTryStarted, Refusal> {
        self.ready_to_try_tried(asked).await
    }

    /// Start the swap onto the snapshot — [`crate::building`]. **Not `budgeted`**, `revert_fleet_build`'s reason.
    async fn swap_fleet_build(&self) -> Result<ipc::FleetBuildSwapping, Refusal> {
        self.swap_fleet_build_now()
    }

    /// Keep the tried Jobs and tell the Jobs holding them to land — [`crate::building`]. **Not
    /// `budgeted`**: the tell is Fleet's news and asks the Jobs for no budget.
    async fn keep_fleet_build(self: Arc<Self>) -> Result<ipc::FleetBuildKept, Refusal> {
        self.keep_fleet_build_now().await
    }

    /// The one pull a held checkout is offered — `crate::catching_up`. **Not
    /// `budgeted`**, `change_fleet_build`'s reason: no Job is touched.
    async fn catch_up_checkout(
        &self,
        asked: ipc::CatchUpCheckout,
    ) -> Result<ipc::CheckoutCaughtUp, Refusal> {
        self.caught_up_checkout(asked).await
    }

    /// A held checkout's files sent up as a pull request —
    /// `crate::catching_up`. **Not `budgeted`**, for the same reason.
    async fn checkout_to_pull_request(
        self: Arc<Self>,
        asked: ipc::CheckoutToPullRequest,
    ) -> Result<ipc::CheckoutSentAsPullRequest, Refusal> {
        self.checkout_sent_as_pull_request(asked).await
    }

    /// Take back a rule a person always-allowed for this Manifest's
    /// repository — `crate::allowed::repository`. **Not `budgeted`**, for
    /// `save_limits`' reason: no Job is touched.
    async fn remove_repository_allowed_command(
        &self,
        removing: ipc::RemoveRepositoryAllowedCommand,
        manifest_id: Option<ipc::ManifestId>,
    ) -> Result<ipc::RepositoryAllowedCommands, Refusal> {
        let served = self.served_named(manifest_id.as_ref())?;
        Fleet::remove_repository_allowed_command(self, &served, &removing.run)
            .await
            .map_err(|why| self.repository_allow_refusal(why))?;
        Ok(ipc::RepositoryAllowedCommands {
            commands: self
                .repository_allowed(&served)
                .await
                .iter()
                .map(ipc::AllowedCommandRow::from)
                .collect(),
        })
    }

    /// Put an MCP server in Kit — `crate::kit`. It reaches no Drone until a
    /// person says so on one of the two acts below.
    async fn add_kit_server(
        &self,
        adding: ipc::AddKitServer,
        manifest_id: Option<ipc::ManifestId>,
    ) -> Result<ipc::KitServers, Refusal> {
        let served = self.served_named(manifest_id.as_ref())?;
        Fleet::add_kit_server(self, adding)
            .await
            .map_err(|why| self.kit_refusal(why))?;
        Ok(self.kit_servers_listed(&served).await)
    }

    /// Take one out of Kit, and every Manifest's word about it with it.
    async fn forget_kit_server(
        &self,
        forgetting: ipc::ForgetKitServer,
        manifest_id: Option<ipc::ManifestId>,
    ) -> Result<ipc::KitServers, Refusal> {
        let served = self.served_named(manifest_id.as_ref())?;
        Fleet::forget_kit_server(self, forgetting)
            .await
            .map_err(|why| self.kit_refusal(why))?;
        Ok(self.kit_servers_listed(&served).await)
    }

    /// Kit's own tier for one server.
    async fn set_kit_server_reach(
        &self,
        setting: ipc::SetKitServerReach,
        manifest_id: Option<ipc::ManifestId>,
    ) -> Result<ipc::KitServers, Refusal> {
        let served = self.served_named(manifest_id.as_ref())?;
        Fleet::set_kit_server_reach(self, setting)
            .await
            .map_err(|why| self.kit_refusal(why))?;
        Ok(self.kit_servers_listed(&served).await)
    }

    /// This Manifest's own word over one Kit server.
    async fn set_manifest_server_reach(
        &self,
        setting: ipc::SetManifestServerReach,
        manifest_id: Option<ipc::ManifestId>,
    ) -> Result<ipc::KitServers, Refusal> {
        let served = self.served_named(manifest_id.as_ref())?;
        Fleet::set_manifest_server_reach(self, &served, setting)
            .await
            .map_err(|why| self.kit_refusal(why))?;
        Ok(self.kit_servers_listed(&served).await)
    }

    /// Take a command out of Kit's allowlist: `crate::kit_allowlist`.
    async fn remove_kit_allowed_command(
        &self,
        removing: ipc::RemoveKitAllowedCommand,
    ) -> Result<ipc::KitAllowedCommands, Refusal> {
        self.remove_from_kit_allowlist(&removing.run).await
    }

    /// What a pasted source is: `crate::kit_pieces`.
    async fn look_at_kit_source(&self, asked: ipc::LookAtKitSource) -> Result<ipc::KitSourceFound, Refusal> {
        self.kit_source_looked_at(asked).await
    }

    /// Install what a look found: `crate::kit_pieces`.
    async fn install_kit_piece(&self, asked: ipc::InstallKitPiece) -> Result<ipc::KitPieceInstalled, Refusal> {
        self.kit_piece_installed(asked).await
    }

    /// A skill to the Trash or a plugin uninstalled: `crate::kit_pieces`.
    async fn remove_kit_piece(&self, asked: ipc::RemoveKitPiece) -> Result<ipc::KitPieceRemoved, Refusal> {
        self.kit_piece_removed(asked).await
    }

    /// A trashed skill put back: `crate::kit_pieces`.
    async fn restore_kit_piece(&self, asked: ipc::RestoreKitPiece) -> Result<ipc::KitInventory, Refusal> {
        self.kit_piece_restored(asked).await
    }

    /// A piece's corrected file, written where it is still what was read: `crate::kit_files`.
    async fn save_kit_file(&self, asked: ipc::SaveKitFile) -> Result<ipc::KitFile, Refusal> {
        self.kit_file_saved(asked).await
    }

    /// A piece in the person's editor or Finder: `crate::kit_files`.
    async fn open_kit_piece(&self, asked: ipc::OpenKitPiece) -> Result<ipc::KitPieceOpened, Refusal> {
        self.kit_piece_opened(asked).await
    }

    /// Write the Cockpit's flight controls to Kit: `crate::flight_controls`.
    async fn save_flight_controls(
        &self,
        controls: ipc::FlightControls,
    ) -> Result<ipc::FlightControlsRead, Refusal> {
        self.flight_controls_saved(controls).await
    }

    /// Write a repository's own flight controls where its runs are kept:
    /// `crate::flight_controls::repository`.
    async fn save_repository_flight_controls(
        &self,
        saving: ipc::SaveRepositoryFlightControls,
    ) -> Result<ipc::RepositoryFlightControls, Refusal> {
        self.repository_flight_controls_saved(saving).await
    }

    /// Keep the person's own `armada.yml` for a repository at the place their Kit keeps it:
    /// `crate::sharing`.
    async fn save_kit_manifest(
        &self,
        caller: Option<api::Caller>,
        saving: ipc::SaveKitManifest,
    ) -> Result<ipc::KitManifestSaved, Refusal> {
        self.kit_manifest_saved(caller, saving).await
    }

    /// Make a package from pieces a person keeps: `crate::sharing`.
    async fn share_package(&self, asked: ipc::SharePieces) -> Result<ipc::SharedPackage, Refusal> {
        self.package_made(asked).await
    }

    /// List what a package would add, writing nothing: `crate::sharing`.
    async fn read_package(&self, asked: ipc::PackageText) -> Result<ipc::PackageRead, Refusal> {
        self.package_read(asked).await
    }

    /// Add a package's pieces to the person's Kit: `crate::sharing`.
    async fn add_package(&self, asked: ipc::AddPackage) -> Result<ipc::PackageAdded, Refusal> {
        self.package_added(asked).await
    }

    /// Choose the repository an unbound piece is for: `crate::sharing`.
    async fn bind_unbound_piece(&self, asked: ipc::BindUnboundPiece) -> Result<ipc::PieceAdded, Refusal> {
        self.unbound_bound(asked).await
    }

    /// Commit a person's own piece by a Job of its own: `crate::committing`.
    async fn commit_to_repository(
        self: Arc<Self>,
        asked: ipc::CommitToRepository,
    ) -> Result<ipc::CommittedToRepository, Refusal> {
        self.committed_to_repository(asked).await
    }

    /// Approve a repository tile's current command on this Mac: `crate::flight_controls::approving`.
    async fn approve_repository_tile(
        &self,
        approving: ipc::ApproveRepositoryTile,
    ) -> Result<ipc::RepositoryFlightControls, Refusal> {
        self.repository_tile_approved(approving).await
    }

    /// Install the mod into the person's agent CLI, on their request — `crate::session_import`.
    async fn install_agent_mod(&self, asked: ipc::InstallAgentMod) -> Result<ipc::ModInstalled, Refusal> {
        self.agent_mod_installed(asked).await
    }

    /// Choose where a repository's remembered runs are written — `crate::run_memory`.
    async fn set_run_memory_place(&self, chosen: ipc::RunMemoryPlace) -> Result<ipc::RunMemoryPlace, Refusal> {
        self.run_memory_place_set(chosen).await
    }

    async fn set_notice_mute(&self, asked: ipc::SetNoticeMute) -> Result<ipc::SetNoticeMute, Refusal> {
        self.notice_mute_set(asked).await
    }

    /// Drop one remembered run for good — `crate::run_memory`.
    async fn drop_run_fact(&self, dropping: ipc::DropRunFact) -> Result<ipc::RunMemory, Refusal> {
        self.run_fact_dropped(dropping).await
    }

    /// Serve one more repository, from a folder — `crate::repositories`.
    async fn add_repository(
        &self,
        asked: ipc::AddRepository,
    ) -> Result<ipc::RepositorySummary, Refusal> {
        self.added_repository(asked).await
    }

    /// Serve the repository a pull request link names, unlisted — `crate::repositories`.
    async fn link_repository(
        self: Arc<Self>,
        asked: ipc::LinkRepository,
    ) -> Result<ipc::RepositorySummary, Refusal> {
        self.linked_repository(asked).await
    }

    /// Clone from a URL, then serve it — `crate::repositories`.
    async fn clone_repository(
        self: Arc<Self>,
        asked: ipc::CloneRepository,
    ) -> Result<ipc::RepositorySummary, Refusal> {
        self.cloned_repository(asked).await
    }

    /// Make a new project, start a repository in it, then serve it — `crate::repositories`.
    async fn create_project(
        self: Arc<Self>,
        asked: ipc::CreateProject,
    ) -> Result<ipc::RepositorySummary, Refusal> {
        self.created_project(asked).await
    }

    /// **Not [`budgeted`]**, for the reason `save_limits` states.
    async fn stop_server(&self, named: ipc::NamedServer) -> Result<ipc::ServerState, Refusal> {
        self.stopped_server(&named.id)
            .await
            .map_err(|why| self.server_refusal(why))
    }

    /// The pool reshaped on this machine — `crate::leasing`.
    async fn change_slot_pool(
        &self,
        change: ipc::ChangeSlotPool,
        manifest_id: Option<ipc::ManifestId>,
    ) -> Result<ipc::SlotPoolChanged, Refusal> {
        let changed = self.slot_pool_changed(change, manifest_id.as_ref()).await?;
        self.worktrees_changed().await;
        Ok(changed)
    }

    /// A stranded slot read, scrapped or stashed — `crate::rescuing`.
    async fn rescue_slot(
        self: Arc<Self>,
        asked: ipc::RescueSlot,
        manifest_id: Option<ipc::ManifestId>,
    ) -> Result<ipc::SlotRescued, Refusal> {
        let rescued = Fleet::rescue_slot(Arc::clone(&self), asked, manifest_id.as_ref()).await?;
        self.worktrees_changed().await;
        Ok(rescued)
    }
}
