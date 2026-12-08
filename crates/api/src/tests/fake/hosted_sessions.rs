//! Hosted sessions, as the fake answers them: nothing is hosted here, so every
//! act is refused and the gate passes. What starts, holds and leases is
//! `fleet::session_host`'s, against a real store.

use std::sync::Arc;

use ipc::{
    AnswerSessionAsk, CloseSession, GateAnswer, MessagesHeld, MoveSession, RunSessionCommand, SendSessionMessage, SessionGate, SessionId, TakeHeld,
    SessionRecord, SessionSubagent, SessionThread, SetSessionWorkflow, StartSession, StopSession, TuneSession,
};

use super::FakeDaemon;
use crate::tests::shapes::run_id;
use crate::{HostedSessions, Refusal, StoredFile};

fn nothing_hosted() -> Refusal {
    Refusal::Unacceptable(ipc::WireError::raised(
        "fake.no_hosted_sessions",
        "the fake hosts no sessions",
        run_id(),
    ))
}

fn not_waiting(items: impl Iterator<Item = (SessionId, String)>) -> ipc::ItemsSettled {
    let refused = || ipc::ItemSettled::Refused { code: "fleet.items_not_waiting".into(), message: "the fake hosts no sessions".into() };
    ipc::ItemsSettled {
        outcomes: items.map(|(session_id, item)| ipc::ItemOutcome { session_id, item, outcome: refused() }).collect(),
    }
}

impl HostedSessions for FakeDaemon {
    async fn start_session(&self, start: StartSession) -> Result<SessionRecord, Refusal> {
        self.started.lock().expect("not poisoned").push(start);
        Err(nothing_hosted())
    }

    async fn dispatch_job(self: Arc<Self>, dispatch: ipc::DispatchJob) -> Result<ipc::JobDispatched, Refusal> {
        self.started.lock().expect("not poisoned").push(dispatch.start);
        Err(nothing_hosted())
    }

    async fn hand_to_session(self: Arc<Self>, _hand: ipc::HandToSession) -> Result<ipc::SessionHeld, Refusal> {
        Err(nothing_hosted())
    }

    async fn read_session_wait(self: Arc<Self>, _read: ipc::ReadSessionWait) -> Result<ipc::WaitReading, Refusal> {
        Err(nothing_hosted())
    }

    async fn start_waiting_now(self: Arc<Self>, _start: ipc::StartWaitingNow) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn send_session_message(
        self: Arc<Self>,
        _sent: SendSessionMessage,
    ) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn send_session_message_aiming(
        self: Arc<Self>,
        sent: SendSessionMessage,
        aim: Option<ipc::ModAim>,
    ) -> Result<SessionRecord, Refusal> {
        self.messages_aimed.lock().expect("messages aimed").push((sent, aim));
        Err(nothing_hosted())
    }

    async fn edit_session_message(self: Arc<Self>, _edit: ipc::EditSessionMessage) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn send_session_note(self: Arc<Self>, _note: ipc::SendSessionNote) -> Result<ipc::NoteSent, Refusal> {
        Err(nothing_hosted())
    }

    async fn send_session_notes(self: Arc<Self>, _notes: ipc::SendSessionNotes) -> Result<ipc::NotesSent, Refusal> {
        Err(nothing_hosted())
    }

    async fn send_notes_to_features(self: Arc<Self>, _sent: ipc::SendNotesToFeatures) -> Result<ipc::NotesRouted, Refusal> {
        Err(nothing_hosted())
    }

    async fn answer_session_ask(&self, _said: AnswerSessionAsk) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn answer_waiting(
        self: Arc<Self>,
        _said: ipc::AnswerWaiting,
    ) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn answer_waiting_parts(
        self: Arc<Self>,
        _said: ipc::AnswerWaitingParts,
    ) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn free_slot(self: Arc<Self>, _free: ipc::FreeSlot) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn move_in_line(self: Arc<Self>, _moved: ipc::MoveInLine) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn list_parked_ideas(self: Arc<Self>) -> Result<ipc::ParkedIdeas, Refusal> {
        Err(nothing_hosted())
    }

