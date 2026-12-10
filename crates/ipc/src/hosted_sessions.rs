//! A session Bridge hosts: the commands that drive one, the thread it keeps and
//! the gate its first write goes through. Since 23.49.
//! `docs/concepts/session.md`, *A session Fleet hosts*.
//!
//! **The ledger's own row, and one thing more.** A hosted session is a
//! [`SessionRecord`](crate::SessionRecord) with `origin: bridge` and a
//! [`HostedFacts`] on it, so `list_sessions` and `session.changed` carry it
//! without a second row. Its thread is not on the row: rows are many and arrive
//! one at a time, so they are `get_session`'s answer and the `session.row`
//! event.

use serde::{Deserialize, Serialize};

use crate::call::{CallAnswer, CallInFlight, QuestionAnswer};
use crate::ids::{Instant, ManifestId};
use crate::job_thread::ThreadItem;
use crate::mods::ModAim;
use crate::sessions::{SessionId, SessionRecord};

/// The permission mode a hosted session runs in, as a terminal's are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionMode {
    /// Every call the person's own settings do not cover is put to them.
    Ask,
    /// **The default.** Everything runs except what is destructive, pushes code
    /// to a shared space or writes off this machine, which is put to the person.
    #[default]
    Auto,
    AcceptEdits,
    Plan,
}

/// Start a session in one repository. It holds no slot and no branch until the
/// agent's first write.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartSession {
    pub manifest_id: ManifestId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The agent CLI the Job runs on, by a name [`ModelChoices::runs_on`](crate::ModelChoices::runs_on)
    /// gives. Absent is the machine's own, `harness.agent`. Refused where it names none, or
    /// one this machine has not installed. Since 5 Dec 2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harness: Option<String>,
    /// Absent is the machine's own default, as Dispatch's `Auto`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// Absent is [`SessionMode::Auto`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<SessionMode>,
    /// Start as a copy of a session's conversation. Since 23.69.
    ///
    /// The new session has its own id, ledger and slot, and holds none of the
    /// old one's. Refused where that session is unknown, or live and `at` is
    /// absent. `manifest_id` is read as for any start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fork: Option<ForkFrom>,
    /// Start in a served repository that has no `armada.yml` yet, so the
    /// session can write one. The session runs in `root`, carries no
    /// Manifest, and `manifest_id` is not read. A `root` that has a Manifest
    /// by now starts as a plain start on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    /// The words the person dispatched with. Since 23.91.
    ///
    /// **Present, Fleet reads them once, with the proposer's model**, and fills in what the
    /// person left unset: the title, the workflow, the model and the effort. The call is not
    /// waited on here: the Session exists at once, carries `proposal.reading` while the call is
    /// out, and starts its process on the answer. A first message sent meanwhile is held until
    /// then. Whatever this start sets itself stands over the answer. Not read with `fork` or `root`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<String>,
    /// A Session this one waits on, and when it starts. **Present, `request` is the Session's brief
    /// and nothing is sent**: it holds the brief, no slot and no process until the condition is met,
    /// and then starts on the other Session's handoff followed by the brief. The Session waited on
    /// is told. Not read with `fork` or `root`. `docs/concepts/session.md`, *A Session that
    /// waits on another*.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<crate::session_waits::StartAfter>,
    /// Start on the start card: no agent runs and a message sent is kept, until `begin_session`.
    /// Not read with `fork`, `root` or `after`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub held: bool,
    /// Rows of his projects, or loose, this Job starts with. **Each written task is held by the
    /// Job** (`projects.changed`) and shows it; a linked issue row keeps no state and is only named,
    /// so the brief can carry it. A row of any repository is held. Refused 404 for a row that is
    /// not there, before anything is made. Not read with `fork` or `root`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub project_rows: Vec<crate::ProjectRowRef>,
    /// Start the Job on your words: it may call what only a Job on your words may, such as
    /// `tell_session` and the acts on a Studio, under the machine's action authority. **Bridge is
    /// the only setter.** A start that arrives through the agent door reads this as false whatever
    /// it carries, so no agent can give it to a Job. Absent is false.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_your_words: Option<bool>,
    /// The project of his the Job is for, by id: `list_projects` names them. **The Job keeps it** and
    /// serves it as `hosted.project`, until `set_session_project` moves it. Refused 404 `fleet.no_such_project` where he has none by that id, and
    /// 422 `fleet.project_not_member` where the Job's repository is not one of its members. Not read
    /// with `fork` or `root`. **Absent or blank, Fleet puts the Job in the one project of his that holds its
    /// repository**, and in none where none does or more than one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// The workflow the Job follows, **the person's pick, standing over `request`'s reading**: the
    /// proposer's answer does not change it. An id the repository holds starts the Job on that
    /// workflow; **blank starts it on none, a custom Job**, and the proposer fills none in either, as
    /// `ChangeWaiting.workflow` takes an empty id. Absent is as before: the proposer fills it in from
    /// `request`. Not read with `fork` or `root`. Refused as
    /// `set_session_workflow` refuses, before anything is made: 422 `fleet.session_workflow_not_held`
    /// where the repository holds no such workflow, and `fleet.session_workflows_off` where it is
    /// switched off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
}

/// The session a new one is forked from. Since 23.69.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForkFrom {
    pub session_id: SessionId,
    /// The row of the old session's thread the copy ends at, **included**. Since 23.79.
    ///
    /// Present, the old session may be live and goes on untouched; absent, the
    /// whole conversation is copied and only an ended or dead one is. Refused
    /// 422 where no message of that thread has that id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
}

/// What a message tags with `@`, so the agent knows what is meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TagKind {
    Session,
    PullRequest,
    Branch,
    /// A tracker issue. `id` is its number as a string.
    Issue,
    /// A reported bug (`report_bug`) the Job is started on. `id` is the report's id, `title` its title.
    Report,
    /// One of the Job's terminals. `id` is `t2`, `title` its name.
    Terminal,
    /// One of Armada's own tools the person asks the agent to use. `id` is a key of
    /// `crates/core-model/domain/ask_tools.toml`, `title` its name. Fleet says which tool to
    /// call; an `id` it does not know adds nothing to the line.
    Tool,
    /// One of the Job's saved API Client requests, or a request the person asks for. Saved: `id` is
    /// `<collection id>/<request id>` (a request id is unique only within its collection), `title` its
    /// name. New: `id` is `new`, which has no slash and so is never a saved one, `title` `New request`.
    /// An `id` with a slash that leaves either half empty adds nothing to the line.
    Request,
    /// A feature of a project's catalog. `id` is `<project id>/<slug>`, as `get_feature_brief` takes the two,
    /// `title` its title. An `id` with a slash that leaves either half empty adds nothing to the line.
    Feature,
    /// A component or a pattern of the design catalogue (`get_design_catalogue`). `id` is `component/<name>` or
    /// `pattern/<name>`, `title` its name, and `url` a component's `file` from the repository's root. An `id` that is
    /// neither, or leaves the name empty, adds nothing to the line.
    Design,
    /// A sketch, draft or page of a Job in the messaged Job's project. `id` is `<job id>/<artifact id>`, split at the
    /// first slash since a page's id is a path, `title` its title. Fleet reads its kind and its Job's title. An `id`
    /// with no slash, or either half empty, adds nothing to the line.
    Artifact,
}

