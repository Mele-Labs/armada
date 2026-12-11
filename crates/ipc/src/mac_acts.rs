//! An act on a Job another of his Macs holds, and what waits while that Mac cannot be reached.
//! `docs/practices/protocol/his-other-macs-fleets-half.md`, *Acting across Macs*.
//!
//! **Each act wraps the body its own route already takes**, so the Mac that holds the Job runs it with the
//! code that runs it for the person at home.

use serde::{Deserialize, Serialize};

use crate::{
    AnswerDocument, AnswerSessionAsk, AnswerSketch, AnswerWaiting, AnswerWaitingParts, ApprovePlan, DispatchJob, SendPlanChanges,
    SendNow, SendSessionMessageBody, SessionId, StartSession, StopSession,
};

/// One act on a Job. Adjacently tagged, since `DispatchJob` has a `kind` of its own that an internal tag would clash with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "body", rename_all = "snake_case")]
pub enum JobAct {
    Message(SendSessionMessageBody),
    AskAnswer(AnswerSessionAsk),
    WaitingAnswer(AnswerWaiting),
    WaitingAnswerParts(AnswerWaitingParts),
    PlanApprove(ApprovePlan),
    PlanChanges(SendPlanChanges),
    SketchAnswer(AnswerSketch),
    DocumentAnswer(AnswerDocument),
    Stop(StopSession),
    /// His Send now on a message queued behind the running turn. Since 5 Dec 2026.
    SendNow(SendNow),
    /// The pull request `repository` `number`, which Job `session_id` owns.
    Merge { session_id: SessionId, repository: String, number: u64 },
    Start(StartSession),
    Dispatch(DispatchJob),
    /// A Job's `SendMessage` to a Job the receiving Mac holds.
    JobMessage(JobMessage),
    /// Move Job `session_id` to the Mac that sent this, once its turn ends.
    Move { session_id: SessionId },
    /// A Job the sending Mac is moving here, its turn ended and its branch pushed. Answered at once; the
    /// receiving Mac says how it went with a `move_settled` once it has the conversation.
    Arrive(ArrivingJob),
    /// The Mac a Job moved to took it, or refused it with why, so the Mac it left ends it or resumes it.
    MoveSettled(MoveSettled),
    /// He read the answer to a question of his in the Job. Since 17 Nov 2026.
    AnswerRead(crate::MarkAnswerRead),
    /// His notes on a page of the Job, as one turn. Since 18 Nov 2026.
    Notes(crate::SendSessionNotes),
    /// His press of a page's action. Since 18 Nov 2026.
    ArtifactPress(crate::PressPageAction),
    /// His vote on a page. Since 18 Nov 2026.
    ArtifactVote(crate::CastPageVote),
    /// He opened a revision of an artifact. Since 18 Nov 2026.
    ArtifactSeen(crate::MarkArtifactSeen),
    /// He folded an artifact away. `session_id` is always present on a send. Since 18 Nov 2026.
    ArtifactArchive(crate::ArtifactRef),
    /// He brought an archived artifact back. Since 18 Nov 2026.
    ArtifactRestore(crate::ArtifactRef),
    /// His answer to one asking part of an artifact. Since 18 Nov 2026.
    ArtifactPartAnswer(crate::AnswerPart),
    /// His End job. Since 20 Nov 2026.
    Close(crate::CloseSession),
    /// His answer on a Ready to try card, sent only where the sending Mac's running build holds the card's branch at
    /// its tip. Since 24 Nov 2026.
    ReadyAnswer(crate::AnswerReadyToTry),
    /// His answer on a Ready to try card, sent where the sending Mac could not read the card from this one and its
    /// running build does not hold the card's branch at its tip. **The Mac that holds the Job runs it only for a card
    /// tried in the Job's slot**, which has no build to hold. Since 30 Nov 2026.
    ReadyAnswerUnread(crate::AnswerReadyToTry),
    /// His comment or reply in a page's margin, sent or held. Since 26 Nov 2026.
    MarginComment(crate::CommentMargin),
    /// His Send held on a page's margin. Since 26 Nov 2026.
    MarginSendHeld(crate::SendHeldMargin),
    /// His Make this change, Accept, Reject or Settle on a margin thread. Since 26 Nov 2026.
    MarginAct(crate::ActOnMargin),
    /// A bug report or a note of his made on the sending Mac, for the first mate of a shared project this Mac holds.
    /// Answered with a [`NoteTaken`]. Since 3 Dec 2026.
    HoldNote(NoteFromMac),
    /// What the first mate on the sending Mac did with a note this Mac sent it, or that it stopped waiting there.
    /// Since 3 Dec 2026.
    NoteBack(NoteBack),
    /// His Pause. Since 5 Dec 2026.
    Pause(crate::PauseSession),
    /// His Resume. Since 5 Dec 2026.
    Resume(crate::ResumeSession),
    /// His Snooze, or his Wake now, which has no `until`. Since 5 Dec 2026.
    Snooze(crate::SnoozeSession),
    /// His Remove on one thing the Job waits on him for. Since 11 Dec 2026.
    WaitingDismiss(crate::DismissWaiting),
    /// His Dismiss on finding `finding` of the review card Job `session_id` holds on pull request `repository`
    /// `number`, which crosses as `DismissCheckFinding` does beside the Job's id. Since 11 Dec 2026.
    FindingDismiss { session_id: SessionId, repository: String, number: u64, finding: String },
}

