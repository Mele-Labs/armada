//! `api::HostedSessions`, over a real Fleet: start a session, take a message,
//! answer an ask, tune, close, read. Since 23.49.
//!
//! **Nothing here waits on a process.** A message is written to its input and
//! answered at once; what comes back is the thread's, a row at a time.

use std::sync::Arc;
use std::time::Duration;

use api::{HostedSessions, Refusal, Sessions, StoredFile};
use ipc::{
    AnswerSessionAsk, CloseSession, GateAnswer, HostedFacts, ManifestId,
    MoveSession, RunSessionCommand, SendSessionMessage, SessionGate, SessionId, SessionMode, SessionRecord, SessionRow,
    SessionSubagent, SessionThread, SessionTurn, SessionVoice, StartSession, StopSession, TuneSession,
    WireError,
};
use store::{Holder, KeptHosting, KeptSession};

use super::address_of;
use super::process::{Heard, Start};
use super::rows::{mention_line, new_id, UserLine};
use super::uploads::ATTACHMENT_REFUSED;
use crate::daemon::Fleet;
use crate::repositories::Served;

internal! {
mod ask_answered;
mod batching;
mod conditions;
mod informing;
mod limit_holding;
mod pace_holding;
mod living;
mod sending;
mod starting;
mod switching;
mod telling;
}

pub use batching::NoticeBatches;
pub use starting::SideStart;
pub use telling::Told;

/// A session id that names nothing. A 422.
pub const NO_SUCH_SESSION: &str = "fleet.no_such_session";
/// A message or a tune to a session that was closed. A 409.
const SESSION_CLOSED: &str = "fleet.session_closed";
/// The ledger rows that say a session holds a slot in the pool.
pub(super) const SLOT_KINDS: [&str; 2] = ["slot", "branch"];
/// A command that is not one slash command, or a session that is not a terminal one. A 422.
pub(super) const SESSION_COMMAND_REFUSED: &str = "fleet.session_command_refused";
/// A message with neither words nor a file. A 422.
pub const MESSAGE_EMPTY: &str = "fleet.session_message_empty";
/// A reattached session the keeper called busy, and that then says nothing for
/// this long, missed its turn's end: it goes to Idle.
const REATTACH_QUIET: Duration = Duration::from_secs(120);

/// The agent's process would not start. A 500.
pub const SESSION_UNSTARTED: &str = "fleet.session_unstarted";
/// An answer naming no ask that is waiting. A 409.
const SESSION_ASK_NOT_WAITING: &str = "fleet.session_ask_not_waiting";

/// An answer to an ask with questions that leaves one unanswered. A 422.
const SESSION_ANSWER_INCOMPLETE: &str = "fleet.session_answer_incomplete";
/// An "always" answer naming no folder, or one that does not hold the path asked about. A 422.
const SESSION_ANSWER_NOT_A_FOLDER: &str = "fleet.session_answer_not_a_folder";
/// A "like this" answer naming neither the ask's kind nor its program alone. A 422.
const SESSION_ANSWER_NOT_ITS_KIND: &str = "fleet.session_answer_not_its_kind";
/// How Fleet signs a word it sends a session: a named voice beside the sessions that write to
/// one, so no new kind of row reaches Bridge.
pub const FLEET_NAME: &str = "Fleet";

/// How a run ended, as a hosted thread keeps it in a `ran` row.
pub struct RunEnd {
    pub command: String,
    /// `None` where the run was stopped or a signal ended it.
    pub code: Option<i32>,
    /// The last lines it printed, as plain text.
    pub tail: String,
}

/// What a thread keeps of the words that start a turn.
enum Written {
    Message(SessionVoice),
    Ran(RunEnd),
    /// Fleet's message, tagged with the notice it is, so a person can mute that notice.
    Noticed(ipc::Notice),
    /// A row of the caller's own, in place of a message: the words are still what the agent is sent.
    Row(SessionRow),
    /// The person's message telling the Job a side question's answer (`tell_aside`): his, as
    /// `Message(You)` is, and marked with the aside it came from.
    Told(String),
}

impl Written {
    /// Whether these are the person's words, read and kept as his.
    fn yours(&self) -> bool {
        matches!(self, Written::Message(SessionVoice::You) | Written::Told(_))
    }
}

/// What Fleet marks a hosted session as at its start. **No `start_session` call can**: the mark is
/// Fleet's to give.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marked {
    Plain,
    /// A Mod Job, started by `start_mod_session`.
    Mod,
    /// A Mod Job where Armada's own repository is not served: it runs in the mods folder, with no
    /// Manifest, and so never leases a slot or cuts a branch.
    ModsFolder,
    /// A project's own session: no repository, no slot and no Manifest, in a folder of its own.
    Operator,
}

pub fn mode_text(mode: SessionMode) -> &'static str {
    match mode {
        SessionMode::Ask => "ask",
        SessionMode::Auto => "auto",
        SessionMode::AcceptEdits => "accept_edits",
        SessionMode::Plan => "plan",
    }
}