/// Something a message names: another session, a pull request, an issue, a reported bug, a
/// terminal, a branch or one of Armada's tools. **Fleet writes the line that tells the agent**;
/// the person's words are kept as typed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionTag {
    pub kind: TagKind,
    /// A session's id, a pull request's or an issue's number, or a branch's name.
    pub id: String,
    pub title: String,
    /// The forge's address for an issue or a pull request, or a design component's file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// A picture or a file sent with a message. `data` is base64.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionUpload {
    pub name: String,
    /// `image/png`, `text/plain`, and so on. A `image/*` type reaches the
    /// session as a picture; anything else as a path it reads.
    pub media_type: String,
    pub data: String,
}

/// What an answer to a card, a page part, a document or a question carries beside its words: the
/// pictures and files he attached, and what he tagged. They reach the Job as a message's do
/// (`SendSessionMessage`), and the answer's row on the thread keeps them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerExtras {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<SessionUpload>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mentions: Vec<SessionTag>,
}

impl AnswerExtras {
    /// Nothing attached and nothing tagged.
    pub fn is_empty(&self) -> bool {
        self.attachments.is_empty() && self.mentions.is_empty()
    }
}

/// `send_session_message`. It takes a turn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendSessionMessage {
    pub session_id: SessionId,
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<SessionUpload>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mentions: Vec<SessionTag>,
    /// The sketches the composer sent with the words, each also sent as a picture in `attachments`.
    /// Fleet keeps them on the person's message row, so the chip outlives the window that drew it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sketches: Vec<SentSketch>,
}

/// `send_session_message`'s body: the message, and what he picked in an empty Mod Job. The aim
/// rides beside the message, not in it, so a message built anywhere else needs no word of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendSessionMessageBody {
    #[serde(flatten)]
    pub message: SendSessionMessage,
    /// The kind of mod he is aiming for, `source` for a change to Armada's code. Read with his first message only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aim: Option<ModAim>,
    /// The item of the Job's waiting list on his screen as he sent, by its id. Fleet puts one line naming it ahead of
    /// the words the agent reads, and the thread keeps his words alone. An id not on the list now adds nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_screen: Option<String>,
}

/// `edit_session_message`: new words for a message the person sent. **Only his own**, in a Job Fleet hosts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditSessionMessage {
    pub session_id: SessionId,
    /// [`SessionRow::Message`]'s `id`, of a row whose `from` is the person.
    pub row_id: String,
    pub text: String,
}

/// `answer_session_ask`: one of the ask's own offers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerSessionAsk {
    pub session_id: SessionId,
    /// [`CallInFlight::call`] of the ask the row carries.
    pub call: String,
    pub answer: CallAnswer,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// One entry per question, for an ask that carries some. Since 23.71.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<QuestionAnswer>,
    /// The folder an "always" or a session answer is for: [`CallInFlight::reaches`](crate::CallInFlight::reaches) or a
    /// folder above it. Read for those three answers, and one without it is refused; a "like this"
    /// answer may carry one to narrow its kind to that folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// The width a "like this" answer allows: the card's own [`CallInFlight::kind`](crate::CallInFlight::kind), or the
    /// same with no script. Read for that answer only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<crate::CallKind>,
}

/// `tune_session`: what the next turn runs on. An absent model or effort is the
/// machine's own, as Dispatch's `Auto`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TuneSession {
    pub session_id: SessionId,
    /// The agent CLI the Job runs on from its next turn, as [`StartSession::harness`]. **A
    /// different one switches the Job**: its process ends and the next turn starts fresh on
    /// this one, told what the Job has done so far. Since 5 Dec 2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harness: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    pub mode: SessionMode,
}

/// `set_session_workflow`: a person picked the Session's workflow in a panel, or cleared it. Since 23.91.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetSessionWorkflow {
    pub session_id: SessionId,
    /// A workflow id the Session's repository holds. Absent clears it: a custom Session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
}

/// `skip_session_step`: a person skipped a step of the Session's workflow, or undid the skip.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkipSessionStep {
    pub session_id: SessionId,
    /// The step's index, from zero as `SessionRecord::workflow_step`.
    pub step: u32,
    /// `false` undoes the skip.
    pub skipped: bool,
}

/// `jump_session_step`: a person moved a Session straight to a step to come, skipping the steps between.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JumpSessionStep {
    pub session_id: SessionId,
    /// The step's index, from zero as `SessionRecord::workflow_step`.
    pub step: u32,
}

/// `begin_session`: Start pressed on the start card. Answers the `SessionRecord`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeginSession {
    pub session_id: SessionId,
    /// How the work lands. Required where `hosted.start.asks_delivery` holds; read nowhere else.
    /// While the proposer is reading the start is queued (`start.queued`) and it may be absent: the
    /// Job starts when the reading ends, with the reading's landing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery: Option<crate::session_delivery::DeliveryChoice>,
    /// The first message as he left it on the card. Present, it replaces the held first turn's
    /// words, what the agent reads and what the thread keeps, and its files stay with it. Absent,
    /// the first turn goes as it was held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// `run_session_command`: a slash command, written whole (`/update-armada`, `/model opus`), that a
/// terminal session's mod runs as typed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunSessionCommand {
    pub session_id: SessionId,
    pub command: String,
}

/// `close_session`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloseSession {
    pub session_id: SessionId,
}

/// `move_session`: end a Session and continue its conversation in another served repository.
/// `docs/concepts/session.md`, *A moved session*.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveSession {
    pub session_id: SessionId,
    /// The repository the conversation continues in. Refused 404 where none is served by it, and
    /// 409 where it is the Session's own.
    pub manifest_id: ManifestId,
}