/// A note crossing to the Mac whose first mate it waits on: what that first mate is told of it, and when it was made.
/// `id` is the note's own on the Mac it was made on, so the outcome crossing back names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteFromMac {
    pub id: String,
    pub kind: crate::NoteKind,
    /// The shared project, which the receiving Mac holds.
    pub project: String,
    pub title: String,
    pub words: String,
    /// The Job that reported a bug, on the sending Mac, and its title. Empty for a note he left himself.
    #[serde(default)]
    pub session_id: String,
    #[serde(default)]
    pub job_title: String,
    /// When it was made, RFC 3339: its hold runs from here on both Macs.
    pub held_at: String,
}

/// Whether the receiving Mac's first mate took a [`NoteFromMac`]. **Not taken where no first mate runs there, or its hold
/// has passed**, and the sending Mac takes the direct way at once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteTaken {
    pub taken: bool,
}

/// A note's end on the Mac whose first mate held it: settled, or `lapsed_at` when it stopped waiting there unsettled.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteBack {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settled: Option<crate::NoteSettled>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lapsed_at: Option<String>,
}

/// How a move ended on the Mac the Job went to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveSettled {
    pub session_id: SessionId,
    /// Why that Mac would not take it. Absent where it holds the Job now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
}

/// What a Job moving between Macs takes with it: its row, the branch its work is on, and the length and hash of
/// its conversation, which the receiving Mac reads in pieces from the sending one before it resumes the Job.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArrivingJob {
    /// The row as the sending Mac had it. Its `id` is kept, so the Job has the same id on both Macs.
    pub record: crate::SessionRecord,
    /// Pushed to `origin` before this was sent. Absent for a Job that never held a slot, which is given a
    /// fresh branch where it lands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    pub conversation: CarriedConversation,
}

/// A Job's conversation file, as the Mac sending it has it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarriedConversation {
    pub bytes: u64,
    /// SHA-256 of the whole file, lowercase hex.
    pub sha256: String,
}

/// `move_job_to_mac`: move a hosted Job to another of his Macs. Its turn finishes, its branch is pushed, and the
/// other Mac resumes the same conversation in a fresh slot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveJobToMac {
    pub session_id: SessionId,
    /// The Mac to move it to, for a Job this Mac holds. Absent for a Job held from another Mac, which comes here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mac: Option<String>,
}

/// A message from Job `from` on the sending Mac to Job `to` on the Mac that holds it, written into `to`'s thread
/// in `from`'s voice, with the sending Mac named.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobMessage {
    pub from: SessionId,
    /// `from`'s title, as the receiving thread names it.
    pub title: String,
    pub to: SessionId,
    pub text: String,
}

impl JobAct {
    /// The Job the act is on. A start or a dispatch is on none.
    pub fn session_id(&self) -> Option<&SessionId> {
        match self {
            JobAct::Message(one) => Some(&one.message.session_id),
            JobAct::AskAnswer(one) => Some(&one.session_id),
            JobAct::WaitingAnswer(one) => Some(&one.session_id),
            JobAct::WaitingAnswerParts(one) => Some(&one.session_id),
            JobAct::PlanApprove(one) => Some(&one.session_id),
            JobAct::PlanChanges(one) => Some(&one.session_id),
            JobAct::SketchAnswer(one) => Some(&one.session_id),
            JobAct::DocumentAnswer(one) => Some(&one.session_id),
            JobAct::Stop(one) => Some(&one.session_id),
            JobAct::SendNow(one) => Some(&one.session_id),
            JobAct::Close(one) => Some(&one.session_id),
            JobAct::Pause(one) => Some(&one.session_id),
            JobAct::Resume(one) => Some(&one.session_id),
            JobAct::Snooze(one) => Some(&one.session_id),
            JobAct::WaitingDismiss(one) => Some(&one.session_id),
            JobAct::FindingDismiss { session_id, .. } => Some(session_id),
            JobAct::Merge { session_id, .. } => Some(session_id),
            JobAct::JobMessage(one) => Some(&one.to),
            JobAct::Move { session_id } => Some(session_id),
            JobAct::MoveSettled(one) => Some(&one.session_id),
            JobAct::AnswerRead(one) => Some(&one.session_id),
            JobAct::Notes(one) => Some(&one.session_id),
            JobAct::ArtifactPress(one) => Some(&one.session_id),
            JobAct::ArtifactVote(one) => Some(&one.session_id),
            JobAct::ArtifactSeen(one) => Some(&one.session_id),
            JobAct::ArtifactPartAnswer(one) => Some(&one.session_id),
            JobAct::ReadyAnswer(one) | JobAct::ReadyAnswerUnread(one) => Some(&one.session_id),
            JobAct::MarginComment(one) => Some(&one.session_id),
            JobAct::MarginSendHeld(one) => Some(&one.session_id),
            JobAct::MarginAct(one) => Some(&one.session_id),
            JobAct::ArtifactArchive(one) | JobAct::ArtifactRestore(one) => one.session_id.as_ref(),
            JobAct::Start(_) | JobAct::Dispatch(_) | JobAct::Arrive(_) | JobAct::HoldNote(_) | JobAct::NoteBack(_) => None,
        }
    }