pub fn mode_of(text: &str) -> SessionMode {
    match text {
        "ask" => SessionMode::Ask,
        "accept_edits" => SessionMode::AcceptEdits,
        "plan" => SessionMode::Plan,
        _ => SessionMode::Auto,
    }
}

/// The first line of a message, as the title of a session that has none.
pub(super) fn title_of(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    Some(line.chars().take(60).collect())
}

/// A subagent's transcript as the wire has it. `parent` is the Session's resolved model and the
/// window it reported, which the subagent shares when it runs on the same model id.
fn subagent_read(thread: adapters::terminal_thread::Subagent, parent: Option<(String, u64)>) -> SessionSubagent {
    let parent = parent.as_ref().map(|(model, window)| (model.as_str(), *window));
    let model = thread.gauge.model;
    SessionSubagent {
        items: crate::thread_view::subagent_items(&thread.rows),
        rows: thread.rows,
        finished: thread.finished,
        report: thread.report,
        context_tokens: thread.gauge.tokens,
        context_window: thread
            .gauge
            .tokens
            .map(|tokens| adapters::terminal_thread::window_for(tokens, model.as_deref(), parent)),
        model,
    }
}

impl HostedSessions for Fleet {
    async fn start_session(&self, mut start: StartSession) -> Result<SessionRecord, Refusal> {
        // Read only through `start_session_reading`, which holds the Fleet a task needs.
        start.request = None;
        if let Some(from) = start.fork.take() {
            return self.start_forked(start, from).await;
        }
        let start = self.start_in_its_only_project(start).await;
        self.started_hosted(start, Marked::Plain).await
    }

    async fn start_session_reading(
        self: Arc<Self>,
        start: StartSession,
    ) -> Result<SessionRecord, Refusal> {
        self.started_reading(start).await
    }

    async fn dispatch_job(self: Arc<Self>, dispatch: ipc::DispatchJob) -> Result<ipc::JobDispatched, Refusal> {
        self.job_dispatched(dispatch).await
    }

    async fn hand_to_session(self: Arc<Self>, hand: ipc::HandToSession) -> Result<ipc::SessionHeld, Refusal> {
        self.group_handed(hand).await
    }

    async fn read_session_wait(self: Arc<Self>, read: ipc::ReadSessionWait) -> Result<ipc::WaitReading, Refusal> {
        self.wait_read(read).await
    }

    async fn start_waiting_now(self: Arc<Self>, start: ipc::StartWaitingNow) -> Result<SessionRecord, Refusal> {
        self.waiting_started_now(start.session_id.as_str()).await
    }

    async fn message_reach(self: Arc<Self>, caller: api::Caller, to: ipc::MessageTo) -> Result<ipc::MessageReach, Refusal> {
        self.message_reach_of(caller, to).await
    }

    async fn quiet_jobs(self: Arc<Self>, caller: api::Caller, of: ipc::QuietJobsOf) -> Result<ipc::QuietJobs, Refusal> {
        self.quiet_jobs_of(caller, of.session_id.as_ref()).await
    }

    /// Fleet's own sends reach a Job here, and none of them is the person in it.
    async fn send_session_message(
        self: Arc<Self>,
        sent: SendSessionMessage,
    ) -> Result<SessionRecord, Refusal> {
        let terminal = self.terminal_session(sent.session_id.as_str()).await?;
        self.mod_message_sent(terminal, sent, None, None).await
    }

    /// The route a client's message takes: the person writing to the Job is him in it.
    async fn send_session_message_aiming(
        self: Arc<Self>,
        sent: SendSessionMessage,
        aim: Option<ipc::ModAim>,
    ) -> Result<SessionRecord, Refusal> {
        let terminal = self.terminal_session(sent.session_id.as_str()).await?;
        self.visit_kept(sent.session_id.as_str()).await;
        self.mod_message_sent(terminal, sent, aim, None).await
    }

    /// The route a client's message takes with the item on his screen: one line naming it goes ahead of his words.
    async fn send_session_message_on_screen(
        self: Arc<Self>,
        sent: SendSessionMessage,
        aim: Option<ipc::ModAim>,
        on_screen: Option<String>,
    ) -> Result<SessionRecord, Refusal> {
        let terminal = self.terminal_session(sent.session_id.as_str()).await?;
        self.visit_kept(sent.session_id.as_str()).await;
        let ahead = self.on_screen_line(sent.session_id.as_str(), on_screen.as_deref()).await;
        let (lead, words) = (sent.session_id.as_str().to_string(), sent.text.clone());
        let record = Arc::clone(&self).mod_message_sent(terminal, sent, aim, ahead).await?;
        // His words to a lead reach its first mate too, so a clash with what he told it comes back to him.
        self.lead_words_told(&lead, &words).await;
        Ok(record)
    }

    async fn edit_session_message(self: Arc<Self>, edit: ipc::EditSessionMessage) -> Result<SessionRecord, Refusal> {
        self.session_message_edited(edit).await
    }

    async fn send_session_note(self: Arc<Self>, note: ipc::SendSessionNote) -> Result<ipc::NoteSent, Refusal> {
        self.note_sent(note).await
    }

