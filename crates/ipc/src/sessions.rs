//! The session ledger on the wire: what a harness reports about a session, and
//! what Fleet answers and publishes about one. `docs/concepts/session.md`.
//!
//! **Intake is Armada's own shape and names no harness's event.** A mod, a
//! Bridge-hosted session and a script all send the same [`SessionReport`], so
//! nothing past the adapter that sends it knows what a session was run in.
//!
//! **No instant is reported.** Fleet stamps each fact as it arrives, so a clock
//! on the sender's side is never compared with Fleet's.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ids::{Instant, ManifestId};
use crate::protocol_id::ProtocolId;

/// A session, by the id its harness knows it by.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SessionId(String);

impl SessionId {
    pub fn carried(value: impl Into<String>) -> Self {
        SessionId(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What started a session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionOrigin {
    /// Run by a person in a terminal, and reported by the harness it runs in.
    #[default]
    Terminal,
    /// Hosted by Bridge.
    Bridge,
}

/// Whether a session is still running.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    Live,
    Ended,
}

/// Where an attachment stands, for every kind of one: a slot let go and a need
/// whose branch landed are different words and the same question.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttachmentState {
    /// In force: the slot is held, the pull request is open.
    Standing,
    /// Used and done with: a merged pull request, a need whose branch landed.
    Spent,
    /// Let go before it was used: a released slot.
    GivenBack,
}

/// What a row of the ledger is held by. Not a foreign key to either table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HolderKind {
    Session,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Holder {
    pub kind: HolderKind,
    pub id: String,
}

/// The figures a session last reported. Each is absent until reported.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionUsage {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_micros: Option<u64>,
    /// How much of the window the context fills, whole percent and clamped 0 to 100. **Fleet's
    /// reading of the two figures above on a record, never a session's**: absent without a window
    /// to fill, and ignored in a report.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_percent: Option<u8>,
    /// The band of `context_percent`, present with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_band: Option<crate::ring_band::RingBand>,
}

/// One thing a harness says a session took or did. `kind` is open text: the
/// ledger keeps a word it has not met, and Fleet gives only `slot` and
/// `branch` a meaning of their own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachmentReport {
    pub kind: String,
    pub target: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub detail: BTreeMap<String, String>,
}

/// Which attachment a fact is about.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachmentNamed {
    pub kind: String,
    pub target: String,
}

/// One fact about a session, as it happened.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SessionFact {
    /// The session began, or a resumed one began again. Fleet resolves `cwd` to
    /// a repository and to the pool slot it stands in.
    Started {
        cwd: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(default)]
        origin: SessionOrigin,
        /// The version of the `armada` mod reporting, so a session whose mod is older than the
        /// repository's can be marked. Absent from a mod that predates it. Since 23.62.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mod_version: Option<String>,
    },
    /// A title. **`named`** says a person chose it, in the terminal's `/rename`:
    /// it replaces whatever title there is. Otherwise it is the first prompt's
    /// line, kept only where the session has no title yet. `named` since 23.52.
    Titled {
        title: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        named: bool,
    },
    /// The session's directory changed.
    Moved {
        cwd: String,
    },
    Attached {
        attachment: AttachmentReport,
    },
    /// An attachment is over, as `spent` or `given_back`.
    Settled {
        attachment: AttachmentNamed,
        state: AttachmentState,
    },
    Measured {
        usage: SessionUsage,
        /// The account's plan windows as this session last read them; empty off a subscription. The
        /// windows are the account's, so Fleet keeps the newest from any session (`PlanUsage`).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        plan: Vec<crate::plan_usage::PlanWindow>,
        /// What fills the context window, estimated by the mod. Fleet keeps the latest.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        context_breakdown: Option<crate::context_breakdown::ContextBreakdown>,
    },
    /// What the terminal runs on: its model, its effort, its permission mode
    /// and the commands it lists. **A field left out is unchanged**, and an
    /// empty `commands` is no new list. Since 23.53.
    Tuned {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        effort: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mode: Option<crate::hosted_sessions::SessionMode>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        commands: Vec<TerminalCommand>,
        /// As on `started`. Since 23.62.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mod_version: Option<String>,
    },
    /// A turn ended. `said` is the close of the last thing the agent said to the person (its last 1,500
    /// characters from a line start; a mod before 0.3.39 sent the first line), which
    /// is how Fleet reads a terminal session as having replied without the agent being asked to say
    /// so; absent where the turn ended on tools alone, and from a mod that predates it. Since 23.86.
    TurnCompleted {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        said: Option<String>,
    },
    /// A turn began: the person sent a prompt in the terminal, or something woke the session. It ends
    /// any reply or done Fleet read off the turn before. Since 23.86.
    TurnStarted,
    /// A turn ended on the plan's limit, which resets at `resets_at`. Fleet holds the session
    /// and wakes it then (`SessionRecord::held_until`).
    Limited {
        resets_at: Instant,
    },
    /// A turn ended because the account's sign-in ran out and would not renew. Fleet signs itself out
    /// for every Job, as a hosted Job's harness line does, and wakes the session once the account
    /// works again: a later `turn_completed` from it is that.
    SignedOut,
    /// Files the session wrote, relative to its `cwd`. **Paths only**, and only those under it.
    /// Fleet reads them for write clashes (`docs/concepts/fleet.md`, *Write clashes*). Since 23.81.
    /// `by` is the id of the subagent that wrote them, absent for the session's own agent, and `act`
    /// whether the call made the file or changed it; both feed the Field (`docs/concepts/session.md`,
    /// *Who touched which file*).
    Touched {
        paths: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        act: Option<crate::session_plan::TouchAct>,
    },
    /// A file the session read, relative to its `cwd`. **A path and nothing else**, and only one under
    /// it. Counted for the Fleet's timeline (`docs/practices/protocol.md`, *The Fleet's timeline*).
    Read {
        path: String,
    },
    /// A page, document or ticket the session read from outside the code: a web page, an MCP server's answer, an
    /// issue, a doc in the repository. `tool` is the call that read it and `target` what it named (an address, a path
    /// or an id). **`title` and `gist` are the mod's own reading of the result**, a title and a first sentence cut to
    /// about 300 characters together, empty where the result held none. Fleet files it only where a later write of the
    /// Job's reaches a feature (`docs/concepts/feature-catalog.md`, *Docs and tickets a Job read*). Since mod 0.3.78.
    Consulted {
        tool: String,
        target: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        title: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        gist: String,
    },
    /// A shell command the session ran, as it was typed. Fleet hides what looks like a secret in it,
    /// cuts it, and counts it for the timeline; it is kept nowhere else.
    Ran {
        command: String,
    },
    /// The session itself wrote a file, not a subagent: the windows it showed are being changed.
    Wrote,
    /// The agent reached for a browser outside Bridge: `tool` as the person reads it, such as
    /// `cmux` or `Playwright`, and the address it opened where the call named one. Fleet writes a
    /// `browser_reminder` row; the mod sends it once a session.
    BrowserOutside {
        tool: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        address: Option<String>,
    },
    /// The agent's task list, whole, as its last `TodoWrite`, `TaskCreate` or `TaskUpdate` left it.
    /// An empty list clears it. Fleet keeps it and records when each item was first seen completed
    /// (`docs/concepts/session.md`, *The build record*).
    Tasks {
        tasks: Vec<crate::session_build::ReportedTask>,
    },
    /// The agent left plan mode (`ExitPlanMode`).
    PlanLeft,
    /// A `git commit` ran and its output showed a commit made. `branch` is the one that output named;
    /// `commit` its short hash and `subject` its first line, empty from a mod before 0.3.46.
    Committed {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        branch: Option<String>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        commit: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        subject: String,
    },
    /// The session's own agent made `calls` more tool calls since the last of these, not its subagents'.
    /// Told every ten by a terminal session's mod; Fleet counts a hosted session's itself and reads
    /// none of these from it. Since mod 0.3.46.
    Calls {
        calls: u32,
    },
    /// A `git push` ran and its output showed a ref updated. `branch` is the one that output named.
    Pushed {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        branch: Option<String>,
    },
    /// The harness opened its own permission prompt for `tool`, and the turn waits on a person at the
    /// terminal. `detail` is the command or the path, one line and cut, empty where the tool has
    /// none. **The harness's fact, told by the mod**, never the agent's. Since mod 0.3.22.
    PermissionAsked {
        tool: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        detail: String,
    },
    /// A turn was answered: its model, tokens and the tools it called. Fleet keeps one row a message
    /// id, so a turn reported twice is one.
    TurnMeasured {
        turn: crate::turn_usage::TurnUsage,
    },
    /// The prompt `permission_asked` told of is closed: the call ran, was refused, or was abandoned.
    PermissionSettled,
    /// What the agent knows and was told, whole, replacing the last. The mod sends it at the start
    /// and whenever it changes. Fleet keeps the latest.
    Equipped {
        loadout: crate::loadout::LoadoutItems,
    },
    /// The agent used a skill, a tool or a subagent the mod reports. Fleet keeps the last fifty turns.
    Used {
        #[serde(rename = "use")]
        used: crate::loadout::LoadoutUse,
    },
    /// The mod blocked a turn's stop and sent the agent back with `text`, the words the agent was
    /// given. Fleet keeps it in a hosted Job's thread as a `reply_claim` notice, which wakes nothing,
    /// so a dispute can name it. Since mod 0.3.64.
    SentBack {
        text: String,
    },
    Ended {
        reason: String,
    },
}

/// A command a terminal session lists, for `/` to offer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalCommand {
    pub name: String,
    #[serde(default)]
    pub says: String,
}

/// What a terminal session runs on, as its mod last said. **Read-only for the
/// mode**: the mods API cannot switch a live session's permission mode
/// (spike 27). Since 23.53.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalFacts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<crate::hosted_sessions::SessionMode>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commands: Vec<TerminalCommand>,
    /// Whether its mod asked within the last ten seconds, which is what a
    /// message sent to it needs. A live session that is not listening is one
    /// nothing can be said to. Since 23.69.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub listening: bool,
    /// The question the session put in its terminal and Bridge may answer
    /// first, while it waits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<crate::call::CallInFlight>,
}

/// What a harness sends Fleet. `POST /sessions/report`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionReport {
    pub harness: String,
    pub session_id: SessionId,
    pub fact: SessionFact,
}