    async fn remove_parked_idea(self: Arc<Self>, _remove: ipc::RemoveParkedIdea) -> Result<ipc::ParkedIdeas, Refusal> {
        Err(nothing_hosted())
    }

    async fn dismiss_waiting(
        self: Arc<Self>,
        _dismiss: ipc::DismissWaiting,
    ) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    /// Holds nothing waiting: every item reads as no longer waiting. Fleet's tests read the settling.
    async fn answer_items(self: Arc<Self>, answer: ipc::AnswerItems, _refused: Vec<Option<ipc::ItemSettled>>) -> ipc::ItemsSettled {
        not_waiting(answer.items.into_iter().map(|one| (one.session_id, one.item)))
    }

    async fn dismiss_items(self: Arc<Self>, dismiss: ipc::DismissItems, _refused: Vec<Option<ipc::ItemSettled>>) -> ipc::ItemsSettled {
        not_waiting(dismiss.items.into_iter().map(|one| (one.session_id, one.item)))
    }

    async fn convert_draft_to_document(
        self: Arc<Self>,
        _convert: ipc::ConvertDraftToDocument,
    ) -> Result<ipc::DraftDocument, Refusal> {
        Err(nothing_hosted())
    }

    async fn send_quiz_round(self: Arc<Self>, _caller: Option<crate::Caller>, _send: ipc::SendQuizRound) -> Result<ipc::QuizRoundSent, Refusal> {
        Err(nothing_hosted())
    }

    async fn answer_quiz_round(self: Arc<Self>, _said: ipc::AnswerQuizRound) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn discuss_quiz_question(self: Arc<Self>, _said: ipc::DiscussQuizQuestion) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn reopen_waiting(
        self: Arc<Self>,
        _reopen: ipc::ReopenWaiting,
    ) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn done_waiting(
        self: Arc<Self>,
        _done: ipc::DoneWaiting,
    ) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn confirm_waiting(
        self: Arc<Self>,
        _confirm: ipc::ConfirmWaiting,
    ) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn confirm_later(&self, _confirm: ipc::ConfirmLater) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn get_plan_usage(&self) -> Result<ipc::PlanUsage, Refusal> {
        Ok(ipc::PlanUsage::default())
    }

    async fn get_model_downshift(&self) -> Result<ipc::ModelDownshiftState, Refusal> {
        Ok(ipc::ModelDownshiftState::default())
    }

    async fn get_agent_sign_in(&self) -> Result<ipc::AgentSignIn, Refusal> {
        Ok(ipc::AgentSignIn::default())
    }

    async fn start_agent_sign_in(self: Arc<Self>) -> Result<ipc::AgentSignIn, Refusal> {
        Err(nothing_hosted())
    }

    async fn accept_downshift(&self) -> Result<ipc::ModelDownshiftState, Refusal> {
        Err(nothing_hosted())
    }

    async fn restore_downshift(&self) -> Result<ipc::ModelDownshiftState, Refusal> {
        Err(nothing_hosted())
    }

    async fn keep_downshift(&self) -> Result<ipc::ModelDownshiftState, Refusal> {
        Err(nothing_hosted())
    }

    async fn settle_downshift(&self) -> Result<ipc::ModelDownshiftState, Refusal> {
        Err(nothing_hosted())
    }

    async fn tune_session(&self, _tuned: TuneSession) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn run_session_command(&self, _run: RunSessionCommand) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn close_session(self: std::sync::Arc<Self>, _closed: CloseSession) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn move_session(self: std::sync::Arc<Self>, _moved: MoveSession) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn set_session_auto_land(self: std::sync::Arc<Self>, _asked: ipc::SetSessionAutoLand) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn set_session_project(&self, _asked: ipc::SetSessionProject) -> Result<ipc::SessionList, Refusal> {
        Err(nothing_hosted())
    }