    async fn send_session_notes(self: Arc<Self>, notes: ipc::SendSessionNotes) -> Result<ipc::NotesSent, Refusal> {
        self.notes_sent(notes).await
    }

    async fn send_notes_to_features(self: Arc<Self>, sent: ipc::SendNotesToFeatures) -> Result<ipc::NotesRouted, Refusal> {
        self.notes_to_features(sent).await
    }

    async fn answer_session_ask(&self, said: AnswerSessionAsk) -> Result<SessionRecord, Refusal> {
        self.session_ask_answered(said, true).await
    }

    async fn answer_waiting(
        self: Arc<Self>,
        said: ipc::AnswerWaiting,
    ) -> Result<SessionRecord, Refusal> {
        // Reached only by a client's route: an answer from a card anywhere is him in the Job.
        self.visit_kept(said.session_id.as_str()).await;
        Arc::clone(&self).settle_answer(said, super::waiting::Answerer::Him).await
    }

    async fn answer_waiting_parts(
        self: Arc<Self>,
        said: ipc::AnswerWaitingParts,
    ) -> Result<SessionRecord, Refusal> {
        Arc::clone(&self).settle_parts(said).await
    }

    async fn free_slot(self: Arc<Self>, free: ipc::FreeSlot) -> Result<SessionRecord, Refusal> {
        self.slot_freed_for(free).await
    }

    async fn move_in_line(self: Arc<Self>, moved: ipc::MoveInLine) -> Result<SessionRecord, Refusal> {
        let place = match moved.place {
            ipc::LinePlace::Ahead { session_id } => super::line_keeping::Place::Ahead(session_id.as_str().to_string()),
            ipc::LinePlace::Behind { session_id } => super::line_keeping::Place::Behind(session_id.as_str().to_string()),
            ipc::LinePlace::Last => super::line_keeping::Place::Last,
        };
        let id = moved.session_id.as_str();
        self.line_corrected(id, place).await?;
        self.published_hosted(id).await
    }

    async fn list_parked_ideas(self: Arc<Self>) -> Result<ipc::ParkedIdeas, Refusal> {
        self.parked_ideas_wire().await
    }

    async fn remove_parked_idea(self: Arc<Self>, remove: ipc::RemoveParkedIdea) -> Result<ipc::ParkedIdeas, Refusal> {
        self.parked_idea_removed(&remove.id).await
    }

    async fn dismiss_waiting(
        self: Arc<Self>,
        dismiss: ipc::DismissWaiting,
    ) -> Result<SessionRecord, Refusal> {
        self.dismiss_waited(dismiss).await
    }

    async fn answer_items(self: Arc<Self>, answer: ipc::AnswerItems, refused: Vec<Option<ipc::ItemSettled>>) -> ipc::ItemsSettled {
        self.approvals_answered(answer, refused).await
    }

    async fn dismiss_items(self: Arc<Self>, dismiss: ipc::DismissItems, refused: Vec<Option<ipc::ItemSettled>>) -> ipc::ItemsSettled {
        self.approvals_dismissed(dismiss, refused).await
    }

    async fn convert_draft_to_document(
        self: Arc<Self>,
        convert: ipc::ConvertDraftToDocument,
    ) -> Result<ipc::DraftDocument, Refusal> {
        self.draft_made_a_document(convert).await
    }

    async fn send_quiz_round(self: Arc<Self>, caller: Option<api::Caller>, send: ipc::SendQuizRound) -> Result<ipc::QuizRoundSent, Refusal> {
        self.quiz_round_sent(caller, send).await
    }

    async fn answer_quiz_round(self: Arc<Self>, said: ipc::AnswerQuizRound) -> Result<SessionRecord, Refusal> {
        self.quiz_round_answered(said).await
    }

    async fn discuss_quiz_question(self: Arc<Self>, said: ipc::DiscussQuizQuestion) -> Result<SessionRecord, Refusal> {
        self.quiz_question_discussed(said).await
    }

    async fn reopen_waiting(
        self: Arc<Self>,
        reopen: ipc::ReopenWaiting,
    ) -> Result<SessionRecord, Refusal> {
        self.waiting_reopened(reopen).await
    }

    async fn done_waiting(
        self: Arc<Self>,
        done: ipc::DoneWaiting,
    ) -> Result<SessionRecord, Refusal> {
        self.done_waited(done).await
    }

    async fn confirm_waiting(
        self: Arc<Self>,
        confirm: ipc::ConfirmWaiting,
    ) -> Result<SessionRecord, Refusal> {
        self.confirm_waited(confirm).await
    }

    async fn confirm_later(&self, confirm: ipc::ConfirmLater) -> Result<SessionRecord, Refusal> {
        self.later_confirmed(confirm).await
    }

    async fn get_plan_usage(&self) -> Result<ipc::PlanUsage, Refusal> {
        let held = self.hosts().plan_usage();
        if held.windows.is_empty() {
            self.plan_usage_restored().await;
        }
        // Judged now, since time passing moves it and a restored reading was kept without one.
        self.pace_judged();
        Ok(self.hosts().plan_usage())
    }