/// `rename_session`: a person gave a session a name in Bridge. Since 23.52.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenameSession {
    pub session_id: SessionId,
    pub title: String,
}

/// `name_session`: Armada names a hosted session from its first message, on request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameSession {
    pub session_id: SessionId,
}

/// `start_session_run`: the person ran a shell block from a Session's thread. `POST /sessions/run/start`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartSessionRun {
    pub session_id: SessionId,
    pub command: String,
    /// The terminal's size in cells. Absent is 80 by 24.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cols: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<u16>,
}

/// `start_session_run`, answered 202: the run is underway; what it prints is on `observe_session_run`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRunUnderway {
    pub run_id: String,
    /// Which terminal, where the run is a Job's shell: `t1`, `t2`. Absent for any other run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminal: Option<String>,
}

/// `stop_session_run`: end a run's process group. `POST /sessions/run/stop`. Answered 200 with the same body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StopSessionRun {
    pub run_id: String,
}

/// `write_session_run`: keys typed into a run's terminal. `POST /sessions/run/write`. Answered 200 with
/// `SessionRunUnderway`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WriteSessionRun {
    pub run_id: String,
    /// Written to the terminal as it is: Ctrl-C is the byte 3.
    pub data: String,
}

/// `resize_session_run`: the run's terminal changed size. `POST /sessions/run/resize`. Answered 200 with
/// `SessionRunUnderway`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResizeSessionRun {
    pub run_id: String,
    pub cols: u16,
    pub rows: u16,
}

/// One message on `observe_session_run`'s socket, `GET /sessions/run/:run_id/observe`. What the run
/// printed so far and then what it prints next as `output`, then `exited` once, then the socket closes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SessionRunMessage {
    Opened {
        protocol_id: ProtocolId,
        run_id: String,
    },
    /// Terminal output with its escape sequences intact. A character is never split across two.
    Output {
        text: String,
    },
    /// This many messages were dropped before this viewer read them: it must read the run again.
    Missed {
        dropped: u64,
    },
    /// `code` is `null` where the process group was stopped or killed by a signal, and `stopped`
    /// is true where it was Stop that ended it: a null code with `stopped` false is a signal's.
    Exited {
        #[serde(deserialize_with = "stated")]
        code: Option<i32>,
        stopped: bool,
    },
}

/// An `Option` whose key must be present: `null` is the answer, a run a signal ended.
fn stated<'de, D>(input: D) -> Result<Option<i32>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<i32>::deserialize(input)
}

/// `show_window`: a session shows the person a web page, as a tab of its Job.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShowWindow {
    /// `http` or `https`; anything else is refused.
    pub url: String,
    /// What the ledger, the thread and its tab call it. Absent is the address, and its tab shortens it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Which session shows it. **Read only where the connection places no hosted session**: a
    /// hosted session is the one whose process holds the call, whatever this says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    /// Several takes of one change, each a page of its own, which the window swaps between. **When
    /// present, `url` is the first take's.** Each is `http` or `https` as `url` is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variations: Vec<WindowTake>,
    /// A scripted walk of the page, played by Bridge from outside it: a ring, a caption and the
    /// acts, on any page. **The same steps the mock walks use**, `crate::WalkStep`. Absent: the
    /// page is shown as it is, and a mock that plays its own walk keeps doing so.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<crate::WalkStep>,
    /// Other web origins the window may pass through, such as a single sign-on provider: `https://host`
    /// and an optional port, with no path. The page stays pinned to the shown origin and these.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub origins: Vec<String>,
    /// Addresses the window loads in order before the shown page, to sign in. **A secret**: held in
    /// memory until Bridge opens the window and written nowhere. Each is on the shown origin or one of `origins`.
    #[serde(default, skip_serializing_if = "SignIn::is_empty")]
    pub sign_in: SignIn,
    /// The Job's line or two on what changed and what to look at, drawn on the walk's tab. At most
    /// 400 characters, trimmed; longer is refused. Absent, or blank: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brief: Option<String>,
    /// The id of the plan group this walk is the part of, so his Approve closes that group's
    /// `walk_approved` gate alone. Refused where the current plan has no such group. Absent, or
    /// blank: the walk belongs to no group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// The feature, or features, it is made for: a slug or a list of slugs. Fleet files it under them as a link. **A slug the
    /// project does not hold is kept for the Operator to confirm, and never refused.**
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<crate::FeatureNames>,
}

/// The addresses a session signs in with. **Its `Debug` says how many and nothing else**, so a
/// log line that prints a request cannot print one.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SignIn(pub Vec<String>);

impl SignIn {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl std::fmt::Debug for SignIn {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "SignIn({} held back)", self.0.len())
    }
}

/// `take_window_sign_in`: Bridge asks for the sign-in addresses held for the window it is opening.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakeWindowSignIn {
    pub session_id: SessionId,
    /// The address the window is opened on, as `show_window` named it.
    pub url: String,
}

/// What `take_window_sign_in` answers: the addresses to load, once. Empty where none are held.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowSignIn {
    pub sign_in: SignIn,
}

/// One take of a change the session shows in its window.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowTake {
    /// What the bar calls it, beside its letter.
    pub name: String,
    /// `http` or `https`; anything else refuses the whole call.
    pub url: String,
}

impl WindowTake {
    /// The takes as the window's artifact on the ledger keeps them, one string in its `detail`,
    /// which holds strings only. Bridge reads it back to reopen the window with its takes.
    pub fn as_detail(takes: &[WindowTake]) -> String {
        serde_json::to_string(takes).unwrap_or_default()
    }
}

/// The origins a window may pass through as the window's artifact on the ledger keeps them, one
/// string in its `detail`. Bridge reads it back to reopen the window with them.
pub fn origins_as_detail(origins: &[String]) -> String {
    serde_json::to_string(origins).unwrap_or_default()
}

/// `window_closed`: the person closed the window a session showed. Bridge tells it; nothing is
/// closed by it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowClosed {
    pub session_id: SessionId,
    /// The address the window was opened on, as `show_window` named it.
    pub url: String,
}

/// `open_native_walk`: the person pressed Open on a native walk (`armada://walk/<name>`) a job
/// showed. Bridge sends it; Fleet starts the job's own build of the native app, in walk mode.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenNativeWalk {
    pub session_id: SessionId,
    /// The address the walk was shown on, as `show_window` named it.
    pub url: String,
}

/// What `open_native_walk` answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeWalkOpened {
    /// `true` where this call started the app, `false` where it was already running.
    pub started: bool,
}

/// `window_failed`: the window a session showed could not show its page. Bridge tells it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowFailed {
    pub session_id: SessionId,
    /// The address the window was loading.
    pub url: String,
    /// What Bridge saw, in one line: `ERR_CONNECTION_REFUSED`, `HTTP 500`, `the page crashed`.
    pub why: String,
}

/// What `window_failed` answers: whether the owner of the walk was told now. `false` where it was
/// told already, or nothing is there to hear it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalkTold {
    pub told: bool,
}

/// What a press on a waiting item does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaitingActKind {
    /// Open the walk window at `target`, an address.
    Walk,
    /// Go to the question or permission card; `target` is its call.
    Answer,
    /// Open the pull request; `target` is its number.
    ApprovePr,
    /// Show a command; `target` is the command.
    Run,
    /// Send the Session a message: go to its box. `target` is the Session's id. Since 23.80.
    Message,
    /// Fleet's own: the merge queue of the repository whose root is `target` is stuck, and the row offers what main's
    /// merge card offers for it. `waiting_for` refuses it from an agent.
    QueueStuck,
    /// Fleet's own: a component a Job proposed, whose page in the Design place the press opens. `target` is
    /// `<project>/<name>`, the project by its id. `waiting_for` refuses it from an agent.
    Component,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaitingAct {
    pub kind: WaitingActKind,
    pub target: String,
    /// The Mac a `run` act's command is meant for, by its name: this one or a paired one. Absent where the
    /// asker named none, which means this Mac. Bridge offers Run only where it names this Mac or none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<String>,
}

/// One choice of an `answer` item, in the order to draw and number them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaitingOption {
    pub label: String,
    /// What choosing it means, where the asker said. Drawn under the label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The option as a picture, where the asker drew one. Absent on an option that
    /// is words only, and from a Fleet before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<OptionPicture>,
}

/// An option drawn as a still, which a person can press whole or pick named parts of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OptionPicture {
    /// What the asker passes: a PNG or JPEG path, or a file the Job showed. What Fleet keeps and serves: the
    /// address of the still, `/sessions/shown?session_id=<id>&path=<kept path>`.
    pub image: String,
    /// The still's size in pixels, which the boxes of `parts` are measured on.
    pub width: u32,
    pub height: u32,
    /// The parts a person can pick across the options' pictures. Absent where the picture is only
    /// pressed whole.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<PicturePart>,
}

/// A box on an option's still, in the still's pixels from its top left.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PicturePart {
    /// What a pick of this part is called to the agent. Unique within its picture.
    pub name: String,
    /// What the person reads for it.
    pub label: String,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// One part of one option's picture, picked for a mix.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartPicked {
    /// An index into the item's `options`, as `choice` is.
    pub option: u32,
    /// The `name` of one of that option's picture's parts.
    pub part: String,
}

/// Where on a walked page a question points: the address, and the element as a note taken in the
/// window names one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowPlace {
    /// On the origin of a window the session showed.
    pub url: String,
    /// A CSS selector for the element.
    pub selector: String,
    /// Text the element shows, which picks one where the selector finds several.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// `ask_in_window`: a session asks the person about a place on the page its walk window shows. Fleet
/// answers at once; the answer comes back later as a message from the person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskInWindow {
    pub question: String,
    /// The choices to offer. The person may always answer in words of their own instead.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<WaitingOption>,
    /// The page to take the person to, on the origin of a window this session showed.
    pub url: String,
    /// The element to highlight there, as a CSS selector.
    pub selector: String,
    /// Text the element shows, to pick one where the selector finds several.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Which session asks. **Read only where the connection places no hosted session**, as `ShowWindow`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// `propose_draft`: a session puts a draft to the person for approval, such as a pull request