    /// The project a start, a dispatch or an arriving Job names.
    pub fn starts_in(&self) -> Option<&str> {
        match self {
            JobAct::Start(one) => one.project.as_deref(),
            JobAct::Dispatch(one) => one.start.project.as_deref(),
            JobAct::Arrive(one) => one.record.hosted.as_ref().and_then(|hosted| hosted.project.as_deref()),
            _ => None,
        }
    }

    /// The act's name on the wire, as its `kind` spells it.
    pub fn name(&self) -> &'static str {
        match self {
            JobAct::Message(_) => "message",
            JobAct::AskAnswer(_) => "ask_answer",
            JobAct::WaitingAnswer(_) => "waiting_answer",
            JobAct::WaitingAnswerParts(_) => "waiting_answer_parts",
            JobAct::PlanApprove(_) => "plan_approve",
            JobAct::PlanChanges(_) => "plan_changes",
            JobAct::SketchAnswer(_) => "sketch_answer",
            JobAct::DocumentAnswer(_) => "document_answer",
            JobAct::Stop(_) => "stop",
            JobAct::SendNow(_) => "send_now",
            JobAct::Close(_) => "close",
            JobAct::Merge { .. } => "merge",
            JobAct::Start(_) => "start",
            JobAct::Dispatch(_) => "dispatch",
            JobAct::JobMessage(_) => "job_message",
            JobAct::Move { .. } => "move",
            JobAct::Arrive(_) => "arrive",
            JobAct::MoveSettled(_) => "move_settled",
            JobAct::AnswerRead(_) => "answer_read",
            JobAct::Notes(_) => "notes",
            JobAct::ArtifactPress(_) => "artifact_press",
            JobAct::ArtifactVote(_) => "artifact_vote",
            JobAct::ArtifactSeen(_) => "artifact_seen",
            JobAct::ArtifactArchive(_) => "artifact_archive",
            JobAct::ArtifactRestore(_) => "artifact_restore",
            JobAct::ArtifactPartAnswer(_) => "artifact_part_answer",
            JobAct::ReadyAnswer(_) => "ready_answer",
            JobAct::ReadyAnswerUnread(_) => "ready_answer_unread",
            JobAct::MarginComment(_) => "margin_comment",
            JobAct::MarginSendHeld(_) => "margin_send_held",
            JobAct::MarginAct(_) => "margin_act",
            JobAct::HoldNote(_) => "hold_note",
            JobAct::NoteBack(_) => "note_back",
            JobAct::Pause(_) => "pause",
            JobAct::Resume(_) => "resume",
            JobAct::Snooze(_) => "snooze",
            JobAct::WaitingDismiss(_) => "waiting_dismiss",
            JobAct::FindingDismiss { .. } => "finding_dismiss",
        }
    }
}

/// `POST /other_mac/act` on the Mac that holds the Job: what crosses the link. **`id` is the sender's, made once
/// for the send**, so a retry after a dropped link is answered with the first answer and not run again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacAct {
    pub id: String,
    pub act: JobAct,
    /// When the person made it, in the sending Mac's milliseconds since the epoch.
    pub at: i64,
}

/// An act kept on the sending Mac while the Mac that holds its Job cannot be reached, oldest first. Answered
/// as the `202` body of the act, and listed by `list_queued`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queued {
    pub id: String,
    /// The Mac it waits for.
    pub mac: String,
    pub act: JobAct,
    /// When the person made it, in this Mac's milliseconds since the epoch.
    pub since: i64,
    /// What that Mac said when it refused the act on its turn: the act stays, and is no longer sent, until he takes it back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
}

/// `GET /queued` and `queued.changed`: every act waiting, for every Mac, oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedList {
    pub queued: Vec<Queued>,
}

/// `POST /queued/take_back`: the act kept under `id`, taken back before it is sent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakeBack {
    pub id: String,
}

/// `POST /sessions/start`: a start, which says on which of his Macs where `mac` is present. **Absent is this
/// Mac**, so every body sent before this field is read as it was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartOn {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mac: Option<String>,
    #[serde(flatten)]
    pub start: StartSession,
}

/// `POST /sessions/dispatch`: a dispatch, with `mac` as [`StartOn`]'s.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DispatchOn {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mac: Option<String>,
    #[serde(flatten)]
    pub job: DispatchJob,
}