    async fn get_model_downshift(&self) -> Result<ipc::ModelDownshiftState, Refusal> {
        self.model_downshift_state().await
    }

    async fn get_agent_sign_in(&self) -> Result<ipc::AgentSignIn, Refusal> {
        Ok(self.agent_sign_in().now())
    }

    async fn start_agent_sign_in(self: Arc<Self>) -> Result<ipc::AgentSignIn, Refusal> {
        Ok(self.agent_sign_in_pressed())
    }

    async fn accept_downshift(&self) -> Result<ipc::ModelDownshiftState, Refusal> {
        self.downshift_accepted().await
    }

    async fn restore_downshift(&self) -> Result<ipc::ModelDownshiftState, Refusal> {
        self.downshift_restored().await
    }

    async fn keep_downshift(&self) -> Result<ipc::ModelDownshiftState, Refusal> {
        self.downshift_kept().await
    }

    async fn settle_downshift(&self) -> Result<ipc::ModelDownshiftState, Refusal> {
        self.downshift_settled().await
    }

    async fn tune_session(&self, tuned: TuneSession) -> Result<SessionRecord, Refusal> {
        let id = tuned.session_id.as_str().to_string();
        if let Some(session) = self.terminal_session(&id).await? {
            return self.tune_terminal(&session, tuned).await;
        }
        let (session, mut hosting) = self.session_and_hosting(&id).await?;
        if session.state == store::SessionState::Ended {
            return Err(self.closed(&id));
        }
        hosting.harness = self.harness_checked(tuned.harness)?;
        let model = tuned.model.filter(|model| !model.trim().is_empty());
        let effort = tuned.effort.filter(|effort| !effort.trim().is_empty());
        let (model_changed, effort_changed) = (hosting.model != model, hosting.effort != effort);
        hosting.model = model;
        hosting.effort = effort;
        hosting.mode = mode_text(tuned.mode).to_string();
        {
            let mut store = self.store().lock().await;
            store
                .keep_hosting(&hosting)
                .map_err(|why| self.ledger_fault(why))?;
            // What the person changed is theirs now, and a proposal still being read leaves it be.
            if model_changed {
                self.person_changed(&mut store, &id, ipc::ProposedField::Model);
            }
            if effort_changed {
                self.person_changed(&mut store, &id, ipc::ProposedField::Effort);
            }
        }
        self.restarts_on_what_it_names(&id).await;
        self.published_hosted(&id).await
    }

    async fn run_session_command(&self, run: RunSessionCommand) -> Result<SessionRecord, Refusal> {
        let id = run.session_id.as_str().to_string();
        let Some(session) = self.terminal_session(&id).await? else {
            return Err(self.hosted_refusal(
                SESSION_COMMAND_REFUSED,
                &format!("job {id} is not a terminal job, and only a terminal runs a slash command"),
            ));
        };
        self.run_terminal_command(&session, &run.command).await
    }

    async fn close_session(self: Arc<Self>, closed: CloseSession) -> Result<SessionRecord, Refusal> {
        let (ended, owed) = self.session_ended(closed).await?;
        if let Some((id, hosting)) = owed {
            // The park commits a tree and ends what runs in it: the reply does not wait for it.
            tokio::spawn(async move { self.parked_after_close(&id, hosting).await });
        }
        Ok(ended)
    }

    async fn retry_handoff(self: Arc<Self>, retry: ipc::RetryHandoff) -> Result<SessionRecord, Refusal> {
        self.handoff_retried(retry).await
    }

    async fn move_session(self: Arc<Self>, moved: MoveSession) -> Result<SessionRecord, Refusal> {
        self.moved_session(moved).await
    }

    /// Ends the turn that is running: the process goes, as it does after a quiet spell, and the
    /// next message resumes the session where it stood. The row stays live and the slot is kept.
    async fn stop_session(&self, stopped: StopSession) -> Result<SessionRecord, Refusal> {
        let id = stopped.session_id.as_str().to_string();
        if self.terminal_session(&id).await?.is_some() {
            return Err(self.hosted_refusal(
                SESSION_COMMAND_REFUSED,
                &format!("job {id} runs in a terminal, and only a hosted job's turn is stopped from here"),
            ));
        }
        let (session, _) = self.session_and_hosting(&id).await?;
        if session.state == store::SessionState::Ended {
            return self.published_hosted(&id).await;
        }
        {
            let runtime = self.hosts().of(&id);
            let mut state = runtime.state();
            if let Some(asked) = state.asked.take() {
                self.hosts().asks().withdraw(&asked.call);
            }
            Self::let_go(&mut state);
            state.turn = SessionTurn::Idle;
            state.moving = None;
            state.restart_after_turn = false;
            state.reattached_busy = false;
            state.woken_by.clear();
        }
        self.slot_wait_ended(&id, Some("move")).await;
        // Pause stops the turn through here, so it closes the row too.
        self.turn_closed(&id).await;
        self.calls_let_go(&id).await;
        // He stopped it: the stop this leaves is his, and Fleet says nothing about it.
        if let Some(stop) = &session.last_turn_at {
            let _ = self.store().lock().await.pass_over_stop(&id, stop);
        }
        self.published_hosted(&id).await
    }