/// description, a comment or a message. Fleet keeps a `draft` row and answers at once; the answer
/// comes back later as a message from the person.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposeDraft {
    /// One short line naming what it is and where it goes.
    pub title: String,
    /// The draft, in markdown. One of this and `blocks`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// The draft as blocks, each a type with a Markdown form: prose, heading, list, code, table, callout or quote. One of
    /// this and `text`. Fleet keeps them for Bridge to draw, and their Markdown is the draft's text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocks: Option<Vec<crate::blocks::RawJson>>,
    /// The text it replaces, where there is one. Where it is the body of a pull request the Job
    /// holds, whitespace aside, Fleet links the draft to that pull request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    /// The number of the pull request whose description this is. **Refused where the Job holds no
    /// such pull request.** Absent leaves the link to `before`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull_request: Option<u64>,
    /// Which session proposes it. **Read only where the connection places no hosted session**, as `ShowWindow`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    /// What the draft is for and what his answer changes, in one sentence of at most 200 characters.
    #[serde(rename = "for", default, skip_serializing_if = "Option::is_none")]
    pub for_line: Option<String>,
    /// At most 5, each `http(s)`. Fleet adds the task, plan step and pull requests it knows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<crate::ForLink>,
    /// The feature, or features, it is made for: a slug or a list of slugs. Fleet files it under them as a link. **A slug the
    /// project does not hold is kept for the Operator to confirm, and never refused.**
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<crate::FeatureNames>,
}

/// `withdraw_draft`: a session takes back a draft it proposed with `propose_draft`, so it leaves the
/// person's Needs you list and its row settles `withdrawn`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WithdrawDraft {
    /// The id `propose_draft`'s receipt gave, `draft:<row id>`. The bare row id reads the same.
    pub draft: String,
    /// Which session withdraws it. **Read only where the connection places no hosted session**, as `ShowWindow`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// `withdraw_quiz`: a session takes back a round of a quiz it opened with `quiz`, so it leaves the person's Needs you
/// list. `crates/ipc/operations/withdraw_quiz.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WithdrawQuiz {
    /// The round's id, as `quiz` answered it. The item's `quiz:<round>` reads the same.
    pub round: String,
    /// Which session withdraws it. **Read only where the connection places no hosted session**, as `ShowWindow`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// `handoff_brief`: a Job the Context rule told it is past its limit sends its brief, and Fleet raises