/// `stop_session`: end the turn that is running. Since 23.84.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StopSession {
    pub session_id: SessionId,
}

/// `send_now`: cut the running turn off so his messages queued behind it go as the next turn. Since 5 Dec 2026.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendNow {
    pub session_id: SessionId,
}

/// `retry_handoff`: run again the hand off that failed on this Job. The person's press is the consent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetryHandoff {
    pub session_id: SessionId,
}

/// `pause_session`: end the turn, park the slot's work on the branch and give the slot back.
/// Since 23.92.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PauseSession {
    pub session_id: SessionId,
}

/// `snooze_session`: pause a Job and keep it quiet until `until`, or wake it now with none. What it
/// raised stays on it with no push or card, and the wake resumes it if the snooze paused it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnoozeSession {
    pub session_id: SessionId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<Instant>,
}

/// `prioritise_session`: make this Job the person's one priority, or clear the mark from the Job
/// that holds it. A loaded machine runs the prioritised Job's builds while others wait.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrioritiseSession {
    pub session_id: SessionId,
}

/// `join_talk`: the talk a project's first mate's next replies join, said before it answers a message from his box.
/// `item` is an item id of its own waiting list; absent or blank is the plain conversation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoinTalk {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
}

/// `fleet.talk_item_unknown`: a talk named by an item that is not on the first mate's waiting list now.
pub const TALK_ITEM_UNKNOWN: &str = "fleet.talk_item_unknown";

/// `set_session_auto_land`: turn Auto land on or off for a Session. On, Fleet enables auto-merge on
/// each open pull request the Session holds and on each that attaches later; off, it disables it
/// on the open ones, after answering. A pull request the forge refuses is a notice to the Job.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetSessionAutoLand {
    pub id: SessionId,
    pub on: bool,
}

/// `set_session_project`: move each Job into a project of his, or out to none, whether it is live or ended.
/// `docs/practices/protocol/projects.md`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetSessionProject {
    /// The Jobs to move, each a Job this Fleet hosts that has a repository. Refused 422 where there are none.
    pub session_ids: Vec<SessionId>,
    /// The project of his they go into, by id: `list_projects` names them. `null` or absent takes them out of any
    /// project. A repository of theirs that the project does not hold becomes a whole member of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
}

/// `start_again`: send again the turns a Job's process would not start for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartAgain {
    pub session_id: SessionId,
}

/// `mend_session_tools`: restart a hosted Job's process with Fleet's copy of the mod, filled first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MendSessionTools {
    pub session_id: SessionId,
}

/// `resume_session`: take a slot again at the branch tip. Since 23.92.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResumeSession {
    pub session_id: SessionId,
}

/// `release_session_holds`: the person gives back everything a Session holds on the ledger, or
/// hands it to another live Session of the same repository. `docs/concepts/session.md`,
/// *Releasing what a Session holds*.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseSessionHolds {
    pub session_id: SessionId,
    /// Absent gives every row back. Present, each row is written standing for this Session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_session_id: Option<SessionId>,
    /// The rows to act on, each the Session holds standing. Absent is every one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<Vec<ChosenHold>>,
}

/// One ledger row the person ticked, as the ledger keys it within the Session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChosenHold {
    /// `slot`, `branch` or `pr`.
    pub kind: String,
    pub target: String,
}

/// What `release_session_holds` moved, and what stayed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionHoldsReleased {
    /// The Session that was handed them. Absent where they were given back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_session_id: Option<SessionId>,
    /// Each row given back, or handed over.
    pub moved: Vec<HoldMoved>,
    /// Each row that stays the Session's, with why.
    pub kept: Vec<HoldKept>,
}

/// One ledger row `release_session_holds` moved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldMoved {
    /// `slot`, `branch` or `pr`.
    pub kind: String,
    pub target: String,
    /// For a slot given back: the branch its work is on, and what was committed to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub released: Option<crate::SlotReleased>,
}

/// One ledger row `release_session_holds` left where it was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldKept {
    pub kind: String,
    pub target: String,
    /// Why, in a sentence.
    pub why: String,
}

/// A turn running, or none. **A message from another session starts one**, so
/// `working` can have no author on the person's side.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SessionTurn {
    Idle,
    Working {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        woken_by: Option<SessionVoiceNamed>,
    },
}

/// A session named as a person reads it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionVoiceNamed {
    pub id: String,
    pub title: String,
}

/// What a hosted session carries beyond a terminal's row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostedFacts {
    pub turn: SessionTurn,
    /// What the agent is held on, while it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<CallInFlight>,
    /// The agent CLI the Job was given, by its name in `runs_on`; absent is the machine's own.
    /// **A tune sends it back as it is** unless the person picked another. Since 5 Dec 2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harness: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The model the CLI resolved for the running process, as its `init` line names it:
    /// `vendor-opus-5-5` where `model` is `opus` or absent. **Absent until the process has
    /// started, and again once it is replaced**, which is not the same as `model` being
    /// absent: a session with no pick still runs on something. Since 23.85.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    pub mode: SessionMode,
    /// Whether a process of Fleet's is running this session now. **False after
    /// a quiet timeout**: the next message resumes it.
    pub running: bool,
    /// The commands the agent said it has, for `/` to offer: its slash commands
    /// and its skills, by name. **Read off the stream's `init` line**, so a
    /// session whose process has not started is given the last one any session
    /// read, and a Fleet that has not run an agent yet gives none. Since 23.51.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commands: Vec<String>,
    /// Set while the person has paused the session: its slot is given back and its work is on
    /// its branch. `docs/concepts/session.md`, *Pausing a Session*. Since 23.92.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused: Option<SessionPaused>,
    /// The id of the Mac the Job is moving to, while its turn finishes and its branch is pushed.
    /// `move_job_to_mac`. Absent once it has moved or the move failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moving_to_mac: Option<String>,
    /// Present while the Job waits for `begin_session`. Absent once it has begun, and for a Job
    /// that was never held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<crate::session_delivery::StartHeld>,
    /// Present while the Job's process would not start, tried twice, and nothing has sent its turns
    /// since: `start_again`, or a message, tries again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_failed: Option<StartFailed>,
    /// The project the Job is in, by id: the one it was started for (`StartSession.project`), until `set_session_project`
    /// moves it. Absent for a Job in none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// The values the Job froze when it started: its project's and its repository's, each key with the layer
    /// it came from. **A Job already running keeps them** when a later edit moves a layer. Absent on a Job
    /// started before they were kept, and on one with no repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<crate::ResolvedValues>,
    /// On a project's first mate: the talk its replies join now (`join_talk`), an item id of its own waiting list, or the
    /// empty string for the plain conversation, while which Bridge sets the item on screen aside. Absent before it joined
    /// any, and on every other Job.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub talk: Option<String>,
}