    async fn send_now(&self, asked: ipc::SendNow) -> Result<SessionRecord, Refusal> {
        self.sent_now(asked).await
    }

    async fn view_session(&self, asked: ipc::ViewSession) -> Result<SessionRecord, Refusal> {
        self.session_viewed(asked).await
    }

    async fn get_calls(&self) -> Result<ipc::StandingCalls, Refusal> {
        self.calls_read()
    }

    async fn open_call(&self, asked: ipc::OpenStandingCall) -> Result<ipc::StandingCalls, Refusal> {
        Ok(self.call_opened(&asked))
    }

    async fn pause_session(&self, asked: ipc::PauseSession) -> Result<SessionRecord, Refusal> {
        // The first mate's pause waits for the Job's turn to end, and is kept as its own.
        if self.first_mate_asking().is_some() {
            return self.first_mate_paused(asked).await;
        }
        self.session_paused(asked).await
    }

    async fn snooze_session(self: Arc<Self>, asked: ipc::SnoozeSession) -> Result<SessionRecord, Refusal> {
        self.session_snoozed(asked).await
    }

    async fn wait_on_job(self: Arc<Self>, caller: Option<api::Caller>, asked: ipc::WaitOnJob) -> Result<SessionRecord, Refusal> {
        self.job_wait_set(caller, asked).await
    }

    async fn clear_wait(self: Arc<Self>, caller: Option<api::Caller>, asked: ipc::ClearWait) -> Result<SessionRecord, Refusal> {
        self.job_wait_cleared(caller, asked).await
    }

    async fn prioritise_session(&self, asked: ipc::PrioritiseSession) -> Result<SessionRecord, Refusal> {
        self.session_prioritised(asked).await
    }

    async fn set_session_auto_land(self: Arc<Self>, asked: ipc::SetSessionAutoLand) -> Result<SessionRecord, Refusal> {
        self.session_auto_land_set(asked).await
    }

    async fn set_session_project(&self, asked: ipc::SetSessionProject) -> Result<ipc::SessionList, Refusal> {
        self.sessions_project_set(asked).await
    }

    async fn get_session_mcp(&self, id: SessionId) -> Result<ipc::SessionMcp, Refusal> {
        let servers = self.session_mcp(id.as_str()).await?;
        Ok(ipc::SessionMcp { servers: super::mcp_servers::on_wire(servers) })
    }

    async fn get_session_quick(&self, id: SessionId) -> Result<ipc::SessionQuick, Refusal> {
        self.session_quick(id.as_str()).await
    }

    async fn get_job_artifacts(&self, id: SessionId) -> Result<Vec<ipc::JobArtifact>, Refusal> {
        // A Job held from another Mac keeps its artifacts there; they are read from that Mac's Fleet each time, as its thread is.
        if let Some(mac) = self.mac_holding(id.as_str()).await {
            return self.artifacts_from_other_mac(&mac, &id).await;
        }
        // A failure here leaves the mocks as they were; `job_artifacts` says what is wrong with the Job.
        self.old_mocks_styled(id.as_str()).await.ok();
        let mut artifacts = self.job_artifacts(id.as_str()).await?;
        self.render_project_artifact_images(id.as_str(), &mut artifacts).await;
        Ok(artifacts)
    }

    async fn get_artifact(&self, caller: Option<api::Caller>, asked: ipc::GetArtifact) -> Result<ipc::ArtifactRead, Refusal> {
        self.artifact_read_across(caller, asked).await
    }

    async fn get_project_artifacts(&self, project: String) -> Result<Vec<ipc::ProjectArtifact>, Refusal> {
        self.project_artifacts(&project).await
    }

    async fn search_project_artifacts(
        &self, caller: Option<api::Caller>, query: ipc::SearchProjectArtifacts,
    ) -> Result<Vec<ipc::ProjectArtifactHit>, Refusal> {
        self.search_artifacts_in_project(caller, query).await
    }

    async fn get_project_asset(
        &self, caller: Option<api::Caller>, asset: ipc::ProjectAssetPath,
    ) -> Result<(String, Vec<u8>), Refusal> {
        self.project_asset_bytes(caller, asset).await
    }

    async fn share_project_file_set(
        &self, caller: Option<api::Caller>, share: ipc::ShareProjectFileSet,
    ) -> Result<ipc::ProjectArtifactLink, Refusal> {
        self.share_artifact_files(caller, share).await
    }

    async fn organise_project_artifact(
        &self, caller: Option<api::Caller>, command: ipc::OrganiseProjectArtifact,
    ) -> Result<ipc::ProjectArtifactTree, Refusal> {
        self.organise_artifact_in_project(caller, command).await
    }

    async fn archive_artifact(
        self: Arc<Self>,
        caller: Option<api::Caller>,
        by: ipc::ArtifactBy,
        archive: ipc::ArtifactRef,
    ) -> Result<ipc::JobArtifact, Refusal> {
        self.artifact_archived(caller, by, archive).await
    }