/// the handoff card for the person. **Refused unless Fleet asked this Job for one.**
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandoffBrief {
    /// Where the work is, what is open, what the Job holds. The new Job starts from it.
    pub brief: String,
    /// Which Job sends it. **Read only where the connection places no hosted session**, as `ShowWindow`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// `withdraw_window`: a session takes back a walk it showed with `show_window`, so it leaves the
/// person's Needs you list and stops holding the session's pending plan. Showing the page again
/// makes it wait again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WithdrawWindow {
    /// The address the window was shown on, as `show_window` was given it.
    pub url: String,
    /// Which session withdraws it. **Read only where the connection places no hosted session**, as `ShowWindow`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// `withdraw_sketch`: a session takes back a sketch it showed with `show_sketch`, so it leaves the
/// person's Needs you list and its card stops asking. Showing the sketch again makes it wait again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WithdrawSketch {
    /// The title the sketch was shown under.
    pub title: String,
    /// Which session withdraws it. **Read only where the connection places no hosted session**, as `ShowWindow`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// `withdraw_document`: a session takes back a Document it wrote under `.armada/documents/`, so it leaves the
/// person's Needs you list and stops asking. The file stays. A new revision written later asks again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WithdrawDocument {
    /// The page: its path as the Needs you item names it (`document:<path>` reads the same), or the part of it
    /// the Job knows, such as `.armada/documents/lease.html` or `lease.html`, or the page's title.
    pub path: String,
    /// Which session withdraws it. **Read only where the connection places no hosted session**, as `ShowWindow`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// Who put an item on the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaitingSource {
    /// The agent, through `waiting_for`.
    Agent,
    /// Fleet: the agent's question card is open.
    AskCard,
    /// Fleet: a question the agent asked that nobody answered inside the hold, kept for him. Derived on every
    /// read from the thread's ask rows, never kept: id `lapsed:<ask row>#<n>`, the question's place in its ask,
    /// text the question, its options the ask's. Settled by `answer_waiting`, which sends the Job
    /// `Answering your earlier question "<question>": <answer>`, the line the Job page's deck sends.
    LapsedAsk,
    /// Fleet: a walk window the session showed has not been approved.
    Walk,
    /// Fleet: a permission card is open.
    Permission,
    /// Fleet: a question the session asked in its walk window, `ask_in_window`, is unanswered.
    WindowAsk,
    /// Fleet: a draft the session proposed with `propose_draft` waits on the person. Read off its
    /// row as `draft:<row>`; settled by `answer_waiting`.
    Draft,
    /// Fleet: the handoff card a Job's `handoff_brief` raised is not answered. Read off its `handoff`
    /// row as `handoff:<row>`; settled by `answer_waiting` with a `choice`, and Dismiss is Stay.
    Handoff,
    /// Fleet: a sketch the session showed with `show_sketch` is not answered. Derived on every read off
    /// the sketch, never kept: id the sketch's target `sketch:<title>`, text the question it asks, else its title, a `message` act
    /// that opens the Session. Settled by `answer_sketch` on its card, or by dismissing it; answering it
    /// here is refused. Showing it again lifts a dismissal.
    Sketch,
    /// Fleet: the newest revision of a page the Job wrote under `.armada/documents/` is not answered.
    /// Derived on every read off the document, never kept: id `document:<page path>`, text `Approve "<title>"?`, a
    /// `message` act that opens the Job. Settled by `answer_document`, or by dismissing it; answering
    /// it here is refused. A new revision asks again and lifts a dismissal. **A page that asks nothing raises no item**
    /// (the owner, 19 Nov 2026): it is in the thread and his Artifacts. Before then it waited as `read:<page path>`.
    Document,
    /// Fleet: the Session waits on its start card for the person to press Start (`begin_session`).
    /// The item has no reply, since Start is the answer. Since 23.80; every held Session since 25 Oct.
    FirstMessage,
    /// Fleet: the turn ended on a reply whose close asks the person something, and the agent has asked
    /// nothing through a tool. Derived on every read, never kept: id `replied:<turn ended at>`, text the
    /// sentence that asks. A reply that only reports is `SessionStanding::Replied` and no item.
    Replied,
    /// Fleet: `done_since` stands. Derived on every read, never kept: id `done:<done_since>`, text
    /// `Done`, two options, `Yes` (choice 0) and `No` (choice 1), and `done` carrying the goal, what is still open
    /// and the claim's retro. `Yes` ends the Job, once no pull request of it is open where one is. `No`, or words
    /// alone, sends the words to the Job as his message. The agent's `all_done` states it.
    Done,
    /// Fleet: the plan the agent recorded is not approved yet. Derived on every read: id
    /// `plan:<version>`. It is settled by `approve_plan` or `send_plan_changes`.
    Plan,
    /// Fleet: the session's first write found every worktree slot held and it is in the line for one,
    /// and the person has not said whether it waits or Fleet makes a slot. Derived on every read,
    /// never kept: id `slot-choice`, text `Every slot is in use`, an `answer` act, and exactly two
    /// options, `Wait for a slot` (choice 0) and `Add a slot` (choice 1), labels only. Answering
    /// with a `choice` settles it and no message goes to the agent: it was told to end its turn and
    /// is moved in when a slot is granted. A free-text answer is refused. **It also carries the slots
    /// to free** (`holders`, answered by `free_slot`), and while *Add a slot* is under way
    /// `creating_since` and, where it failed, `create_refused`. Choice 1 answers at once: the slot is
    /// made after. A Job's call with no `holders` is two choices and no rows.
    SlotChoice,
    /// Fleet: a bug or feature Job started and its first message did not say how the work is
    /// delivered. Derived on every read from the thread's `delivery` row while it has no choice: id
    /// `delivery`, text `How should this work be delivered?`, an `answer` act, and exactly three
    /// options, `Auto land` (choice 0), `Open PR only` (choice 1) and `Keep local` (choice 2), each
    /// with a description. The `choice` is kept on the row and the agent is told it.
    Delivery,
    /// Fleet: words a person taught open nowhere Fleet could find in this Session's repository. Derived
    /// on every read from the store's question and the mod, while the Words mod has no address for
    /// the repository: id `words:<mod>:<manifest id>`, text `Where does <name> open in <manifest id>?`,
    /// an `answer` act, and an option for each address any Words mod holds (label the address, a
    /// description naming the repositories that use it) then `Other`. A `choice` of an address
    /// writes it to the mod; `Other` takes the `text`, which needs `{match}` where the matched words go.
    /// Asked once for a mod and repository, and dismissing it does not ask again. No message goes to
    /// the agent.
    WordsAddress,
    /// Fleet: a Fleet mod's rule says this notice is a call, so the Session was told it and the person
    /// is asked to look. Derived on every read from the store's call: id `call:<n>`, text the words the
    /// Session was told, a `message` act that opens the Session. Dismissing it settles it and tells the
    /// agent nothing.
    FleetCall,
    /// Fleet: a round of a quiz the Job sent with `quiz` is not answered. Derived on every read from the store,
    /// never kept: id `quiz:<round>`, text `Quiz: <title>, round <n>`, and `quiz` the round as the person answers
    /// it. Settled by `answer_quiz_round`; answering it with `answer_waiting` is refused.
    Quiz,
    /// Fleet: the Job finished, by `all_done` or by its pull request merging, with written project tasks
    /// it was started with, and whether they are done is not said. Derived on every read from the
    /// tasks, never kept in the Job's list: id `task_done:<project>`, one per project, text `Mark <title>
    /// done?` for one task or `Mark the <project> tasks done?` for several, an `answer` act, and exactly
    /// two options, `Mark done` (choice 0) and `Keep open` (choice 1), labels only. Answering with a
    /// `choice` settles every task asked in that project and no message goes to the agent. Not
    /// dismissed. Listed only while the Job is live: the ask stands on the tasks when it ends, and the
    /// Projects tab settles it.
    TaskDone,
    /// Fleet: a watch of the Job ended `not_ours`. Derived on every read from the store's watch: id
    /// `watch_not_ours:<watch id>`, text `<watch>: <parts> failed`, an `answer` act whose `target` is
    /// the watch id, and exactly two options, `Ignore` (choice 0) and `Fix it` (choice 1), labels only.
    /// `Ignore` settles it and tells the agent nothing; `Fix it` sends the agent the part, its
    /// sentence and its link, then settles it. Words alone go to the agent as a message and settle
    /// it. Dismissing settles it. Listed only while the Job is live.
    WatchNotOurs,
    /// Fleet: a Job this one's agent started (`started_to`) is still held on its start card. Derived
    /// from the child: id `start:<child id>`, text `Press Start on "<child title>"`, a `message` act
    /// whose `target` is the child's id. `begin_session` on the child settles it, and so does the
    /// child ending; answering or dismissing it is refused.
    HeldChild,
    /// Fleet no longer raises this: the offers a Job makes with `offer_preview` are served by `get_preview_offers`.
    /// Kept so a client that matches it, and the `preview_offers` table, stay readable.
    PreviewOffer,
    /// Fleet: an act a lifecycle rule of the Job planned is the person's to say first, or it failed
    /// past the rule's retries and the rule says to ask. Kept, never the agent's: id `rule_act:<row>`,
    /// text the act in his words (`Move ARM-41 to In progress`) or, once it failed, what failed, an
    /// `answer` act whose `target` is the id, and exactly two options, `Do it` (choice 0) and `Skip`
    /// (choice 1), labels only; on a failed act choice 0 is `Try again`. `Do it` hands the act to Fleet
    /// to carry out and `Skip` records it skipped; **neither sends the agent a word**. Dismissing it
    /// is Skip. Listed only while the Job is live.
    RuleAct,
    /// Fleet: a page in the Job's browser asks the owner for something, and Bridge told Fleet with
    /// `raise_browser_ask`. Held in memory, never kept: id `browser_ask:<ask_id>`, `ask_id` being
    /// Bridge's tab id, text and options as Bridge sent them, an `answer` act whose `target` is the
    /// id. Answering with a `choice` publishes `browser.ask_answered` with that index and removes
    /// it, and dismissing publishes it with no choice: **the agent is told nothing and is not
    /// woken**. A free-text answer is refused. Gone when `end_browser_ask` names it, when Fleet
    /// restarts, and when no client holds `/events` open.
    BrowserAsk,
    /// Fleet: the Job's `all_done` is held at a gate nothing in the Job can close, and the person can.
    /// Derived on every read, never kept: id `gate:<group id>`, text `"<group title>" waits on <what>`,
    /// an `answer` act whose `target` is the Job's
    /// own id, and exactly two options, `Approve` (choice 0) and `Skip this group` (choice 1), each with
    /// a description of what it does. Listed while a hold stands, nothing in the Job
    /// runs, and the first open gate is one the person can close: an approval of any kind, or Checks no
    /// run has begun. A merge is never his. Only a hold kept before the done card asked him lists one. `Approve` on a `plan_approved`
    /// gate approves the plan; on any other it closes the gate by his word. `Skip this group` closes it
    /// as skipped. Neither sends the agent a word of its own, since the close tells it. Words alone go
    /// to the agent as a message. Gone when the gate closes or the hold clears. Dismissing it is refused.
    Gate,
    /// Fleet: a Job sent a `raise_conflict` and nothing answered it. Derived on every read from the kept ask, never
    /// kept in the Job's list: id `conflict:<a>:<b>`, the two addresses sorted, text what breaks if both land, an
    /// `answer` act whose `target` is the id, and exactly three options, `Tell <sender> to change` (choice 0),
    /// `Tell <other>` (choice 1) and `Hold both` (choice 2). The Job that raised it holds the item. A Job it names
    /// is told his answer, and **no forge is written to**. Dismissing it is refused. Since 14 Nov 2026.
    JobConflict,
    /// Fleet: a Job sent an `ask_held` that Fleet could not answer from what it keeps. Derived on every read from
    /// the kept ask: id `held:<repository>:<pull or branch>`, text `Should "<title>" (#N) land? Asked by <Job>`
    /// (`Should #N land? ...` where no title was kept, `Should <branch> land? ...` for a branch), an
    /// `answer` act whose `target` is the id, and exactly two options, `Land it` (choice 0) and `Hold it`
    /// (choice 1). The Job that asked is told his answer. Dismissing it settles it with no answer and the Job is sent
    /// `held? #N: He dismissed it with no answer.`; the Job may take it back with `withdraw_held`. Since 14 Nov 2026;
    /// dismissable and in words since 16 Nov 2026.
    JobHeld,
    /// Fleet: one or more Ready to try cards in the Job's thread are open. One item for the Job, derived on every
    /// read off its build notes, never kept: id and `artifact` `try:<session_id>`, text `Ready to try`, since the
    /// oldest open card, and a `message` act that opens the Job. Gone once no card is open: each is answered
    /// (`answer_ready_to_try`, or a verdict on its build note), withdrawn, replaced or held by a reminder; back when
    /// a reminder comes due. Answering it here is refused and Approve all passes it by. Dismissing it puts away only the cards open then, so a card offered later raises it again.
    /// Listed only while the Job is live. Since 15 Nov 2026, one per Job since 16 Nov 2026.
    ReadyToTry,
    /// Fleet: a Job sent a `raise_conflict` naming files, so the two Jobs did not agree which lands first. Derived on
    /// every read from the kept clash while it waits, never kept in the Job's list: id `clash:<a>:<b>`, the two addresses sorted, text `Which lands first, "<sender>" or
    /// "<other>"?`, an `answer` act whose `target` is the id, and exactly two options, the sender's title (choice 0)
    /// and the other's (choice 1), each with a description of who waits. **It stands in place of the conflict's
    /// `job_conflict` item**, before his choice and after it, so one ask is one item. His choice is kept as the clash's order,
    /// `ruled` on both Jobs' `clashes`, and both Jobs are told it. The Job that raised it holds the item. Dismissing
    /// it is refused. Listed only while the Job is live. Since 27 Nov 2026.
    ClashOrder,
    /// Fleet: the orchestrator of a sub project called `all_done`, or every Job of the sub project merged or ended. On the
    /// orchestrator's list, derived on every read from the sub project, never kept in the Job's list: id
    /// `goal_met:<sub project id>`, text `Goal met?`, an `answer` act whose `target` is the id, `goal_met` carrying the
    /// goal and the pull requests that landed, and exactly two options, `Agree` (choice 0), which folds the sub project
    /// away, and `Not yet` (choice 1), which keeps it open until the orchestrator next calls `all_done`. **Neither sends
    /// the agent a word.** Dismissing it is refused. Listed only while the Job is live. Since 27 Nov 2026.
    GoalMet,
    /// Fleet: a send of the Job's named a command secret of a Requests environment whose commands the
    /// person has not allowed as they read now. Kept in the store, never the agent's: id
    /// `secret_commands:<n>`, text `Allow the commands <environment>'s secrets run?`, an `answer` act whose
    /// `target` is the id, and exactly two options, `Allow` (choice 0), whose description lists each
    /// command, and `Refuse` (choice 1). The agent is told either answer. `Allow` stands until a command
    /// changes; `Refuse` asks again at the next send. Dismissing it is Refuse. Listed only while the Job
    /// is live. Since 30 Nov 2026.
    SecretCommands,
    /// Fleet: the newest session Job of a UAT round asked to run one of its environment's allowed commands. Kept in the
    /// store, never the agent's: id `uat_command:<n>`, text `Run <name> against <environment>?`, an `answer` act whose
    /// `target` is the id, and exactly two options, `Allow` (choice 0), whose description shows the command, and
    /// `Refuse` (choice 1). `Allow` runs it once in his login shell, logs the change on the round and tells the agent
    /// what it printed; `Refuse` runs nothing and tells the agent. Each run asks again. Dismissing it is Refuse. Listed
    /// only while the Job is live. Since 30 Nov 2026.
    UatCommand,
    /// Fleet: the newest session Job of a UAT round sent its round's environment a request that writes (not `GET`,
    /// `HEAD` or `OPTIONS`) that he has not allowed for this session. Kept in the store, never the agent's: id
    /// `uat_write:<n>`, text `Send <METHOD> <address as written> to <environment> during this session?`, an `answer`
    /// act whose `target` is the id, and exactly two options, `Allow` (choice 0) and `Refuse` (choice 1). `Allow` lets
    /// that request through for the rest of the session; `Refuse` sends nothing and the next send asks again. The
    /// agent is told either answer. Dismissing it is Refuse. Listed only while the Job is live. Since 30 Nov 2026.
    UatWrite,
    /// Fleet: an agent asked Fleet to sign a test account in whose Requests environment names no way for
    /// Fleet to, so the person signs it in once in its own browser profile, which Fleet opened in the
    /// Job's browser. Kept in the store, never the agent's: id `account_sign_in:<n>`, text `Sign
    /// <account> in on <environment>?`, an `answer` act whose `target` is the id, and exactly two
    /// options, `Signed in` (choice 0) and `Skip` (choice 1). The agent is told either answer; only that
    /// account's cases wait meanwhile. Dismissing it is Skip. Listed only while the Job is live. Since
    /// 30 Nov 2026.
    AccountSignIn,
    /// Fleet asks itself, of a repository and in no Job's list: a red main nobody is on, a short disk, a new pull
    /// request. Only ever the row of a `FleetAsk` in `list_to_review`'s `fleet`, answered with `answer_fleet_ask`.
    /// Since 1 Dec 2026.
    FleetAsk,
    /// Fleet: the Job's fix round on what its review tools found left something on one of its pull requests.
    /// Kept in the store and replaced as it changes, never the agent's: id `check_leftovers:<repository>#<number>`,
    /// text `#<number> <title>: <n> left after the Job's fix round`, a `message` act that opens the Job, and
    /// `check_leftovers` the card. Answered on the card with `waive_check_finding`, `send_back_check_finding`,
    /// `rule_on_dispute` and `dismiss_check_finding`, never with `answer_waiting`, and gone once nothing is left.
    /// Dismissing it dismisses each finding on it and tells the Job nothing; a finding a later run leaves raises it
    /// again. On a Job his other Mac holds, the dismissal and a finding's both run on that Mac. Listed only while the
    /// Job is live. Since 2 Dec 2026.
    CheckLeftovers,
    /// Fleet: review checks set to Ask me matched a moment on one of the Job's pull requests and wait for the owner's
    /// OK before any runs. One a pull request, kept in the store and never the agent's: id
    /// `check_ask:<repository>#<number>`, text `Run <names> on #<number> <title>?`, a `message` act that opens the Job,
    /// and `check_ask` the ask. Answered with `run_asked_checks` and `skip_asked_checks`, never with `answer_waiting`.
    /// Dismissing it is refused. A blocking check waiting holds the merge. Listed only while the Job is live. Since 3 Dec 2026.
    CheckAsk,
    /// Fleet: a component the Job proposed with `propose_component` waits on his Approve. Kept in the store, derived on
    /// every read: id `component:<project>/<name>`, text `Approve the <name> component?`, a `message` act that opens the
    /// Job. Answered with `answer_component` on the component's page, never with `answer_waiting`; dismissing it hides it
    /// until the Job proposes it again. Since 5 Dec 2026.
    Component,
}