/// Why a Job's process would not start.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartFailed {
    pub cause: String,
    /// The last lines the agent wrote to its error output, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub log: Vec<String>,
}

/// The marker on a paused hosted session. Not a state: the session stays live and `hosted.turn`
/// reads as it does for any idle one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionPaused {
    pub at: Instant,
    /// A resume was asked and waits for a slot. The first one to free is the session's.
    pub resuming: bool,
}

/// Who said a row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SessionVoice {
    You,
    Agent,
    /// **Another session that wrote to this one is named**, never folded into
    /// the agent.
    Session {
        id: String,
        title: String,
        /// The id of the paired Mac that holds that session. **Absent means this Mac.**
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mac: Option<String>,
    },
}

/// A file or picture a message carried, kept by Fleet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SentFile {
    /// What `get_session_file` takes.
    pub id: String,
    pub name: String,
    pub media_type: String,
}

/// A sketch the person sent with a message, kept by Fleet so the thread can draw its chip.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SentSketch {
    /// The sketch's own id, as the composer named it.
    pub id: String,
    /// The title on its chip.
    pub title: String,
}

/// How an ask on the thread stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionAskState {
    Waiting,
    /// Ran unasked: Fleet read the call as none of the three classes.
    RanUnasked,
    AllowedOnce,
    AllowedAndRemembered,
    /// Allowed, and the folder put on the list every session's guard reads.
    AlwaysAllowed,
    /// Refused, and the folder put on the list as blocked.
    AlwaysBlocked,
    /// Allowed, and the folder allowed for this session until it ends.
    AllowedForSession,
    Refused,
    /// Nobody answered inside the hold, so it was refused.
    Unanswered,
    /// A question refused to the agent because its session's walk was open, or because nobody
    /// answered inside the hold, and kept whole for the person to answer later. His notes, his
    /// Approve and his other messages do not clear it.
    Kept,
    /// The process went before the answer did.
    SessionGone,
}

/// How the person settled a draft the session proposed with `propose_draft`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DraftHow {
    /// Approved as written.
    Approved,
    /// Approved with the person's own text, which the session uses instead.
    Fixed,
    /// Sent back with a note, to rewrite and propose again.
    SentBack,
    /// Dropped, by the person's Dismiss or the session's own `withdraw_draft`. Not proposed again.
    Withdrawn,
}

/// A draft's settling. `words` is the fixed text for `fixed`, the note for `sent_back` and the
/// reason for `withdrawn`; absent for `approved`, and for `withdrawn` when no reason was given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftSettled {
    pub how: DraftHow,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    pub at: Instant,
}

/// What the person pressed on a Job's handoff card, a `handoff` row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HandoffPick {
    /// Carry on in a new Job: Fleet starts the successor with the row's brief.
    CarryOn,
    /// Stay here, and his Dismiss. Nothing is kept.
    Stay,
    /// Don't ask again: the Context rule never tells this Job again.
    Quiet,
    /// Ask again once the Job's context passes `tokens`.
    RemindAt { tokens: u64 },
}

/// What a Session that is followed did, for the parent's thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkedEvent {
    /// It waited on the person. **Fleet no longer writes it**; threads kept before that still hold the
    /// row, and a thread with one unread would not open.
    Needs,
    /// It ended.
    Done,
    /// A pull request it held merged.
    Merged,
    /// A Job the parent's agent started left its start card.
    Started,
}

/// The subagent an `Agent` call started, on that call's row. `id` is its ledger attachment's target,
/// which `get_session_subagent` takes; `latest` is its own last call, one line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolSubagent {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_type: Option<String>,
    pub task: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest: Option<String>,
    pub state: ToolSubagentState,
    pub since: Instant,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<Instant>,
    /// What the subagent handed back, set once it settled `finished`. A `cut_off` one has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<String>,
}

/// Where a call's subagent stands. `cut_off` is one a stop or a replaced process ended before it reported.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolSubagentState {
    Running,
    Finished,
    CutOff,
}

/// What a `SendMessage` call said, and to whom, on that call's row. `text` is the whole message and
/// `summary` the one line the call gave it, where it gave one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolMessage {
    pub to: MessagePeer,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    pub text: String,
}

/// Who a message went to. `name` is the call's own `to`, as written: `s-<8 hex>`, a
/// `uds:/tmp/cc-socks/<pid>.sock` path, or a bare name. **`session_id` and `title` are set only where
/// Fleet resolved `name` to a Job**, and are absent for a name it could not place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessagePeer {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// A native walk built from the Job's commit, so a screen he approves is the Job's own build.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalkBuild {
    pub state: WalkBuildState,
    /// The Job's commit the build is of.
    pub commit: String,
    /// When the state was last set.
    pub at: Instant,
    /// Why it failed, for the Job: the build's last lines, or the walk the build does not play.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// A picture of each step, taken by playing the walk headless once the build is Ready, so his
    /// card shows the walk before he opens it. **Paths on this Mac, never the pictures**: nothing
    /// here reaches the Job. Empty while it builds, and where his own build already held the commit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shots: Vec<WalkShot>,
    /// Where the walk has takes, each take's own steps under its name, in the takes' order, so the
    /// phone's card tells them apart. `shots` stays the first walk's, which native's card draws.
    /// Empty for a walk with no takes, and where none of its plays took a picture.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub take_shots: Vec<TakeShots>,
    /// His last notes on the walk, **kept across its builds**, so his card says whether what he sees
    /// holds his changes. Absent until he sends notes from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub noted: Option<WalkNoted>,
}

/// His notes on a walk, and what the Job has done with them since.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalkNoted {
    /// When they reached the Job.
    pub at: Instant,
    /// The commit the walk he wrote them on was built from. A Ready build of another commit holds the Job's changes.
    pub on: String,
    /// The Job's turn since his notes has not ended: **it is still making changes**, and nothing asks him yet.
    pub changing: bool,
}

/// One step of a native walk as his card shows it: the step's line and its picture.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalkShot {
    /// What the step says, as the walk's bar shows it. Empty where the build wrote no lines.
    pub say: String,
    /// The PNG, an absolute path on this Mac, kept as long as the build it was taken from.
    pub picture: String,
}