    async fn restore_artifact(&self, caller: Option<api::Caller>, restore: ipc::ArtifactRef) -> Result<ipc::JobArtifact, Refusal> {
        self.artifact_restored(caller, restore).await
    }

    async fn save_artifact_edit(self: Arc<Self>, edit: ipc::SaveArtifactEdit) -> Result<ipc::JobArtifact, Refusal> {
        self.artifact_edited(edit).await
    }

    async fn press_page_action(self: Arc<Self>, press: ipc::PressPageAction) -> Result<ipc::PagePress, Refusal> {
        self.page_action_pressed(press).await
    }

    async fn cast_page_vote(self: Arc<Self>, cast: ipc::CastPageVote) -> Result<ipc::VoteCast, Refusal> {
        self.page_vote_cast(cast).await
    }

    async fn add_part(&self, caller: Option<api::Caller>, add: ipc::AddPart) -> Result<SessionRecord, Refusal> {
        self.part_added(caller, add).await
    }

    async fn show_prototype(self: Arc<Self>, caller: Option<api::Caller>, show: ipc::ShowPrototype) -> Result<SessionRecord, Refusal> {
        self.prototype_shown(caller, show).await
    }

    async fn answer_part(self: Arc<Self>, answer: ipc::AnswerPart) -> Result<ipc::JobArtifact, Refusal> {
        self.part_answered(answer).await
    }

    async fn get_artifact_page_source(&self, id: SessionId, artifact: String, revision: Option<u32>) -> Result<String, Refusal> {
        self.artifact_page_source(id.as_str(), &artifact, revision).await
    }

    async fn mark_artifact_seen(&self, mark: ipc::MarkArtifactSeen) -> Result<ipc::ArtifactSeen, Refusal> {
        self.artifact_seen_marked(mark).await
    }

    async fn get_artifact_page(&self, id: SessionId, artifact: String, revision: Option<u32>) -> Result<api::SealedPage, Refusal> {
        if let Some(mac) = self.mac_holding(id.as_str()).await {
            return self.artifact_page_from_other_mac(&mac, &id, &artifact, revision, false).await;
        }
        self.artifact_page(id.as_str(), &artifact, revision).await
    }

    async fn get_prototype_pictures(&self, id: SessionId, artifact: String, part: String, revision: u32) -> Result<ipc::PrototypePictures, Refusal> {
        self.prototype_pictures(id.as_str(), &artifact, &part, revision).await
    }

    async fn get_prototype_picture(&self, id: SessionId, artifact: String, part: String, revision: u32, state: String) -> Result<Vec<u8>, Refusal> {
        self.prototype_picture(id.as_str(), &artifact, &part, revision, &state).await
    }

    async fn act_on_session_mcp(&self, asked: ipc::ActOnSessionMcp) -> Result<ipc::SessionMcpActed, Refusal> {
        let act = super::mcp_servers::McpAct::from(asked.act);
        let acted = self.session_mcp_acted(asked.session_id.as_str(), &asked.server, act).await?;
        Ok(ipc::SessionMcpActed {
            servers: super::mcp_servers::on_wire(acted.servers),
            sign_in: acted.sign_in.map(|sign_in| ipc::McpSignIn { url: sign_in.url, callback_expected: sign_in.callback_expected }),
        })
    }

    async fn get_hosted_artifact_page(&self, id: SessionId, artifact: String, revision: Option<u32>) -> Result<api::SealedPage, Refusal> {
        if let Some(mac) = self.mac_holding(id.as_str()).await {
            return self.artifact_page_from_other_mac(&mac, &id, &artifact, revision, true).await;
        }
        self.hosted_artifact_page(id.as_str(), &artifact, revision).await
    }

    async fn mend_session_tools(self: Arc<Self>, asked: ipc::MendSessionTools) -> Result<SessionRecord, Refusal> {
        self.tools_mended(asked).await
    }

    async fn start_again(self: Arc<Self>, asked: ipc::StartAgain) -> Result<SessionRecord, Refusal> {
        let id = asked.session_id.as_str().to_string();
        self.session_and_hosting(&id).await?;
        self.started_again(&id).await
    }

    async fn resume_session(self: Arc<Self>, asked: ipc::ResumeSession) -> Result<SessionRecord, Refusal> {
        // The first mate lifts only a pause it made.
        if self.first_mate_asking().is_some() {
            return self.first_mate_resumed(asked).await;
        }
        self.session_resumed(asked).await
    }

    async fn set_session_workflow(
        self: Arc<Self>,
        set: ipc::SetSessionWorkflow,
    ) -> Result<SessionRecord, Refusal> {
        self.workflow_set(set).await
    }

    async fn skip_session_step(self: Arc<Self>, skip: ipc::SkipSessionStep) -> Result<SessionRecord, Refusal> {
        self.step_skipped(skip).await
    }

    async fn jump_session_step(self: Arc<Self>, jump: ipc::JumpSessionStep) -> Result<SessionRecord, Refusal> {
        self.step_jumped(jump).await
    }

    async fn change_session_steps(self: Arc<Self>, change: ipc::ChangeSessionSteps) -> Result<ipc::JobCopy, Refusal> {
        self.steps_changed(change).await
    }