/// What a Session is doing, read from what happened and never from what the agent said. One answer,
/// for every surface that draws a Session: the Sessions list, the Cockpit's tiles, lanes and calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionStanding {
    /// A turn is running.
    Working,
    /// A turn is running and nothing has happened for the quiet threshold.
    Stuck,
    /// The turn ended on a message of the agent's that only reports, and the person has not answered
    /// since. Under Idle: it is the unread mark, and raises no item. One that asks is an item instead.
    Replied,
    /// Nothing runs and nothing is asked, and nothing that excuses a stop stands. `SessionRecord::stopped` says why.
    Stopped,
    /// The agent said, through `all_done`, that nothing is left, and the person has not answered.
    Done,
    /// Nothing is owed. What a `done` becomes once the person dismisses it.
    Idle,
}

/// Why a Job stopped, read from what Fleet saw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    /// It ended its turn with nothing running and nothing asked, and stopped again after it was told.
    TurnEnded,
    /// As `TurnEnded`, with tasks still open on its list.
    TasksOpen,
    /// Its process ended during a turn and starting it again did not bring it back.
    ProcessGone,
    /// As `ProcessGone`, and the process ended while Fleet was not running.
    FleetDown,
}

/// Where Fleet stands on starting a stopped Job's process again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopRestart {
    /// Nothing to start: its process did not end.
    None,
    Queued,
    Running,
    Failed,
}

/// Where a repair Job stands, once a restart failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopRepair {
    Running,
    Failed,
    /// Fleet is unhealthy, so it started none.
    Held,
}

/// A stretch Fleet was not running.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FleetAway {
    pub from: Instant,
    pub to: Instant,
}

/// A Job that is not running and was not parked: why, since when, and what Fleet is doing about it.
/// **Raises no item**: the mark and, once Fleet has run out of things to try, the call reach the person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionStopped {
    pub reason: StopReason,
    pub at: Instant,
    /// With `tasks_open`: the tasks still open.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tasks: Vec<String>,
    /// With `process_gone`: the last thing the process said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    pub restart: StopRestart,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repair: Option<StopRepair>,
    /// Fleet has run out of things to try: only the person moves it now.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gave_up: bool,
    /// With `fleet_down`: the stretch Fleet was not running.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub down: Option<FleetAway>,
}

/// The repair Fleet is running on a Job, whatever state the Job is in. `said` is Fleet's own words for what
/// broke, such as `a command hung`, so no client spells them. `docs/concepts/session/what-a-job-is-doing.md`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRepairing {
    pub said: String,
    pub since: Instant,
}

/// One thing a session is waiting on the person for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaitingItem {
    /// Stable across updates: the agent's own, or `ask:<call>`, `walk:<url>`, `perm:<call>`,
    /// `window_ask:<row>`, `draft:<row>`, `unsent:<session>`, `done:<done_since>`.
    pub id: String,
    pub text: String,
    /// When it began to wait.
    pub since: Instant,
    pub source: WaitingSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub act: Option<WaitingAct>,
    /// Present only on an `answer` item that has choices.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<WaitingOption>,
    /// An agent item asking for his approval: its options are Fleet's, *Approve* then *Ask for
    /// changes*, and his Approve closes the plan's first open `you_approved` gate. Absent where false.
    #[serde(default, skip_serializing_if = "is_false")]
    pub approves: bool,
    /// The procedure the person follows, in order; its press opens them as steps.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
    /// Where a question asked in the walk window points. Present only on a `window_ask` item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<WindowPlace>,
    /// A `replied` item whose sentence he said is a question (`confirm_waiting`). Absent where he has not.
    #[serde(default, skip_serializing_if = "is_false")]
    pub confirmed: bool,
    /// On a `slot_choice` item only: the slots a Job Fleet hosts holds, longest quiet first, each
    /// with why Free is off where it is. Absent where Fleet has read none yet and where a terminal
    /// or a person holds every slot, and the call then reads as two choices and no rows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holders: Vec<crate::slot_choice::SlotHolder>,
    /// On a `slot_choice` item, when Fleet began making the slot *Add a slot* asked for; on a `walk` item,
    /// when the build of a native walk still building began. While it is present the item stays on the
    /// list for the person to see the wait, and asks for nothing (`acts_now`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creating_since: Option<Instant>,
    /// On a `slot_choice` item only: why the last slot Fleet tried to make was not made. Gone the next
    /// time *Add a slot* is answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub create_refused: Option<String>,
    /// The id of one of the Job's artifacts this item is about, for a client to name and open: an agent's item's
    /// from `WaitingInput::artifact`, and a sketch's, a draft's or a page's own. Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact: Option<String>,
    /// An agent's item only: the first mate's one-line read of it, from `WaitingInput::read`. Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<String>,
    /// An agent's item only: the Jobs it is about, from `WaitingInput::about_jobs`. Absent where it names none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub about_jobs: Vec<SessionId>,
    /// An agent's item only: the feature catalog area it is in, from `WaitingInput::area`. Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    /// On a `goal_met` item only: the sub project's goal and what landed. Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal_met: Option<crate::GoalMet>,
    /// On a `done` item only: the goal, what is still open and where the claim's retro stands. Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<crate::DoneClaim>,
    /// Its place among the Job's open asks, 1 first: the Job's own order from `order_waiting`, else Fleet's
    /// fallback. 0 on a list that is not a Job's open asks, such as the closed ones. `docs/concepts/session/waiting-on-the-person.md`.
    #[serde(default, skip_serializing_if = "is_unplaced")]
    pub order: u32,
    /// Why it stands where it does, one plain sentence: the Job's own, else Fleet's. Empty where `order` is 0.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
    /// On a `quiz` item only: the round to draw. Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quiz: Option<crate::QuizView>,
    /// On a `check_leftovers` item only: what the review tools left on the pull request. Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_leftovers: Option<crate::CheckLeftovers>,
    /// On a `check_ask` item only: the Ask me checks waiting on the pull request. Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_ask: Option<crate::CheckAsk>,
    /// The project's first mate's reading of this ask, from `read_item`, beside the Job's own `read`, `about_jobs` and
    /// `area`, which it never changes. Present only while the item is open. Absent where the first mate gave none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_mate: Option<FirstMateReading>,
}

/// A first mate's reading of one of its Jobs' open asks (`read_item`). The Job's `waiting_for` keeps it on an item whose
/// id stays, and it goes when the item closes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstMateReading {
    /// Its one-line read of the ask. Absent where it gave none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<String>,
    /// The Jobs the ask is about. Absent where it names none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub about_jobs: Vec<SessionId>,
    /// The feature catalog area it judged the ask in. Absent where it named none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    /// When it attached the reading, RFC 3339.
    pub at: String,
}

fn is_unplaced(order: &u32) -> bool {
    *order == 0
}

/// One item as the agent states it. Fleet stamps `since` and `source`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaitingInput {
    pub id: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub act: Option<WaitingAct>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<WaitingOption>,
    /// Asks for his approval: Fleet replaces `options` with *Approve* then *Ask for changes*, and his
    /// Approve closes the plan's first open `you_approved` gate. Absent where false.
    #[serde(default, skip_serializing_if = "is_false")]
    pub approves: bool,
    /// The procedure the person follows, in order; its press opens them as steps.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
    /// One of the Job's artifacts this item is about, by its id or its title. Fleet checks it against what the Job
    /// holds, refuses an unknown one, and keeps the id, so Bridge names the artifact and opens it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact: Option<String>,
    /// For the first mate: its one-line read of the item. Fleet trims it, and a blank one is none. Any Job may pass it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<String>,
    /// For the first mate: the Jobs the item is about. Fleet refuses one it does not know.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub about_jobs: Vec<SessionId>,
    /// For the first mate: the feature catalog area the item is in, its own judgement. Fleet trims it and maps nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
}

/// `waiting_for`: the agent sets the whole list of what it needs from the person. An empty list clears it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetWaitingFor {
    pub items: Vec<WaitingInput>,
    /// Which session. **Read only where the connection places no hosted session**, as `ShowWindow`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// `all_done`: the agent says it has nothing left to work on and it is safe to end the session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllDone {
    /// Which session. **Read only where the connection places no hosted session**, as `SetWaitingFor`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    /// One or two plain sentences on what the Job achieved for its brief. Fleet keeps it with the done
    /// mark as `SessionRecord.done_summary`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// One short line the done card ends on, a fact from the work said with some character. Fleet refuses one that
    /// breaks its rules, by name, and keeps it as `SessionRecord.done_sign_off`. Owner, 3 Dec 2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_off: Option<String>,
}

/// `finish_up`: the agent is finished with its slots, branches and servers, and asks Fleet to give
/// them back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinishUp {
    /// Which session. **Read only where the connection places no hosted session**, as `AllDone`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// What `finish_up` gave back and what it kept.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinishedUp {
    /// The slots released.
    pub released: Vec<u32>,
    /// The local branches deleted, each already in the base.
    pub deleted_branches: Vec<String>,
    /// What stayed, one sentence each, with why.
    pub kept: Vec<String>,
}

/// A follow-up the agent said it keeps for itself, read from the close of a reply and open until it is
/// settled. The same sentence said again is the same one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionLater {
    /// What `settle_later` names it by.
    pub id: String,
    /// As the agent said it.
    pub sentence: String,
    /// When the reply that said it ended.
    pub said_at: Instant,
    /// He said it is a follow-up, with thumbs up (`confirm_later`). Absent where he has not.
    #[serde(default, skip_serializing_if = "is_false")]
    pub confirmed: bool,
}

/// How a follow-up was settled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LaterHow {
    /// The work is done.
    Done,
    /// It is an issue now: `issue` names it.
    Filed,
    /// It will not be done: `reason` says why.
    Dropped,
    /// Refused: nothing takes a Later item over, so the Job settles it itself. Kept so an old body still reads.
    Handed,
}