/// One take's steps as the phone's card draws them under the take's name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakeShots {
    /// The take's name as the bar shows it, such as `Week bar`.
    pub take: String,
    /// Its steps, in the order the walk plays them.
    pub shots: Vec<WalkShot>,
}

/// Where a walk's build stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WalkBuildState {
    /// Waiting its turn or building: the row says Building and nothing asks him.
    Building,
    /// Built and plays the walk: the Needs you item appears and one press opens it.
    Ready,
    /// The build failed or does not play the walk: the Job is told, never him.
    Failed,
}

/// One row of a hosted session's thread.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SessionRow {
    Message {
        id: String,
        at: Instant,
        from: SessionVoice,
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        files: Vec<SentFile>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tags: Vec<SessionTag>,
        /// The sketches the person sent with these words (`SendSessionMessage::sketches`). Absent on a
        /// message with none, and on every row kept before it existed.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        sketches: Vec<SentSketch>,
        /// The Fleet notice this row was sent for, when it was one (`Notice::word`). A person can
        /// mute a notice by it. Absent on every row kept before it existed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        notice: Option<String>,
        /// The person's words, written while a turn runs and not yet taken in by the agent. `send_now`
        /// cuts the turn off for them. **The row is replaced by id** with it false once the agent has read them.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        queued: bool,
        /// When the person edited these words after the agent had been sent them (`edit_session_message`).
        /// The row keeps the new words, and the thread marks it edited. Absent on a message never edited,
        /// and on every row kept before it existed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        edited_at: Option<Instant>,
        /// The side question (`Aside::aside_id`) whose answer the person told the Job with these words
        /// (`tell_aside`), so the thread says they came from the side chat. Absent on every other
        /// message, and on every row kept before it existed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        aside: Option<String>,
        /// On a project's first mate's reply: the talk it joined with `join_talk`, an item id of its own waiting list, or
        /// the empty string for the plain conversation. Absent on every other row, and on a reply before it joined any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        talk: Option<String>,
    },
    /// A tool call, one line.
    Tool {
        id: String,
        at: Instant,
        text: String,
        /// The call's own one-line phrase for what it does, the `description` its input carried (`Bash`,
        /// `Agent`). Absent where the input had none or it was empty, and on every row kept before it existed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<String>,
        /// The subagent an `Agent` call started. **The row is replaced by id** as it works and settles.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subagent: Option<ToolSubagent>,
        /// The picture a `Read` of a `.png`, `.jpg`, `.jpeg`, `.gif` or `.webp` looked at: its absolute
        /// path, the home put back. **The row carries no bytes**: a client reads them with
        /// `GET /sessions/repository_file?session_id=&path=`, which serves the images the Job's ledger
        /// names. Absent on any other call, and on every row kept before it existed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        image: Option<String>,
        /// What a `SendMessage` call said and to whom. Absent on any other call, and on every row kept
        /// before it existed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<ToolMessage>,
    },
    /// A command the person ran in the terminal, as typed: `/reload-plugins`,
    /// with its arguments. Its output is not drawn. Since 23.56.
    Command {
        id: String,
        at: Instant,
        text: String,
    },
    /// The summary the agent's CLI wrote in place of a conversation it
    /// compacted. **Not the person's words**, and not the agent's either.
    /// Since 23.56.
    Compaction {
        id: String,
        at: Instant,
        text: String,
    },
    /// What the agent reasoned before what it did next: the short summary its CLI writes, never
    /// the working itself, which the CLI keeps encrypted. Since 10 Nov 2026.
    Reasoning {
        id: String,
        at: Instant,
        text: String,
    },
    /// The first write: the slot leased and the branch cut.
    Lease {
        id: String,
        at: Instant,
        slot: u32,
        branch: String,
    },
    /// The slot given back, with the branch it was on.
    Release {
        id: String,
        at: Instant,
        slot: u32,
        branch: String,
    },
    /// Fleet started the Job's process again after it ended in a turn. With `stopped_after`, Fleet
    /// stopped there instead, that many restarts having come inside five minutes. Since 10 Dec 2026.
    Restart {
        id: String,
        at: Instant,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stopped_after: Option<u32>,
    },
    /// The session showed the person a page in a window.
    Window {
        id: String,
        at: Instant,
        title: String,
        url: String,
        /// The takes it shows, when it shows several; `url` is the first's. **Kept when the walk
        /// ends**, so the row reopens the window with them.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        variations: Vec<crate::sessions::WindowTake>,
        /// The scripted walk it carries, when it carries one. **Kept when the walk ends**, as the
        /// takes are.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        steps: Vec<crate::WalkStep>,
        /// The other web origins the window may pass through, such as a sign-in provider. **Kept
        /// when the walk ends**, as `variations` are.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        origins: Vec<String>,
        /// The Job's line or two on what changed and what to look at. **Kept when the walk ends**,
        /// as `variations` are. A row written before it has none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        brief: Option<String>,
        /// The plan group the walk is the part of, when the Job named one: its `walk_approved` gate
        /// closes on his Approve of the walks shown for it. **Kept when the walk ends.**
        #[serde(default, skip_serializing_if = "Option::is_none")]
        group: Option<String>,
        /// A native walk's build from the Job's commit: **no Needs you item while it builds or
        /// failed**, and a moved branch builds again. Absent on a web page, and on a row written before
        /// walks were built from a Job's branch. **The row is replaced by id** when it changes.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        build: Option<WalkBuild>,
        /// When the walk ended: the person approved the page or closed its window. Absent while
        /// it is open. **The row is replaced by id** when it is set.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ended_at: Option<Instant>,
    },
    /// This session's agent started a session, or forked its own conversation into one, and the
    /// new one waits for the person. Written in **this** session's thread; `session` is the new
    /// one, and the row is the press that opens it. Since 23.80.
    Started {
        id: String,
        at: Instant,
        session: crate::session_starts::SessionLink,
        fork: bool,
    },
    /// A Session this one follows needs the person, finished or had its pull request merged.
    /// Written in **this** session's thread where it happened, and the agent is told the same
    /// moment; `session` is the linked one, and the row is the press that opens it.
    Linked {
        id: String,
        at: Instant,
        session: crate::session_starts::SessionLink,
        event: LinkedEvent,
        /// The Job `session` took the place of when it was handed on for context, where this row
        /// says so. **Not drawn**: the row that started that Job stands for both, and opens this one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        replaces: Option<crate::SessionId>,
    },
    /// A Session waits on this one, its condition changed, or it started. Written in **this**
    /// session's thread (`side` `waited`, `session` the one that waits), and in the waiting
    /// session's thread where the condition changed (`side` `waiting`, `session` the one it waits
    /// on). `says` is what the waiting Session needs, or where it started from; `from` and `to` are
    /// the condition as it was and as it is; `by` is who changed it. The row is the press that opens
    /// `session`.
    Waiter {
        id: String,
        at: Instant,
        session: crate::session_starts::SessionLink,
        event: crate::session_waits::WaiterEvent,
        #[serde(default, skip_serializing_if = "crate::session_waits::WaiterSide::is_waited")]
        side: crate::session_waits::WaiterSide,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        says: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<crate::session_waits::WaitBy>,
    },
    /// A question the session asked in its walk window. **Replaced by id once answered**, with
    /// `answer` set to what the person chose and said.
    WindowAsk {
        id: String,
        at: Instant,
        question: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        options: Vec<crate::sessions::WaitingOption>,
        place: crate::sessions::WindowPlace,
        /// The address of the window the session showed that the question is asked in.
        window: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        answer: Option<String>,
    },
    /// A draft the session put to the person with `propose_draft`: `title` names what it is and
    /// where it goes, `text` is the draft in markdown, `before` the text it replaces. **Replaced by
    /// id once settled**, with `settled` saying how.
    Draft {
        id: String,
        at: Instant,
        title: String,
        text: String,
        /// The draft as the blocks the Job wrote it in, `text` being their Markdown. Absent where it sent Markdown, and
        /// once his edit replaced the words.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        blocks: Option<crate::blocks::markdown::DraftBlocks>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        before: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        settled: Option<DraftSettled>,
        /// The workflow change this draft is the owner's say on: Approve saves it, Dismiss drops it.
        /// `text` is then the definition and `title` is `Workflow <id>`, or the file and `Rule <id>` or
        /// `Lifecycle <id>` for a piece a Job proposed for Kit. Absent on any other draft.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        change: Option<i64>,
        /// What the draft is for, and what it links to. Absent where it has neither.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        for_line: Option<crate::ArtifactFor>,
    },
    /// Fleet's card asking the person whether a Job past its context limit carries on in a new one,
    /// raised by the brief the Job sent with `handoff_brief`. `tokens` is the Job's context then and
    /// `limit` the Context rule's; `remind_at` holds the three figures the card offers. **Replaced by
    /// id once answered**, with `answer` set to what he pressed.
    Handoff {
        id: String,
        at: Instant,
        tokens: u64,
        limit: u64,
        brief: String,
        remind_at: Vec<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        answer: Option<HandoffPick>,
    },
    /// An `armada check` the agent ran in its slot. **The row is replaced by id** as the run ends,
    /// so a client holds one row per run. `run` is the id the Checks page opens it by. Since 23.75.
    Check {
        id: String,
        at: Instant,
        name: String,
        run: u64,
        state: crate::SessionCheckState,
        /// What the run was narrowed to. Absent where it ran whole.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<String>,
        /// Where a failed run's log says it failed. Absent while running, on a pass, and where
        /// the log names no file in the slot.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        blame: Option<crate::CheckBlame>,
        /// The `id` of the `Tool` row whose call ran it: the one shell call of the agent's own running
        /// `armada check` as the run began, read off the stream. Absent where none or several were, for
        /// a subagent's run, in a terminal Job, and on every row kept before it existed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tool_row: Option<String>,
    },
    /// The review tools a rule ran on the Job's pull request when it opened: one row a set, `number` and
    /// `head` naming what they read. **Replaced by id** whenever a tool moves or the Job marks a finding,
    /// so a client holds one row a set. `running` until every tool is done or failed, then `finished`.
    PrChecks {
        id: String,
        at: Instant,
        number: u64,
        head: String,
        state: crate::PrChecksState,
        tools: Vec<crate::PrCheckTool>,
    },
    /// A command the person ran from the thread or the Needs-you band, ended, and what the
    /// session was told of it. `code` is absent where the run was stopped or a signal ended it;
    /// `tail` is the last lines it printed as plain text, the same Fleet sent the agent. Written
    /// instead of a message from Fleet. Since 23.89.
    Ran {
        id: String,
        at: Instant,
        command: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        code: Option<i32>,
        tail: String,
    },
    /// An HTTP request sent from Requests by the owner with this Job open, or by the Job's agent,
    /// and how it was answered. **The request half is whole**, so Bridge reopens the row to edit
    /// and send again: `url` and `headers` as sent, filled. **No secret's value is on the row**:
    /// a secret reads `{{name}}` in every field. Since Requests.
    Requested {
        id: String,
        at: Instant,
        by: crate::RequestBy,
        method: String,
        url: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        environment: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        headers: Vec<crate::RequestHeader>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        body: Option<String>,
        /// Absent where nothing answered, and `error` says why.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<u16>,
        ms: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
        /// The answer's body, its start where it was cut.
        #[serde(default)]
        response: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        truncated: bool,
    },
    /// A request the Job's agent saved into a collection with `save_request_to_collection`.
    /// `collection_id` and `request` are the ids Requests opens it by; `name` and `collection`
    /// are what the row says. Since Requests.
    Saved {
        id: String,
        at: Instant,
        name: String,
        collection: String,
        collection_id: String,
        request: String,
    },
    /// A Session's retro being written. **The row is replaced by id** as the writing goes
    /// and stays when it is done. `items` settle while the model writes and are empty once
    /// `written`, when `retro` names the kept one for `get_session_retro`. Since 23.78.
    Retro {
        id: String,
        /// When the press was accepted.
        at: Instant,
        stage: crate::RetroStage,
        /// When it reached this stage.
        stage_since: Instant,
        /// How much of the model's answer has arrived.
        characters: u64,
        items: Vec<crate::PartialRetroItem>,
        /// The kept retro's number, on `written`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retro: Option<i64>,
        /// Fleet's words for why it was not kept, on `failed`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
    },
    /// Words that went to another Session. **Written only in the old threads the Helm Job kept,
    /// and nowhere new**: Fleet sends words on now and keeps no row for them, but a thread that
    /// holds one still reads. The agent was never told of the row. `files` and `tags` are what
    /// went with them, read back with `get_session_file`.
    Sent {
        id: String,
        at: Instant,
        text: String,
        target: crate::thought::ThoughtTarget,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        files: Vec<SentFile>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tags: Vec<SessionTag>,
    },
    /// A call put to the person. **The row is replaced by id** as the ask is
    /// answered, so a client holds one row per ask.
    Ask {
        id: String,
        at: Instant,
        ask: CallInFlight,
        state: SessionAskState,
        /// The door the answer came through. Absent while the ask waits, and
        /// where nobody answered it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        via: Option<crate::Via>,
    },
    /// The agent recorded a plan, or recorded it again. The plan itself is `SessionRecord::plan`;
    /// this row is where in the thread it was recorded, which its card draws after.
    Plan {
        id: String,
        at: Instant,
        version: u32,
    },
    /// What the person sent the agent against a version of the plan, as Fleet worded it. The agent
    /// is sent the same lines, and the plan does not change until it records it again.
    PlanChanges {
        id: String,
        at: Instant,
        version: u32,
        /// The plan was approved with them.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        approved: bool,
        lines: Vec<crate::session_plan::PlanChangeLine>,
    },
    /// How the Job's work is to be delivered. **Replaced by id** once the owner answers, or written
    /// answered with `named` set where the first message already said. `choice` is absent while the
    /// question stands.
    Delivery {
        id: String,
        at: Instant,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        choice: Option<crate::DeliveryChoice>,
        /// The first message named it, so nothing was asked.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        named: bool,
        /// Fleet's sentence for the person: the choice was kept as the project's, or a setting answered the question.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        said: Option<String>,
    },
    /// The agent reached for a browser outside Bridge, as its mod told (`browser_outside`): `tool`
    /// as the person reads it, and the address without its query or fragment, where there was one.
    BrowserReminder {
        id: String,
        at: Instant,
        tool: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        address: Option<String>,
    },
    /// The agent said a Fleet notice was wrong. `notice` is the Fleet message row's id; `review` the job started, or joined, to settle it, absent where none was.
    Disputed {
        id: String,
        at: Instant,
        notice: String,
        why: String,
        spotted: crate::DisputeSpotted,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        review: Option<String>,
    },
}