    async fn get_affected_jobs(
        self: Arc<Self>,
        workflow_id: ipc::WorkflowId,
        source: String,
        project: Option<String>,
        manifest_id: Option<ipc::ManifestId>,
    ) -> Result<ipc::AffectedJobs, Refusal> {
        let served = self.served_named(manifest_id.as_ref())?;
        self.affected_read(&workflow_id, &source, project.as_deref(), &served).await
    }

    async fn migrate_jobs(self: Arc<Self>, migrate: ipc::MigrateJobs, manifest_id: Option<ipc::ManifestId>) -> Result<ipc::MigratedJobs, Refusal> {
        let served = self.served_named(manifest_id.as_ref())?;
        self.jobs_migrated(migrate, &served).await
    }

    async fn change_job_copy(self: Arc<Self>, change: ipc::ChangeJobCopy) -> Result<ipc::JobCopy, Refusal> {
        self.piece_changed(change).await
    }

    async fn get_for_you(self: Arc<Self>, session_id: Option<SessionId>) -> Result<ipc::ForYou, Refusal> {
        self.for_you_asked(session_id).await
    }

    async fn withdraw_for_you(self: Arc<Self>, withdraw: ipc::WithdrawForYou) -> Result<ipc::ForYou, Refusal> {
        self.for_you_withdrawn(withdraw).await
    }

    async fn order_waiting(self: Arc<Self>, order: ipc::OrderWaiting) -> Result<SessionRecord, Refusal> {
        self.waiting_ordered(order).await
    }

    async fn later_waiting(self: Arc<Self>, later: ipc::LaterWaiting) -> Result<SessionRecord, Refusal> {
        self.waiting_put_off(later).await
    }

    async fn join_talk(self: Arc<Self>, join: ipc::JoinTalk) -> Result<SessionRecord, Refusal> {
        self.talk_joined(join).await
    }

    async fn order_for_you(self: Arc<Self>, order: ipc::OrderForYou) -> Result<ipc::ForYou, Refusal> {
        self.for_you_ordered(order).await
    }

    async fn line_for_you(self: Arc<Self>, line: ipc::LineForYou) -> Result<ipc::ForYou, Refusal> {
        self.for_you_lined(line).await
    }

    async fn add_for_you(self: Arc<Self>, add: ipc::AddForYou) -> Result<ipc::ForYouAdded, Refusal> {
        self.for_you_added(add).await
    }

    async fn get_job_copy(self: Arc<Self>, session_id: Option<SessionId>) -> Result<ipc::JobCopy, Refusal> {
        self.job_copy_asked(session_id).await
    }

    async fn keep_job_workflow(self: Arc<Self>, keep: ipc::KeepJobWorkflow) -> Result<ipc::WorkflowChange, Refusal> {
        self.job_workflow_kept(keep).await
    }

    async fn keep_job_piece(self: Arc<Self>, keep: ipc::KeepJobPiece) -> Result<ipc::JobPieceProposed, Refusal> {
        self.job_piece_kept(keep).await
    }

    async fn begin_session(self: Arc<Self>, begin: ipc::BeginSession) -> Result<SessionRecord, Refusal> {
        self.session_begun(begin).await
    }

    async fn release_session_holds(
        &self,
        release: ipc::ReleaseSessionHolds,
    ) -> Result<ipc::SessionHoldsReleased, Refusal> {
        self.session_holds_released(release).await
    }

    async fn get_session(self: Arc<Self>, id: SessionId) -> Result<SessionThread, Refusal> {
        // A Job held from another Mac is read from that Mac's Fleet each time, as its thread is.
        if let Some(mac) = self.mac_holding(id.as_str()).await {
            return self.session_from_other_mac(&mac, &id, None).await;
        }
        if let Some(session) = self.terminal_session(id.as_str()).await? {
            self.terminal_ask_standing(id.as_str()).await;
            let mut rows = self.terminal_thread(&session).await?;
            // The question its terminal is showing, while Bridge may still answer it.
            rows.extend(self.rows_of(id.as_str()).await?.into_iter().filter(|row| {
                matches!(
                    row,
                    SessionRow::Ask {
                        state: ipc::SessionAskState::Waiting,
                        ..
                    }
                )
            }));
            let record = {
                let store = self.store().lock().await;
                self.ledger_row(&store, &session)?
            };
            return Ok(SessionThread {
                session: record,
                rows,
                older: false,
            });
        }
        let (session, _) = self.session_and_hosting(id.as_str()).await?;
        let record = {
            let store = self.store().lock().await;
            self.ledger_row(&store, &session)?
        };
        let rows = self.rows_of(id.as_str()).await?;
        Ok(SessionThread {
            session: record,
            rows: self.retro_rows_settled(id.as_str(), rows).await,
            older: false,
        })
    }

    async fn get_session_window(self: Arc<Self>, id: SessionId, window: ipc::SessionWindow) -> Result<SessionThread, Refusal> {
        // The window is cut on the Mac that holds the Job, so only it crosses the link.
        if let Some(mac) = self.mac_holding(id.as_str()).await {
            return self.session_from_other_mac(&mac, &id, Some(&window)).await;
        }
        Ok(self.get_session(id).await?.windowed(&window))
    }