/// `settle_later`: one open follow-up is settled, by the agent or by the person. Answered with
/// [`LaterSettled`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettleLater {
    /// The `SessionLater::id`.
    pub id: String,
    pub how: LaterHow,
    /// The issue it was filed as, where `how` is `filed`: the forge's number or a tracker's key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue: Option<String>,
    /// Why it was dropped, where `how` is `dropped`. **Required of an agent's call**; the person's Drop needs none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Which session. **Read only where the connection places no hosted session**, as `AllDone`'s is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    /// He pressed thumbs down, Not deferred: the sentence is kept as no follow-up. **Only the person's
    /// call** (no connection places a job) may set it, and only with `how` `dropped`. Absent where false.
    #[serde(default, skip_serializing_if = "is_false")]
    pub misread: bool,
}

/// `confirm_later`: thumbs up on an open follow-up. Its sentence is kept as one, the row stays and
/// reads `confirmed`. The person's call; `session_id` names the Session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfirmLater {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// `defer_later`: the agent keeps one follow-up for itself, as a sentence. Answered with [`LaterDeferred`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeferLater {
    /// What the job will do later, as it would say it.
    pub sentence: String,
    /// Which session. **Read only where the connection places no hosted session**, as `AllDone`'s is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// What `defer_later` answers: the follow-up kept, and the ones open with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaterDeferred {
    pub id: String,
    pub sentence: String,
    pub open: Vec<SessionLater>,
}

/// What `settle_later` answers: the follow-up that was settled and the ones still open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaterSettled {
    pub id: String,
    pub sentence: String,
    pub open: Vec<SessionLater>,
}

/// How the agent is told to settle an item itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaitingMode {
    /// Think it through and decide.
    Best,
    /// Just get it done: finish the work and land it, skipping the formalities.
    Quick,
}

/// `answer_waiting`: the person settles one item. `choice` is an index into the item's `options`, `text`
/// is their own words, and `mode` leaves it to the agent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerWaiting {
    pub session_id: SessionId,
    pub item_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<WaitingMode>,
    /// The person's corrected text for a `draft` item, which approves it with their words. Refused on
    /// an item of any other source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixed: Option<String>,
    /// Pictures and tags that go with `text`, sent to the agent as a message's are.
    #[serde(default, skip_serializing_if = "crate::AnswerExtras::is_empty")]
    pub extras: crate::AnswerExtras,
}

/// `answer_waiting_parts`: the person answers an item by picking parts across its options' pictures, which asks
/// the agent to build a mix of them. A separate act from `answer_waiting`, which takes a whole option or words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerWaitingParts {
    pub session_id: SessionId,
    pub item_id: String,
    /// At least one. Each names an option by its index in the item's `options`, as `choice` does, and one part
    /// of that option's picture by its `name`.
    pub parts_picked: Vec<PartPicked>,
}

/// `dismiss_waiting`: the person drops one item for good. An item the agent stated tells it so;
/// one Fleet derived is only dropped.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DismissWaiting {
    pub session_id: SessionId,
    pub item_id: String,
    /// Why he removed it, sent to the agent after the item where it is non-blank. Absent where he gave none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// He pressed Not a question on an item Fleet read from a reply: its sentence is kept as one that
    /// asks nothing. Refused on an item of any other source. Absent where false.
    #[serde(default, skip_serializing_if = "is_false")]
    pub misread: bool,
}

/// `confirm_waiting`: thumbs up on an item Fleet read from a reply. Its sentence is kept as one that
/// asks, the item stays, and it reads `confirmed` from then on. Refused on an item of any other source.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfirmWaiting {
    pub session_id: SessionId,
    pub item_id: String,
}

/// `done_waiting`: the person did what an agent's item asked of him. The item closes as a dismissed one does,
/// and the Job is sent one turn, `Done: <item text>` and the note on the next line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoneWaiting {
    pub session_id: SessionId,
    pub item_id: String,
    /// What he found or did, such as `2 remain`. Left out or blank, the turn is the line alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// `reopen_waiting`: the person lets an item he closed wait again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReopenWaiting {
    pub session_id: SessionId,
    pub item_id: String,
}

/// An item the person closed, as the Job's record lists it. Fleet kept the item whole when it was closed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClosedWaiting {
    /// The item as Needs you drew it when it was closed. Its `id` is what `reopen_waiting` takes.
    pub item: WaitingItem,
    /// When it was closed.
    pub at: Instant,
    /// What it stood for has ended, so it cannot be reopened: a permission whose call ended, a walk that
    /// was withdrawn, any item of a Job that has ended. The agent's own item is reopenable while the Job
    /// lives. Absent where false.
    #[serde(default, skip_serializing_if = "is_false")]
    pub ended: bool,
}

/// `list_closed_waiting`: the items the person closed from a Job's list, newest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClosedWaitingList {
    pub session_id: SessionId,
    pub closed: Vec<ClosedWaiting>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// One row of the ledger as the wire carries it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    pub kind: String,
    /// The repository a slot or a branch is of; absent where it is of none
    /// Fleet serves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest_id: Option<ManifestId>,
    pub target: String,
    pub state: AttachmentState,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub detail: BTreeMap<String, String>,
    pub since: Instant,
    pub changed_at: Instant,
}

/// One attachment as it stood from `at`, until the next version of the same `(kind, manifest_id,
/// target)` or for good. Not the row `Attachment` carries: that is the latest, this is the history.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachmentVersion {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest_id: Option<ManifestId>,
    pub target: String,
    pub state: AttachmentState,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub detail: BTreeMap<String, String>,
    pub at: Instant,
    /// The thread row id of the person's latest message when this version was written. Fleet works it out:
    /// absent for a version written before there was a message, or before this was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_message: Option<String>,
    /// The plan task in progress when this version was written, absent where none was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_task: Option<String>,
}

/// `get_attachment_history`: every version of everything one session holds, oldest first. Read on
/// demand, never carried on a `SessionRecord`, which is published whole on every change.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachmentHistory {
    pub versions: Vec<AttachmentVersion>,
}

/// A piece of Armada a hosted session's agent came up without.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolMissing {
    /// The `armada` mod was not among the plugins the CLI loaded.
    Mod,
    /// Fleet's door was not among the MCP servers, or not connected.
    Door,
    /// The CLI served no task list tools.
    TaskTools,
}

/// What kind of work a Job's agent left running past its turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunningKind {
    Subagent,
    BackgroundTask,
}

/// One subagent or background task a hosted Job's agent left working past its turn. **A turn
/// `idle` with one of these is not a Job with nothing running**: ending its process takes the work
/// with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunningWork {
    pub kind: RunningKind,
    /// The agent's own id for it: the subagent's agent id or the background task's id. What
    /// `stop_running` names.
    pub id: String,
    /// The process running a background command, where Fleet found the one writing the task's
    /// output. Absent for a subagent, and where none was found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    /// What it is: the subagent's description or the task's own title, else its target.
    pub what: String,
    /// When it began.
    pub since: Instant,
}

/// `stop_running`: stop one subagent or background task of a Job's `running`, by its `id`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StopRunning {
    pub session_id: SessionId,
    /// A `RunningWork.id` of the Job's record.
    pub id: String,
}

/// What `stop_running` did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "how", rename_all = "snake_case")]
pub enum RunningStopped {
    /// Fleet ended the command's process, and what it started: `TERM`, then `KILL` after two seconds.
    Ended { pid: u32, command: String },
    /// Fleet asked the Job's agent to stop it, as only the agent can stop a subagent.
    Asked {},
}

/// What a hosted session's agent lacks of Armada's own, and the CLI version that lacked it. **Never
/// empty**: a session missing nothing carries none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolsMissing {
    /// The harness's own name, so a client names the CLI without spelling it.
    pub harness: String,
    /// The command that updates the CLI, which a client runs in the session's terminal.
    pub update: String,
    pub harness_version: String,
    pub missing: Vec<ToolMissing>,
}

/// One thing, not the person, that keeps a Job open: a fact, never a sentence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HeldOpenBy {
    /// A live watch of the Job, by its name.
    Watch { name: String },
    /// A Job it started that is still running, by its title.
    Job { name: String },
    /// A pull request of its own that is open and whose Checks have not failed.
    PullRequest { number: u64, on: PullRequestWait },
}

/// What an open pull request waits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PullRequestWait {
    /// In the base branch's merge queue.
    Queue,
    /// Auto-merge is on and its Checks have passed or are not yet read.
    AutoMerge,
    /// Its Checks are running; `auto_merge` says it merges once they pass.
    Checks { auto_merge: bool },
}