impl SessionRow {
    pub fn id(&self) -> &str {
        match self {
            SessionRow::Message { id, .. }
            | SessionRow::Tool { id, .. }
            | SessionRow::Command { id, .. }
            | SessionRow::Compaction { id, .. }
            | SessionRow::Reasoning { id, .. }
            | SessionRow::Lease { id, .. }
            | SessionRow::Release { id, .. }
            | SessionRow::Restart { id, .. }
            | SessionRow::Window { id, .. }
            | SessionRow::Started { id, .. }
            | SessionRow::Linked { id, .. }
            | SessionRow::Waiter { id, .. }
            | SessionRow::Check { id, .. }
            | SessionRow::PrChecks { id, .. }
            | SessionRow::Ran { id, .. }
            | SessionRow::Requested { id, .. }
            | SessionRow::Saved { id, .. }
            | SessionRow::Retro { id, .. }
            | SessionRow::WindowAsk { id, .. }
            | SessionRow::Draft { id, .. }
            | SessionRow::Handoff { id, .. }
            | SessionRow::Sent { id, .. }
            | SessionRow::Plan { id, .. }
            | SessionRow::PlanChanges { id, .. }
            | SessionRow::Delivery { id, .. }
            | SessionRow::Disputed { id, .. }
            | SessionRow::BrowserReminder { id, .. }
            | SessionRow::Ask { id, .. } => id,
        }
    }
}