    async fn get_job_thread(self: Arc<Self>, read: ipc::JobThreadRead) -> Result<ipc::JobThread, Refusal> {
        // A Job held from another Mac is read from that Mac's Fleet each time; no thread of it is kept here.
        if let Some(mac) = self.mac_holding(read.session_id.as_str()).await {
            let mut thread = self.thread_from_other_mac(&mac, &read).await?;
            self.ready_cards_restamped(&mut thread.items);
            return Ok(thread);
        }
        self.job_thread_served(read).await
    }

    async fn get_session_subagent(
        &self,
        id: SessionId,
        subagent: String,
    ) -> Result<SessionSubagent, Refusal> {
        let home = self.host().home.clone();
        let session = id.as_str().to_string();
        let subagent_id = subagent.clone();
        let threads = self.hosts().terminals().threads();
        let parent = self.parent_window(id.as_str()).await;
        let read = tokio::task::spawn_blocking(move || {
            adapters::terminal_thread::find_subagent(&home, &session, &subagent)
                .map(|file| threads.subagent(&file, &session, &subagent))
        })
        .await
        .map_err(|why| self.hosted_fault(ATTACHMENT_REFUSED, &why.to_string()))?;
        match read {
            Some(Ok(thread)) if thread.finished => {
                // Settled where it was read, so the ledger moves it under All without a timer.
                let _ = self
                    .report_session(ipc::SessionReport {
                        harness: String::from(adapters::HOSTED_HARNESS),
                        session_id: id.clone(),
                        fact: ipc::SessionFact::Settled {
                            attachment: ipc::AttachmentNamed {
                                kind: String::from("subagent"),
                                target: subagent_id,
                            },
                            state: ipc::AttachmentState::Spent,
                        },
                    })
                    .await;
                Ok(subagent_read(thread, parent))
            }
            Some(Ok(thread)) => Ok(subagent_read(thread, parent)),
            Some(Err(why)) => Err(self.hosted_fault(ATTACHMENT_REFUSED, &why.to_string())),
            None => {
                Err(self.hosted_refusal(ATTACHMENT_REFUSED, "that job has no such subagent"))
            }
        }
    }

    async fn get_repository_file(&self, id: SessionId, path: String) -> Result<ipc::RepositoryFile, Refusal> {
        self.repository_file_served(id, path).await
    }

    async fn read_file(
        &self,
        manifest_id: Option<ipc::ManifestId>,
        session_id: Option<SessionId>,
        path: String,
    ) -> Result<ipc::FileRead, Refusal> {
        self.file_read(manifest_id, session_id, path).await
    }

    async fn save_file(self: Arc<Self>, save: ipc::SaveFile) -> Result<ipc::FileSaved, Refusal> {
        self.file_saved(save).await
    }

    async fn start_job_with_edit(self: Arc<Self>, start: ipc::StartJobWithEdit) -> Result<ipc::JobWithEdit, Refusal> {
        self.job_started_with_edit(start).await
    }

    async fn get_session_branch_patch(&self, id: SessionId) -> Result<ipc::SessionBranchPatch, Refusal> {
        self.branch_patch_served(id).await
    }

    async fn get_session_file(&self, id: SessionId, file: String) -> Result<StoredFile, Refusal> {
        self.session_and_hosting(id.as_str()).await?;
        let sent = self
            .rows_of(id.as_str())
            .await?
            .into_iter()
            .find_map(|row| match row {
                SessionRow::Message { files, .. } | SessionRow::Sent { files, .. } => {
                    files.into_iter().find(|candidate| candidate.id == file)
                }
                _ => None,
            })
            .ok_or_else(|| {
                self.hosted_refusal(ATTACHMENT_REFUSED, "nothing was sent under that id")
            })?;
        self.stored_file(&self.uploads_of(id.as_str()), &file, sent.media_type)
    }

    async fn take_held_messages(&self, ask: ipc::TakeHeld) -> Result<ipc::MessagesHeld, Refusal> {
        self.held_for(ask).await
    }

    async fn ask_from_terminal(
        &self,
        ask: ipc::TerminalAsk,
    ) -> Result<ipc::TerminalAsked, Refusal> {
        match ask {
            ipc::TerminalAsk::Asks { session_id, input, tool } => {
                let asking = ipc::AskingToRun {
                    tool_name: tool.unwrap_or_else(|| String::from(ipc::ASKS_A_QUESTION)),
                    input,
                    tool_use_id: None,
                };
                self.terminal_question(&session_id, asking).await
            }
            ipc::TerminalAsk::Wait { session_id, call } => {
                self.terminal_question_wait(&session_id, &call).await
            }
            ipc::TerminalAsk::Settled {
                session_id,
                answered,
            } => self.terminal_question_settled(&session_id, answered).await,
        }
    }

    async fn gate_session_call(self: Arc<Self>, gate: SessionGate) -> Result<GateAnswer, Refusal> {
        Ok(self.gated(gate).await)
    }
}