/// A session and everything it holds. Answered by `report_session`, listed by
/// `list_sessions`, and published whole as `session.changed`, so a client
/// replaces the row rather than patching it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRecord {
    pub id: SessionId,
    /// The id of the paired Mac that holds this Job. **Absent means held by this Mac.**
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mac: Option<String>,
    pub harness: String,
    pub origin: SessionOrigin,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest_id: Option<ManifestId>,
    pub cwd: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub state: SessionState,
    pub started_at: Instant,
    pub last_seen_at: Instant,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_turn_at: Option<Instant>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<Instant>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_reason: Option<String>,
    pub usage: SessionUsage,
    pub attachments: Vec<Attachment>,
    /// What a session Bridge hosts carries beyond a terminal's. Absent on one
    /// a harness reports. Since 23.49.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hosted: Option<crate::hosted_sessions::HostedFacts>,
    /// What a session run in a terminal runs on, once its mod has said. Since 23.53.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminal: Option<TerminalFacts>,
    /// A session run in a terminal whose `armada` mod is older than the one the repository holds,
    /// or reported no version at all. Absent otherwise, and where Fleet cannot read the
    /// repository's. Since 23.62.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mod_out_of_date: bool,
    /// The version its `armada` mod last reported, on a session of either origin. Absent until a mod
    /// has reported one, which is how a session whose mod never loaded is told from one whose mod did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mod_version: Option<String>,
    /// A hosted session whose agent came up without some of its Armada pieces, as Fleet read the CLI's
    /// first line of the process. Absent when nothing is missing, on a session a terminal runs and once
    /// the session ends. Held in memory: a Fleet that restarts has none until the next turn starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools_missing: Option<ToolsMissing>,
    /// The subagents and background tasks a hosted session's agent has working past its turn, with a
    /// live process and inside the hour Fleet gives work that shows nothing. Empty where none is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub running: Vec<RunningWork>,
    /// What the session waits on the person for: the agent's list with Fleet's own items merged in, the
    /// agent's first. Empty for an ended session.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting_for: Vec<WaitingItem>,
    /// What the Job asks that waits on the Job that started it first, and not on the person: a question, a lapsed
    /// question or a plan to approve, while that Job is live and not paused, in no turn the person's own message
    /// began, and not passed up to him. **Never in `waiting_for`**, so no Needs you, count or sound reaches him; the
    /// Job above answers it, approves it or passes it up with `command_started_sessions`. Since 1 Dec 2026.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with_parent: Vec<WaitingItem>,
    /// What a Job in a project whose first mate runs holds for that first mate first, and not for the person: what a
    /// started Job holds for its parent, and the walks, drafts, sketches, documents, previews and done claims it
    /// raises, while it is no older than the hold, not passed up to the person and not raised in reply to his words.
    /// **Never in `waiting_for`**, so no Needs you, count or sound reaches him; the first mate answers it, approves
    /// it or passes it up with `command_started_sessions`, and an item it drops for the hold comes to the person
    /// by itself. Since 2 Dec 2026.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with_first_mate: Vec<WaitingItem>,
    /// When the agent said, through `all_done`, that it has nothing left to work on. Cleared by the
    /// person's next message, by a non-empty `waiting_for`, and by a hosted turn starting again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done_since: Option<Instant>,
    /// What the agent said the Job achieved, given with `all_done`. Stands and clears with `done_since`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done_summary: Option<String>,
    /// The line the agent signed off with, given with `all_done`. Stands and clears with `done_since`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done_sign_off: Option<String>,
    /// A hosted Job's running summary of what it has done, one or two sentences a small model
    /// rewrites when a turn ends and when a call goes to the person. Absent until one is written,
    /// and for a Job run in a terminal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub so_far: Option<String>,
    /// What the Session is doing, derived by Fleet on every read from its turn, its thread and
    /// `done_since`. Absent from a Fleet that predates it, and Bridge then draws the Session as it
    /// drew it before. Since 23.86.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standing: Option<SessionStanding>,
    /// The plan's limit stopped this session, and Fleet wakes it with `Continue` a minute after this
    /// instant, when the limit has reset. Cleared by a turn, a message from the person, the wake
    /// and the session ending. Absent on a session that is not held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_until: Option<Instant>,
    /// The week is ahead of pace and Fleet is holding the notices it would start this Job's turns
    /// with. Cleared when they are told. Absent on a Job that has none held, and on every Job while the
    /// week is on pace. `docs/concepts/machine.md`, *Fleet paces the week*.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pace_held: Option<crate::PaceHeld>,
    /// The person snoozed this Job until this instant. The snooze paused it, and what it raised stays
    /// on it with no push, card, banner or sound until then, when it is resumed. Cleared when the time comes and by
    /// `snooze_session` with no `until`; kept through ending, pausing and a repair. Absent on a Job
    /// that is not snoozed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snoozed_until: Option<Instant>,
    /// The person's one prioritised Job, set and cleared by `prioritise_session`: a loaded machine
    /// runs its builds while other Jobs' wait. At most one live Job carries it; absent on every
    /// other, and on an ended Job.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub prioritised: bool,
    /// What fills the session's context window, as `/context` shows it, from the latest report. Absent
    /// until a mod reports one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_breakdown: Option<crate::context_breakdown::ContextBreakdown>,
    /// The Loadout in brief, from the latest `equipped` and the latest turn's uses. Absent where no
    /// `equipped` was ever reported. The whole of it is `get_session_loadout`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loadout_summary: Option<crate::loadout::LoadoutSummary>,
    /// This Job was started on your words: it may call what only a Job on your words may. Absent
    /// on every other session.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub on_your_words: bool,
    /// A Mod Job, started from Mod for modding Armada itself. Absent on every other session.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub r#mod: bool,
    /// The Job whose panes hold the Custom tab this Mod Job builds, and the tab's id there, as the start carried them. Absent on every other session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_job: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_tab: Option<String>,
    /// A Mod Job started with the aim `instrument`, so it builds an instrument for a bay of the console. Absent on every other session.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mod_of_bay: bool,
    /// A Side Job, started by `start_side_job`: it opens onto its terminal `t1`, and its agent
    /// runs nothing until the person writes. Absent on every other session.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub side_job: bool,
    /// The Operator's own session: one for each project, hosted with no repository, no slot and no Manifest, which
    /// Bridge keeps out of the Jobs list. Absent on every other session.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub operator: bool,
    /// Auto land is on: Fleet turns on the forge's auto-merge for each pull request the Session
    /// holds as it attaches, and off again when this is turned off. Absent is off. Hosted only.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto_land: bool,
    /// What a hosted session is doing, as Fleet's gate saw its tool calls. Absent before the first
    /// call, on a session a terminal runs and once the session ends. Since 14 Oct 2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity: Option<crate::session_activity::SessionActivity>,
    /// What the Session has built, derived by Fleet on every read. Absent for a Session that has done
    /// nothing Fleet observed. `docs/concepts/session.md`, *The build record*.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<crate::session_build::SessionBuild>,
    /// The workflow id the Session runs under. Absent is a custom Session, which is not a default
    /// workflow. Hosted Sessions only. Since 23.91. `docs/concepts/session.md`, *A Session's proposal*.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
    /// What the proposer did for this Session. Absent where it was never asked. Since 23.91.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<SessionProposal>,
    /// The plan the agent recorded, with what Fleet saw of it carried out. Absent until it records
    /// one. `docs/concepts/session.md`, *The plan*.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<crate::session_plan::SessionPlan>,
    /// The latest files the Session and its subagents wrote, newest last, for the Field. Absent
    /// until one is seen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub touches: Vec<crate::session_plan::FileTouch>,
    /// The index of the workflow step the Session is on, read by Fleet from what it observed and never
    /// from the agent's word. Absent for a custom Session, and once the delivering step's pull request
    /// has merged with no step after it. `docs/concepts/session.md`, *The rail*.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow_step: Option<u32>,
    /// The Judge's readings of this Job's artifacts, one per artifact with the latest replacing the one
    /// before, oldest asked first. Absent until a Judge was asked. `docs/practices/protocol/a-job-is-judged-on-demand.md`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub judge_readings: Vec<crate::JudgeReading>,
    /// The items the person closed from `waiting_for`, newest first, each kept whole at the moment he did.
    /// A bounded window. Since 29 Oct 2026.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub closed: Vec<ClosedWaiting>,
    /// His answers to the Job's asks, oldest first: each ask's question, how he answered and his words, apart
    /// from what the Job was told. The thread card of an answered ask draws its answer from here. Since 20 Nov 2026.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<crate::AnsweredAsk>,
    /// Dispatched to wait on another Session and not started: it holds its brief, no slot and no
    /// process until the condition is met. Absent once it has started, and on a Session that never
    /// waited. `docs/concepts/session.md`, *A Session that waits on another*.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits: Option<crate::session_waits::SessionWait>,
    /// The waits after the first, for a Job that waits on several Jobs: it starts when `waits` and each of
    /// these hold. Empty for a Job that waits on one. Since 30 Nov 2026.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also_waits: Vec<crate::session_waits::SessionWait>,
    /// A live Job's wait on another Job: it pauses when its turn ends and is resumed when the condition holds.
    /// Absent on a Job with no such wait. Since 1 Dec 2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_wait: Option<crate::live_waits::LiveWait>,
    /// A Job another Job started, with no wait, that no place was free for: it begins by itself when one frees below
    /// the Job that started it, and holds no slot and no process until then. Absent once it has begun, and on a Job that
    /// never queued. Since 30 Nov 2026.
    #[serde(default, skip_serializing_if = "is_false")]
    pub queued_for_place: bool,
    /// The follow-ups the agent said it keeps for itself, each open until it is settled, oldest first.
    /// `all_done` is refused while any is open.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub later: Vec<SessionLater>,
    /// Everything that is not the person that keeps the Job open, in the order it reads: each live watch
    /// in the order it started, then each of its own pull requests in the queue, set to merge or on its
    /// Checks. Set only once its turn has ended and nothing is in `waiting_for`. Empty otherwise. Not a Needs
    /// you item. `docs/design/fleet-watches-ci-and-deploys-for-a-job.md`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held_open_by: Vec<HeldOpenBy>,
    /// Waiting for a worktree slot: in its repository's line, or its `armada worktree lease` asking.
    /// Absent otherwise. Since 14 Nov 2026, in place of the `slot_choice` item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot_wait: Option<crate::SlotWait>,
    /// Why it stopped, with `standing` `stopped`. Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped: Option<SessionStopped>,
    /// The repair Fleet is running on it now, in any state. Absent while none runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repairing: Option<SessionRepairing>,
    /// When Fleet tells it to carry on, while a stop nothing excuses has not been told about. Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_told_by: Option<Instant>,
    /// When the turn running now began. Absent between turns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_since: Option<Instant>,
    /// The last time Fleet heard anything from the running turn. Absent between turns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_heard_at: Option<Instant>,
    /// How the Job was started, as it stood when its process first ran, so a later change of model,
    /// effort or mode does not rewrite it. Absent for a Job started before Fleet kept it, and for a
    /// terminal session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started: Option<SessionStarted>,
    /// When each step of the workflow began, oldest first. A step the Job went back to appears again.
    /// Empty for a custom Session and for one that has entered no step.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub workflow_visits: Vec<StepVisit>,
    /// The steps the person skipped, by the index `workflow_step` uses, ascending. The rail counts each
    /// one passed. Empty where none is. `skip_session_step`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped_steps: Vec<u32>,
    /// What the step the Job is on waits for, as the rail words it: `Waiting on PR #812: Approved`. One
    /// sentence for each lifecycle end the step lists that has not come, in the order the step lists them.
    /// Empty where the step waits on no lifecycle, and once an end has come. Since 30 Oct 2026.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub workflow_waiting_on: Vec<String>,
    /// The step the Job is on as the column draws it: its tabs, usual time, what ends it, whether it is
    /// stalled, and the steps passed without the Approve they wait on. Absent for a Job that follows no
    /// workflow, one that has ended, and one whose workflow did not resolve. Since 20 Nov 2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow_strip: Option<crate::WorkflowStrip>,
    /// The Job's own copy of its workflow, once a step of it was changed: the steps the rail and the lanes
    /// draw, in place of the ones the repository's definition lists. Also the steps a publish pinned the Job to
    /// (`docs/practices/protocol/protocol-23-97-moving-running-jobs-to-a-new-workflow-version.md`). Absent for a Job with neither.
    /// Since 30 Oct 2026. `change_session_steps`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow_copy: Option<crate::WorkflowSummary>,
    /// What the Job still holds that End job lists: each lifecycle instance neither ended by ending or
    /// handing away the Job nor in an end state of its lifecycle, in the order it was taken on. One
    /// standing in no state is listed too. Set for a live Job only; empty for one that holds nothing and
    /// for one that has ended. Since 9 Nov 2026. `docs/practices/protocol/a-jobs-in-flight-list.md`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub in_flight: Vec<crate::InFlight>,
    /// The state the Job's row in a Jobs list draws: mark, lamp and group, without words. Absent where
    /// Fleet did not read one. Since 9 Nov 2026. `docs/practices/protocol/a-jobs-row-mark.md`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<crate::JobMark>,
    /// The last instant the person was in the Job, as a client told it by `view_session`: when it came on
    /// screen or when it left. Absent where he never was. Since 9 Nov 2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewed_at: Option<Instant>,
    /// Whether Compact is offered on the Job, or off and why, without words. Absent where Fleet did
    /// not read one. Since 9 Nov 2026. `docs/practices/protocol/the-title-bars-views-fleet-reads.md`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compact: Option<crate::CompactOffer>,
    /// The Job's lanes, worked out by Fleet: where it stands in its workflow, what it holds and the lanes
    /// and edges drawn from both. Set for a live Job that holds an instance or follows a workflow; absent
    /// for one that has ended and for one that does neither. Since 11 Nov 2026.
    /// `docs/practices/protocol/a-jobs-lanes-fleet-works-out.md`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lanes: Option<crate::JobLanesView>,
    /// The pull request descriptions this Job proposed that wait on the person, each with the pull
    /// request it is for. A `draft` row finds its pull request here by `draft`, and a `pr` row its
    /// draft by repository and number. Empty where none waits. Since 12 Nov 2026.
    /// `docs/practices/protocol/a-draft-names-the-pull-request-it-describes.md`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pull_request_drafts: Vec<crate::PullRequestDraft>,
    /// Each tracker item the Job waits on because another holds it, in the item's order. Empty where it
    /// waits on none. Since 14 Nov 2026. `docs/practices/protocol/a-jobs-wait-on-a-held-item.md`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claim_waits: Vec<ClaimWait>,
    /// Each clash this Job is one of two in: files both write, raised with `raise_conflict` or settled with
    /// `settle_clash`, the same on the other Job's record. Empty where it has none. Since 27 Nov 2026.
    /// `docs/concepts/fleet.md`, *Claims a Job holds*.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clashes: Vec<crate::JobClash>,
    /// Whether the Job holds claims its project's store has not taken yet, because the store did not
    /// answer. Fleet sends them when it does. Absent where all are sent. Since 14 Nov 2026.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub claims_unsent: bool,
    /// Whether a reply of the Job's answers a question of his that he has not read yet, for the dot on the Job's row.
    /// `list_job_questions` names which. Absent where none waits. Since 17 Nov 2026. `docs/concepts/job-story.md`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub answer_unread: bool,
    /// The features the Job writes to now: each feature of a library it filed a written file under, once, in the library's
    /// order, while it is live and holds a slot. The Jobs list groups by feature and by area from these. Empty for a Job that
    /// writes to none and for one that has ended. Since 27 Nov 2026.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<SessionFeature>,
}