/// `get_session`: the row and its thread, oldest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionThread {
    pub session: SessionRecord,
    pub rows: Vec<SessionRow>,
    /// Rows stand before the first of `rows`, which a read with [`SessionWindow::before`] reaches. Only a read
    /// with `last` sets it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub older: bool,
}

/// `?last=` and `?before=` on `get_session`: the newest `last` rows, or the `last` before the row `before`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionWindow {
    pub last: usize,
    /// The id of a row the reader holds. **Absent, or a row the thread does not hold, is the end of the thread.**
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
}

impl SessionThread {
    /// The rows `window` names, and whether any stand before them.
    pub fn windowed(mut self, window: &SessionWindow) -> Self {
        let end = window.before.as_deref().and_then(|id| self.rows.iter().position(|row| row.id() == id)).unwrap_or(self.rows.len());
        let start = end.saturating_sub(window.last);
        self.rows.truncate(end);
        self.rows.drain(..start);
        self.older |= start > 0;
        self
    }
}

/// `get_session_subagent`: one subagent's own thread, as it stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSubagent {
    pub rows: Vec<SessionRow>,
    /// `rows` folded the way a Job's thread is, with no ledger: no sketch, file, document, change,
    /// judged or plan card. `rows` stays, for a client that draws them itself.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<ThreadItem>,
    /// Its last turn ended and asked for nothing more.
    pub finished: bool,
    /// What it said last, once it has finished.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<String>,
    /// The model it runs on, as its transcript writes the id. Absent until it has answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// What its last answer had in its window, and the window that is measured against.
    /// Absent until it has answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<u64>,
}

/// `session.row`: one row appended or replaced, by `row.id()`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRowChanged {
    pub session_id: SessionId,
    pub row: SessionRow,
}

/// `session.subagent`: a subagent's own thread moved. A client holding it reads `get_session_subagent`
/// again with `subagent_id`, which is the `ToolSubagent.id` its `Agent` row carries.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSubagentChanged {
    pub session_id: SessionId,
    pub subagent_id: String,
}

/// What a session's `PreToolUse` hook sends Fleet before a tool runs. The
/// harness's own fields, named as it names them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SessionGate {
    pub session_id: String,
    #[serde(default)]
    pub cwd: String,
    pub tool_name: String,
    #[serde(default)]
    pub tool_input: serde_json::Value,
    /// Present only when a subagent made the call, and absent for the session's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
}

/// The Bash call's field that runs it in the background; the harness wakes the session when it ends.
const IN_BACKGROUND: &str = "run_in_background";

impl SessionGate {
    /// Whether the call already runs in the background.
    pub fn in_background(&self) -> bool {
        self.tool_input.get(IN_BACKGROUND).and_then(serde_json::Value::as_bool) == Some(true)
    }

    /// The call's input as it was asked, set to run in the background.
    pub fn backgrounded(&self) -> serde_json::Value {
        let mut input = self.tool_input.clone();
        if let Some(fields) = input.as_object_mut() {
            fields.insert(IN_BACKGROUND.into(), serde_json::Value::Bool(true));
        }
        input
    }
}