    /// Two servers, one waiting on a sign-in; the job named `closed` is refused as Fleet refuses one.
    async fn get_session_mcp(&self, id: SessionId) -> Result<ipc::SessionMcp, Refusal> {
        if id.as_str() == "closed" {
            return Err(Refusal::IllegalMove(ipc::WireError::raised("fleet.session_closed", "job closed was closed", run_id())));
        }
        Ok(ipc::SessionMcp { servers: two_servers() })
    }

    /// Two answers and one learnt line; the job named `closed` is refused as Fleet refuses one nobody hosts.
    async fn get_session_quick(&self, id: SessionId) -> Result<ipc::SessionQuick, Refusal> {
        if id.as_str() == "closed" {
            return Err(Refusal::Unacceptable(ipc::WireError::raised("fleet.no_such_session", "no job Fleet hosts is named closed", run_id())));
        }
        Ok(ipc::SessionQuick { asked: vec!["Yes, go on".to_string(), "Not yet".to_string()], learnt: vec!["Just get it done".to_string()] })
    }

    /// Nothing made: the routes are what the api tests read, and Fleet's tests read the list.
    async fn get_job_artifacts(&self, _id: SessionId) -> Result<Vec<ipc::JobArtifact>, Refusal> {
        Ok(Vec::new())
    }

    /// Held nothing to read: Fleet's tests read what reading does.
    async fn get_project_asset(
        &self, _caller: Option<crate::Caller>, _asset: ipc::ProjectAssetPath,
    ) -> Result<(String, Vec<u8>), Refusal> {
        Ok(("image/png".to_string(), b"picture".to_vec()))
    }

    async fn share_project_file_set(
        &self, _caller: Option<crate::Caller>, share: ipc::ShareProjectFileSet,
    ) -> Result<ipc::ProjectArtifactLink, Refusal> {
        Ok(ipc::ProjectArtifactLink { project: share.project, artifact: "file-set".into() })
    }

    async fn get_artifact(&self, _caller: Option<crate::Caller>, asked: ipc::GetArtifact) -> Result<ipc::ArtifactRead, Refusal> {
        Err(Refusal::Unacceptable(ipc::WireError::raised("fleet.artifact_not_held", format!("no artifact `{}`", asked.artifact), run_id())))
    }

    async fn get_project_artifacts(&self, _project: String) -> Result<Vec<ipc::ProjectArtifact>, Refusal> {
        Ok(Vec::new())
    }

    /// Held nothing to archive: Fleet's tests read what archiving does.
    async fn archive_artifact(
        self: Arc<Self>,
        _caller: Option<crate::Caller>,
        _by: ipc::ArtifactBy,
        archive: ipc::ArtifactRef,
    ) -> Result<ipc::JobArtifact, Refusal> {
        Err(Refusal::Unacceptable(ipc::WireError::raised("fleet.artifact_not_held", format!("no artifact `{}`", archive.artifact), run_id())))
    }

    async fn restore_artifact(&self, _caller: Option<crate::Caller>, restore: ipc::ArtifactRef) -> Result<ipc::JobArtifact, Refusal> {
        Err(Refusal::Unacceptable(ipc::WireError::raised("fleet.artifact_not_held", format!("no artifact `{}`", restore.artifact), run_id())))
    }

    async fn save_artifact_edit(self: Arc<Self>, edit: ipc::SaveArtifactEdit) -> Result<ipc::JobArtifact, Refusal> {
        Err(Refusal::Unacceptable(ipc::WireError::raised("fleet.artifact_not_held", format!("no artifact `{}`", edit.artifact), run_id())))
    }

    async fn press_page_action(self: Arc<Self>, press: ipc::PressPageAction) -> Result<ipc::PagePress, Refusal> {
        Err(Refusal::Unacceptable(ipc::WireError::raised("fleet.artifact_not_held", format!("no artifact `{}`", press.artifact), run_id())))
    }