impl SessionRecord {
    /// Every wait it holds before it starts: the first, then the others.
    pub fn all_waits(&self) -> impl Iterator<Item = &crate::session_waits::SessionWait> {
        self.waits.iter().chain(self.also_waits.iter())
    }
}

/// A feature a Job writes to, with enough of its library to draw its heading and its area's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionFeature {
    /// The project whose library holds it, by id.
    pub project: String,
    pub slug: String,
    pub title: String,
    /// The slug of its area, and the area's title.
    pub area: String,
    pub area_title: String,
    /// Its area's place in the library and its own place in the area, so headings stand in the library's order.
    pub area_place: u32,
    pub place: u32,
}

/// A tracker item a Job waits on: another Job holds its claim in the project's store, or a person is
/// its assignee in beads. Or a failing test another Job is fixing, which threw its pull request out
/// of the merge queue. The Job's wait line. Since 14 Nov 2026.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaimWait {
    /// The item as its tracker names it: `armada-zasx.3`, `12`.
    pub item: String,
    /// The person holding it: the holding Job's forge login, or the assignee in beads. Empty where the
    /// store named none.
    pub holder: String,
    /// The holding Job's Mac. Absent for a person in beads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    /// The holding Job's title. Absent for a person in beads, and for a Job with none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Whether the holding Job is one of this Mac's, so its Mac is the one the person is on. Absent where it is
    /// not, and for a person in beads. Since 14 Nov 2026.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub this_mac: bool,
    /// The holding Job's id on its Mac, which opens it where `this_mac`. Absent for a person in beads and
    /// where main's own fix ends the wait. Since 14 Nov 2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<String>,
    /// When the wait began.
    pub since: Instant,
    /// What ends the wait.
    pub ends: ClaimWaitEnds,
}

/// What ends a wait on a held item. Either way the Job is woken to carry on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClaimWaitEnds {
    /// The other Job's claim ends: it closes the item, drops it, or its Mac stops renewing for 30 minutes.
    ClaimEnds,
    /// The person is no longer the item's assignee in beads.
    Unassigned,
    /// A failing test's fix merges and main is green, or main's own red is fixed: the pull request the
    /// merge queue threw out is queued again. `item` is the test, and `holder` is empty while main is red.
    FixMerges,
}

/// How a Job was started. Every part is absent where it was not set then.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionStarted {
    /// The workflow's name as it read then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
    /// The landing chosen by then. A Job that is asked later has none here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery: Option<crate::session_delivery::DeliveryChoice>,
    /// The model it ran on, the machine's own where none was picked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<crate::hosted_sessions::SessionMode>,
    /// The Job that started it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<crate::session_starts::SessionLink>,
}

/// The time a workflow step began.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepVisit {
    /// The step's index in the workflow.
    pub step: u32,
    pub since: Instant,
}

/// A value of a Session the proposer can pick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposedField {
    Title,
    Workflow,
    Model,
    Effort,
}

impl ProposedField {
    /// The spelling Fleet keeps a list of them under.
    pub fn as_wire(self) -> &'static str {
        match self {
            ProposedField::Title => "title",
            ProposedField::Workflow => "workflow",
            ProposedField::Model => "model",
            ProposedField::Effort => "effort",
        }
    }

    pub fn from_wire(spelling: &str) -> Option<ProposedField> {
        [
            ProposedField::Title,
            ProposedField::Workflow,
            ProposedField::Model,
            ProposedField::Effort,
        ]
        .into_iter()
        .find(|field| field.as_wire() == spelling)
    }
}

/// The proposer's part in a Session. **Per field, and cleared by the person's own change**: a
/// field in `picked` is a value the proposer chose and nobody has touched since, so Bridge marks
/// it "Picked by the proposer"; changing it in a panel takes it out of the list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionProposal {
    /// The call is out. The Session exists and its process has not started, and Fleet starts it on
    /// the answer. Held in memory: a Fleet that restarts reads nothing as reading.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reading: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picked: Vec<ProposedField>,
}

/// `list_sessions`: the most recently seen first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionList {
    pub sessions: Vec<SessionRecord>,
}

/// One holder of what `who_owns` was asked about, and its row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ownership {
    pub holder: Holder,
    pub attachment: Attachment,
    /// The holder's title, where it is a session that has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// `who_owns`: every holder of the thing asked about, those still holding it
/// first. **Empty is an answer**: nothing the ledger knows holds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Owners {
    pub holders: Vec<Ownership>,
}

/// `claim_pull_request`: a Session takes an open pull request nobody holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaimPullRequest {
    pub number: u64,
    /// Which session claims it. **Read only where the connection places no hosted session and no
    /// Drone**, as `ShowWindow::session_id` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// `take_main_red`: a Session takes a repository's red main, so no Job on another machine is
/// handed it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakeMainRed {
    /// Which session takes it. **Read only where the connection places no hosted session**, as
    /// `ClaimPullRequest::session_id` is. The red is the one in the session's own repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    /// Replace another machine's claim on the red with this session's. Asked for, never
    /// assumed: the call follows a refusal that named the holder.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub take_over: bool,
}

/// What `take_main_red` answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MainRedTaken {
    /// The repository, as `get_merge_lines` names it.
    pub root: String,
    /// Whether a claim was written to the central store. `false` where the repository's
    /// *Pull request owners* switch is off or the machine is signed out: nothing was written
    /// and no other machine will be told.
    pub claimed: bool,
}

/// `call_test_flaky`: a Job Fleet told its change reaches a test that threw its pull request out of
/// the merge queue says the test is flaky instead, with the log line that shows it. Fleet then claims
/// the test, starts the one Job that fixes it, and queues the pull request again when that fix
/// merges. Since 14 Nov 2026.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallTestFlaky {
    /// Which session calls it. **Read only where the connection places no hosted session**, as
    /// `TakeMainRed::session_id` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    /// The test, as Fleet named it when it asked.
    pub test: String,
    /// The line of the failing run's log that shows the test is flaky and not broken by the change.
    pub log_line: String,
}

/// What `call_test_flaky` answers: the pull request that waits, and what Fleet did, in the words it
/// tells the Job.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestCalledFlaky {
    pub pull: u64,
    pub said: String,
}

/// What `claim_pull_request` answers: the pull request now held, and by whom.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullRequestClaimed {
    pub number: u64,
    pub branch: String,
    pub url: String,
    /// The Session's id.
    pub holder_id: String,
    /// Auto land is on for the Session and the forge would not turn on auto-merge: its words. The
    /// claim stands. Absent where Auto land is off or the forge took it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_merge_refused: Option<String>,
}