/// What the `armada` mod in a terminal session asks: has anyone written to this
/// session from Bridge. Since 23.53.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakeHeld {
    pub session_id: String,
    /// How long Fleet may hold the ask while nothing is held, in milliseconds,
    /// answering the moment something is. **Left out, it is answered at once.**
    /// Fleet caps it at 25 seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wait_ms: Option<u64>,
}

/// What the `armada` mod in a terminal session tells Fleet about one
/// `AskUserQuestion`, or one permission prompt: that it is open, then that the
/// terminal's own prompt ended first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TerminalAsk {
    /// The question, as the tool was called. Answered at once with its `call`;
    /// the mod then asks `Wait` until a person answers in Bridge or the
    /// terminal's own prompt ends.
    Asks {
        session_id: String,
        input: serde_json::Value,
        /// The tool whose call this is, where it is not `AskUserQuestion`: the terminal's own
        /// permission prompt for it is open, and Bridge may allow or refuse the call first. Since
        /// mod 0.3.22.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tool: Option<String>,
    },
    /// The terminal's prompt ended: `answered` is false where it was dismissed.
    Settled { session_id: String, answered: bool },
    /// Is the question `call` answered yet. **Held for a bounded time**, so a
    /// request that ends, or a Fleet that restarts, costs the next poll and not
    /// the question.
    Wait { session_id: String, call: String },
}

/// What Fleet answers a `TerminalAsk` with. `Answered` carries the tool's input
/// with the person's `answers` filled in, which the mod hands back as the
/// call's result.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum TerminalAsked {
    /// The question is on Bridge's thread as `call`; ask `Wait` for its answer.
    Asked { call: String },
    /// Nobody has answered within this poll's hold: ask again.
    Waiting {},
    Answered { updated_input: serde_json::Value },
    Refused { message: String },
    /// The terminal answered first, or the card lapsed: nothing more to wait on.
    Gone {},
}

/// `message_reach`'s body: the address a Job's `SendMessage` names, asked before it is sent, and
/// its words. **A mod that sends no words is only told whether it may send**, and is never `Queued`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageTo {
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// The sender's own id, as the mod reads it. **Read only where no hosted process holds the
    /// connection**, and only for a live Job a person runs in a terminal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// `message_job`: a Job writes to another live Job, carried by Fleet whatever runs. The act beside
/// `SendMessage`, for a Job whose call the mod cannot ask Fleet about.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageJob {
    /// The Job's address, `s-` and the first eight of its id, or its whole id.
    pub to: String,
    /// The words.
    pub message: String,
    /// Which session. **Read only where the connection places no hosted session**, as `AllDone`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// What `message_job` answers: the sentence the sender reads, naming the Job and whether its agent was
/// sent the message or it was queued, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobMessaged {
    pub message: String,
}

/// `quiet_jobs`'s query: the asking Job's own id, read as `MessageTo.session_id` is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuietJobsOf {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// Whether the Job holding the connection may send to that address. `Refused` carries the
/// sentence the agent reads. **`Queued` is a message Fleet carries itself**, to a Job with no
/// process for the CLI's own `SendMessage` to reach: the mod answers the call with `message`, and
/// the CLI never runs it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum MessageReach {
    Allowed {},
    Refused { message: String },
    Queued { message: String },
}

/// `quiet_jobs`: the live Jobs this Mac hosts that the CLI's own `ListAgents` leaves out, because no
/// process of theirs runs. A `SendMessage` to one is kept and carried by Fleet.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuietJobs {
    pub jobs: Vec<QuietJob>,
}

/// One live Job no process of which runs, as `ListAgents` adds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuietJob {
    /// `s-` and the first eight of its id: what `SendMessage` names it by.
    pub address: String,
    pub title: Option<String>,
    pub why: QuietWhy,
}

/// Why a live Job has no process, and so when a message to it is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuietWhy {
    /// Its agent ended its turn and Fleet let the process go: a message starts it.
    BetweenTurns,
    /// The person paused it: a message is its first turn at Resume.
    Paused,
    /// It waits on its start card: a message goes when it starts.
    Held,
}

/// What a person sent a terminal session, oldest first, handed over once. The
/// mod submits each as the person's own prompt.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessagesHeld {
    pub messages: Vec<String>,
    /// Commands to run as if typed, in order with the messages' own turns.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commands: Vec<HeldCommand>,
    /// End the session: a person pressed End session in Bridge. The mod runs
    /// it after this answer's messages, as `/exit`. Left out when not asked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub end: bool,
}

/// A slash command a person chose in Bridge for a terminal session: `model` or
/// `effort`, and its argument.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldCommand {
    pub command: String,
    pub args: String,
}

/// What the hook is answered with. **Spelled as the harness reads it**, as
/// [`RunOrNot`](crate::RunOrNot) is: an empty object lets the call go to the
/// rest of the permission path, and a deny stops it with a reason the model
/// reads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum GateAnswer {
    Pass {},
    Hold {
        #[serde(rename = "hookSpecificOutput")]
        held: GateHold,
    },
    /// The call runs, with this input in place of what was asked. #2415.
    Rewrite {
        #[serde(rename = "hookSpecificOutput")]
        rewritten: GateRewrite,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GateRewrite {
    #[serde(rename = "hookEventName")]
    pub event: &'static str,
    /// `allow`, or `ask` where the person is asked about every call.
    #[serde(rename = "permissionDecision")]
    pub decision: &'static str,
    #[serde(rename = "permissionDecisionReason")]
    pub reason: String,
    #[serde(rename = "updatedInput")]
    pub input: serde_json::Value,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GateHold {
    #[serde(rename = "hookEventName")]
    pub event: &'static str,
    #[serde(rename = "permissionDecision")]
    pub decision: &'static str,
    #[serde(rename = "permissionDecisionReason")]
    pub reason: String,
}

impl GateAnswer {
    pub fn pass() -> GateAnswer {
        GateAnswer::Pass {}
    }

    pub fn deny(reason: impl Into<String>) -> GateAnswer {
        GateAnswer::Hold {
            held: GateHold {
                event: "PreToolUse",
                decision: "deny",
                reason: reason.into(),
            },
        }
    }

    /// Run the call with `input` instead. `asks` keeps the person's say where
    /// they are asked about every call; otherwise it is allowed.
    pub fn rewrite(input: serde_json::Value, asks: bool, reason: impl Into<String>) -> GateAnswer {
        GateAnswer::Rewrite {
            rewritten: GateRewrite {
                event: "PreToolUse",
                decision: if asks { "ask" } else { "allow" },
                reason: reason.into(),
                input,
            },
        }
    }
}