    async fn cast_page_vote(self: Arc<Self>, cast: ipc::CastPageVote) -> Result<ipc::VoteCast, Refusal> {
        Err(Refusal::Unacceptable(ipc::WireError::raised("fleet.artifact_not_held", format!("no artifact `{}`", cast.artifact), run_id())))
    }

    async fn add_part(&self, _caller: Option<crate::Caller>, add: ipc::AddPart) -> Result<SessionRecord, Refusal> {
        Err(Refusal::Unacceptable(ipc::WireError::raised("fleet.part_unnamed", format!("no job for `{}`", add.title), run_id())))
    }

    async fn show_prototype(self: Arc<Self>, _caller: Option<crate::Caller>, show: ipc::ShowPrototype) -> Result<SessionRecord, Refusal> {
        Err(Refusal::Unacceptable(ipc::WireError::raised("fleet.part_unnamed", format!("no job for `{}`", show.title), run_id())))
    }

    async fn answer_part(self: Arc<Self>, answer: ipc::AnswerPart) -> Result<ipc::JobArtifact, Refusal> {
        Err(Refusal::Unacceptable(ipc::WireError::raised("fleet.artifact_not_held", format!("no artifact `{}`", answer.artifact), run_id())))
    }

    async fn get_artifact_page_source(&self, _id: SessionId, artifact: String, _revision: Option<u32>) -> Result<String, Refusal> {
        if ipc::blocks::is_block_document(&artifact) {
            return Ok(String::from(r#"{"title":"Warm builds","kind":"findings","blocks":[]}"#));
        }
        Err(Refusal::Unacceptable(ipc::WireError::raised("fleet.artifact_not_held", format!("no artifact `{artifact}`"), run_id())))
    }

    async fn mark_artifact_seen(&self, mark: ipc::MarkArtifactSeen) -> Result<ipc::ArtifactSeen, Refusal> {
        Err(Refusal::Unacceptable(ipc::WireError::raised("fleet.artifact_not_held", format!("no artifact `{}`", mark.artifact), run_id())))
    }

    async fn get_artifact_page(&self, _id: SessionId, artifact: String, _revision: Option<u32>) -> Result<crate::SealedPage, Refusal> {
        Err(Refusal::Unacceptable(ipc::WireError::raised("fleet.artifact_not_held", format!("no artifact `{artifact}`"), run_id())))
    }

    async fn get_hosted_artifact_page(&self, id: SessionId, artifact: String, revision: Option<u32>) -> Result<crate::SealedPage, Refusal> {
        self.get_artifact_page(id, artifact, revision).await
    }

    async fn get_prototype_pictures(&self, _id: SessionId, artifact: String, _part: String, _revision: u32) -> Result<ipc::PrototypePictures, Refusal> {
        Err(Refusal::Unacceptable(ipc::WireError::raised("fleet.artifact_not_held", format!("no artifact `{artifact}`"), run_id())))
    }

    async fn get_prototype_picture(&self, _id: SessionId, _artifact: String, part: String, _revision: u32, _state: String) -> Result<Vec<u8>, Refusal> {
        Err(Refusal::NotFound(ipc::WireError::raised("fleet.prototype_picture_unknown", format!("no picture of `{part}`"), run_id())))
    }

    async fn act_on_session_mcp(&self, asked: ipc::ActOnSessionMcp) -> Result<ipc::SessionMcpActed, Refusal> {
        let sign_in = (asked.act == ipc::McpServerAct::SignIn).then(|| ipc::McpSignIn {
            url: format!("https://{}.example/authorize", asked.server),
            callback_expected: true,
        });
        Ok(ipc::SessionMcpActed { servers: two_servers(), sign_in })
    }

    async fn view_session(&self, _asked: ipc::ViewSession) -> Result<SessionRecord, Refusal> {
        Err(Refusal::Fault(ipc::WireError::raised("fake.unused", "unused", ipc::RunId::carried("fake"))))
    }

    async fn get_calls(&self) -> Result<ipc::StandingCalls, Refusal> {
        Ok(ipc::StandingCalls::default())
    }

    async fn open_call(&self, _asked: ipc::OpenStandingCall) -> Result<ipc::StandingCalls, Refusal> {
        Ok(ipc::StandingCalls::default())
    }

    async fn pause_session(&self, _asked: ipc::PauseSession) -> Result<SessionRecord, Refusal> {
        Err(Refusal::Fault(ipc::WireError::raised("fake.unused", "unused", ipc::RunId::carried("fake"))))
    }

    async fn snooze_session(self: std::sync::Arc<Self>, _asked: ipc::SnoozeSession) -> Result<SessionRecord, Refusal> {
        Err(Refusal::Fault(ipc::WireError::raised("fake.unused", "unused", ipc::RunId::carried("fake"))))
    }

    async fn wait_on_job(self: std::sync::Arc<Self>, _caller: Option<crate::Caller>, _asked: ipc::WaitOnJob) -> Result<SessionRecord, Refusal> {
        Err(Refusal::Fault(ipc::WireError::raised("fake.unused", "unused", ipc::RunId::carried("fake"))))
    }

    async fn clear_wait(self: std::sync::Arc<Self>, _caller: Option<crate::Caller>, _asked: ipc::ClearWait) -> Result<SessionRecord, Refusal> {
        Err(Refusal::Fault(ipc::WireError::raised("fake.unused", "unused", ipc::RunId::carried("fake"))))
    }

    async fn prioritise_session(&self, _asked: ipc::PrioritiseSession) -> Result<SessionRecord, Refusal> {
        Err(Refusal::Fault(ipc::WireError::raised("fake.unused", "unused", ipc::RunId::carried("fake"))))
    }

    /// Refused as Fleet refuses a job it does not host, so a route test reads a refusal; the job named
    /// `closed` is refused as a closed one, any other restarts.
    async fn mend_session_tools(self: std::sync::Arc<Self>, asked: ipc::MendSessionTools) -> Result<SessionRecord, Refusal> {
        match asked.session_id.as_str() {
            "closed" => Err(Refusal::IllegalMove(ipc::WireError::raised("fleet.session_closed", "job closed was closed", run_id()))),
            "terminal" => Err(Refusal::Unacceptable(ipc::WireError::raised("fleet.session_tools_unmendable", "job terminal runs in a terminal", run_id()))),
            _ => Err(Refusal::Fault(ipc::WireError::raised("fake.unused", "unused", ipc::RunId::carried("fake")))),
        }
    }

    async fn start_again(self: std::sync::Arc<Self>, _asked: ipc::StartAgain) -> Result<SessionRecord, Refusal> {
        Err(Refusal::Fault(ipc::WireError::raised("fake.unused", "unused", ipc::RunId::carried("fake"))))
    }

    async fn resume_session(self: std::sync::Arc<Self>, _asked: ipc::ResumeSession) -> Result<SessionRecord, Refusal> {
        Err(Refusal::Fault(ipc::WireError::raised("fake.unused", "unused", ipc::RunId::carried("fake"))))
    }

    async fn retry_handoff(self: std::sync::Arc<Self>, _retry: ipc::RetryHandoff) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn stop_session(&self, _stopped: StopSession) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn send_now(&self, _asked: ipc::SendNow) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn set_session_workflow(self: Arc<Self>, _set: SetSessionWorkflow) -> Result<SessionRecord, Refusal> {
        self.session_row.lock().expect("session row").clone().ok_or_else(nothing_hosted)
    }

    async fn skip_session_step(self: Arc<Self>, _skip: ipc::SkipSessionStep) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn jump_session_step(self: Arc<Self>, _jump: ipc::JumpSessionStep) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn get_affected_jobs(
        self: Arc<Self>,
        _workflow_id: ipc::WorkflowId,
        _source: String,
        _project: Option<String>,
        _manifest_id: Option<ipc::ManifestId>,
    ) -> Result<ipc::AffectedJobs, Refusal> {
        Ok(ipc::AffectedJobs {
            jobs: vec![ipc::AffectedJob {
                session_id: SessionId::carried("s1"),
                title: None,
                manifest_id: ipc::ManifestId::carried("01FIXTUREMANIFEST"),
                step_id: Some("plan".into()),
                step_label: Some("Plan".into()),
                survives: false,
                pinned: true,
                edited: false,
                on_version: Some(2),
            }],
        })
    }

    async fn migrate_jobs(self: Arc<Self>, migrate: ipc::MigrateJobs, _manifest_id: Option<ipc::ManifestId>) -> Result<ipc::MigratedJobs, Refusal> {
        Ok(ipc::MigratedJobs {
            results: migrate
                .session_ids
                .into_iter()
                .map(|session_id| ipc::MigrateResult { session_id, moved: true, step_id: None, step_label: None, code: None, message: None })
                .collect(),
        })
    }

    /// A Job's copy with a rule long enough to show whether a door's answer carries the text of a piece.
    async fn change_session_steps(self: Arc<Self>, change: ipc::ChangeSessionSteps) -> Result<ipc::JobCopy, Refusal> {
        let step = |id: &str| ipc::JobCopyStep { id: id.into(), label: id.into(), about: None, instructions: None, ends_on: Vec::new(), skipped: false };
        Ok(ipc::JobCopy {
            session_id: change.session_id,
            workflow: Some(ipc::WorkflowId::carried("bug")),
            own: true,
            steps: vec![step("plan"), step("dispatch"), step("handoff")],
            lifecycles: Vec::new(),
            rules: vec![ipc::JobCopyPiece { id: "deploy_watch".into(), text: "version: 1\n".repeat(200) }],
            changes: vec![ipc::JobCopyChange {
                lane: "workflow".into(),
                item: "dispatch".into(),
                text: "Added after plan by the Job".into(),
                by: ipc::ChangedBy::Job,
                at: ipc::Instant::carried("2026-10-30T09:00:00.000Z"),
                dropped: false,
            }],
        })
    }

    async fn change_job_copy(self: Arc<Self>, _change: ipc::ChangeJobCopy) -> Result<ipc::JobCopy, Refusal> {
        Err(nothing_hosted())
    }

    async fn get_for_you(self: Arc<Self>, session_id: Option<SessionId>) -> Result<ipc::ForYou, Refusal> {
        let job = session_id.unwrap_or_else(|| SessionId::carried("s-1"));
        Ok(ipc::ForYou { job, waiting: Vec::new(), building: Vec::new(), landing: Vec::new() })
    }

    async fn withdraw_for_you(self: Arc<Self>, withdraw: ipc::WithdrawForYou) -> Result<ipc::ForYou, Refusal> {
        self.get_for_you(withdraw.session_id).await
    }

    async fn order_waiting(self: Arc<Self>, _order: ipc::OrderWaiting) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn later_waiting(self: Arc<Self>, _later: ipc::LaterWaiting) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn join_talk(self: Arc<Self>, _join: ipc::JoinTalk) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn order_for_you(self: Arc<Self>, order: ipc::OrderForYou) -> Result<ipc::ForYou, Refusal> {
        self.get_for_you(order.session_id).await
    }

    async fn line_for_you(self: Arc<Self>, line: ipc::LineForYou) -> Result<ipc::ForYou, Refusal> {
        Err(Refusal::Unacceptable(ipc::WireError::raised(ipc::FOR_YOU_UNKNOWN, format!("no row `{}`", line.id), run_id())))
    }

    async fn add_for_you(self: Arc<Self>, _add: ipc::AddForYou) -> Result<ipc::ForYouAdded, Refusal> {
        Ok(ipc::ForYouAdded { id: String::from("added:1") })
    }

    async fn get_job_copy(self: Arc<Self>, _session_id: Option<SessionId>) -> Result<ipc::JobCopy, Refusal> {
        Err(nothing_hosted())
    }

    async fn keep_job_workflow(self: Arc<Self>, _keep: ipc::KeepJobWorkflow) -> Result<ipc::WorkflowChange, Refusal> {
        Err(nothing_hosted())
    }

    async fn keep_job_piece(self: Arc<Self>, _keep: ipc::KeepJobPiece) -> Result<ipc::JobPieceProposed, Refusal> {
        Err(nothing_hosted())
    }

    async fn begin_session(self: Arc<Self>, _begin: ipc::BeginSession) -> Result<SessionRecord, Refusal> {
        Err(nothing_hosted())
    }

    async fn release_session_holds(
        &self,
        _release: ipc::ReleaseSessionHolds,
    ) -> Result<ipc::SessionHoldsReleased, Refusal> {
        Err(nothing_hosted())
    }

    async fn get_session(self: Arc<Self>, _id: SessionId) -> Result<SessionThread, Refusal> {
        Err(nothing_hosted())
    }

    async fn get_session_window(self: Arc<Self>, _id: SessionId, _window: ipc::SessionWindow) -> Result<SessionThread, Refusal> {
        Err(nothing_hosted())
    }

    async fn get_job_thread(self: Arc<Self>, _read: ipc::JobThreadRead) -> Result<ipc::JobThread, Refusal> {
        Err(nothing_hosted())
    }

    async fn get_session_subagent(&self, _id: SessionId, _subagent: String) -> Result<SessionSubagent, Refusal> {
        Err(nothing_hosted())
    }

    async fn get_repository_file(&self, _id: SessionId, _path: String) -> Result<ipc::RepositoryFile, Refusal> {
        Err(nothing_hosted())
    }

    async fn read_file(
        &self,
        _manifest_id: Option<ipc::ManifestId>,
        _session_id: Option<SessionId>,
        _path: String,
    ) -> Result<ipc::FileRead, Refusal> {
        Err(nothing_hosted())
    }

    async fn save_file(self: Arc<Self>, _save: ipc::SaveFile) -> Result<ipc::FileSaved, Refusal> {
        Err(nothing_hosted())
    }

    async fn start_job_with_edit(self: Arc<Self>, _start: ipc::StartJobWithEdit) -> Result<ipc::JobWithEdit, Refusal> {
        Err(nothing_hosted())
    }

    async fn get_session_branch_patch(&self, _id: SessionId) -> Result<ipc::SessionBranchPatch, Refusal> {
        Err(nothing_hosted())
    }

    async fn get_session_file(&self, _id: SessionId, _file: String) -> Result<StoredFile, Refusal> {
        Err(nothing_hosted())
    }

    async fn gate_session_call(self: Arc<Self>, _gate: SessionGate) -> Result<GateAnswer, Refusal> {
        Ok(GateAnswer::pass())
    }

    async fn ask_from_terminal(&self, _ask: ipc::TerminalAsk) -> Result<ipc::TerminalAsked, Refusal> {
        Ok(ipc::TerminalAsked::Gone {})
    }

    async fn take_held_messages(&self, _ask: TakeHeld) -> Result<MessagesHeld, Refusal> {
        Ok(MessagesHeld::default())
    }
}

fn two_servers() -> Vec<ipc::SessionMcpServer> {
    vec![
        ipc::SessionMcpServer {
            name: "ledger".to_string(),
            state: ipc::McpServerState::Connected,
            error: None,
            scope: Some("user".to_string()),
            tools: 3,
        },
        ipc::SessionMcpServer {
            name: "linear".to_string(),
            state: ipc::McpServerState::NeedsSignIn,
            error: None,
            scope: None,
            tools: 0,
        },
    ]
}
