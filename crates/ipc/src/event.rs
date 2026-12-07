//! What travels the socket: the resync, the events, and the admission that
//! events were dropped.
//!
//! **`docs/practices/protocol.md`, *The first socket*, owns the decisions here**
//! — why a reconnection resyncs rather than replays, what a resync can and
//! cannot rebuild, why the stream is global with no subscription, and why an
//! unproduced kind is not stubbed.
//!
//! One `#[serde(tag = "kind")]` enum is the closed set a rule compares against
//! `operations/` row by row, so a split would assemble that roster from two
//! places.

use serde::{Deserialize, Serialize};

use crate::act_failed::ActFailed;
use crate::asides::Aside;
use crate::story::StoryChanged;
use crate::thought::WordsSent;
use crate::hosted_sessions::{SessionRowChanged, SessionSubagentChanged};
use crate::merge_line::MergeLines;
use crate::mods::ModList;
use crate::preview::{BuildNotes, PreviewOffers};
use crate::protocol_id::ProtocolId;
use crate::reading::ManifestReading;
use crate::review_runs::ReviewRun;
use crate::rehearsal::CheckoutRunRecord;
use crate::repositories::RepositoryList;
use crate::app_runs::AppRun;
use crate::servers::ServerState;
use crate::settings::SettingsList;
use crate::model_downshift::ModelDownshiftState;
use crate::mac_acts::QueuedList;
use crate::projects::Projects;
use crate::agent_sign_in::AgentSignIn;
use crate::plan_usage::PlanUsage;
use crate::timeline::TimelineAppended;
use crate::autopilot::Autopilot;
use crate::autopilot_decisions::AutopilotDecisions;
use crate::watches::WatchList;
use crate::bug_reports::BugReports;
use crate::job_copy::KeepDraftsChanged;
use crate::lifecycles::JobLifecycles;
use crate::merge_line_view::MergeLineViews;
use crate::clashes::AllWriteClashes;
use crate::standing_calls::CallsChanged;
use crate::job_thread::{JobThreadChanged, JobThreadTail};
use crate::sessions::{SessionId, SessionRecord};
use crate::studio::{Studio, StudioDeleted, StudioJobActed};
use crate::terminals::JobTerminal;
use crate::job_browser::{BrowserAskAnswered, BrowserRequest};

/// A position in the stream. Monotonic, assigned by Fleet, never reused.
///
/// It orders messages and lets a client see a gap for itself. It is **not** a
/// resume token: a reconnection resyncs to current state, and nothing accepts a
/// cursor back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Cursor(u64);

impl Cursor {
    pub fn at(position: u64) -> Self {
        Cursor(position)
    }
    pub fn position(&self) -> u64 {
        self.0
    }
}

/// One message from Fleet to a connected client.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "message", rename_all = "snake_case")]
pub enum StreamMessage {
    /// The first message on every connection, and the message after a drop.
    Resync(Resync),
    Event(Delivered),
    /// The bound was reached and the oldest were dropped. **Always followed by
    /// a resync**, because a client that knows only the count cannot repair
    /// what it holds — and a client that believes its history is complete when
    /// it is not renders a Board that is quietly wrong.
    Missed(Missed),
}

/// Current state, whole.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resync {
    /// Restated on the stream so a client that reached the socket without
    /// reading the runtime file still learns what it is talking to.
    pub protocol_id: ProtocolId,
    /// The position this state is current as of. The next `Event` carries a
    /// later one.
    pub cursor: Cursor,
}

/// One event, at its position.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Delivered {
    pub cursor: Cursor,
    pub event: Event,
}

/// How many events the client will never see.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Missed {
    pub dropped: u64,
}

/// `session.removed`: the Job row a client holds by `session_id` is gone, so it drops the row. **Only ever
/// a row held from another Mac**; this Mac's own Jobs end and stay listed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRemoved {
    pub session_id: SessionId,
}

/// An unsolicited push. The `kind` is the dotted name `operations/` keys it
/// under, so a rule can compare the two without a mapping in between.
///
/// Not `Eq`: `act.failed` carries a `WireError`, whose field values include a float.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Event {
    #[serde(rename = "manifest.reread")]
    ManifestReread(ManifestReading),
    // A person's run in the main checkout ended.
    #[serde(rename = "checkout_run.finished")]
    CheckoutRunFinished(CheckoutRunRecord),
    // A server's three lifecycle facts, each carrying the instance whole so a
    // row is replaced rather than patched. Its output is `observe_server`'s.
    #[serde(rename = "server.starting")]
    ServerStarting(ServerState),
    #[serde(rename = "server.serving")]
    ServerServing(ServerState),
    #[serde(rename = "server.exited")]
    ServerExited(ServerState),
    // A run after any of its servers' three facts, whole, so a row is replaced rather than patched.
    #[serde(rename = "app_run.changed")]
    AppRunChanged(AppRun),
    // The list `list_repositories` answers, whole, whenever it changes.
    #[serde(rename = "repositories.changed")]
    RepositoriesChanged(RepositoryList),
    // What `get_merge_lines` answers, whole, whenever a line moved on disk.
    #[serde(rename = "merge_lines.changed")]
    MergeLinesChanged(MergeLines),
    // Every merge line as a screen draws it, whole, after anything it is read from changed.
    #[serde(rename = "merge_line_view.changed")]
    MergeLineViewChanged(MergeLineViews),
    // Every standing write clash of every served repository, whole, when the set moved.
    #[serde(rename = "write_clashes.changed")]
    WriteClashesChanged(AllWriteClashes),
    // What `get_preview_offers` answers, whole, when an offer or the Refresh row moved.
    #[serde(rename = "preview_offers.changed")]
    PreviewOffersChanged(PreviewOffers),
    // What `get_build_notes` answers, whole, when a note was marked looked at, a held note's Job ended, or the
    // running build changed.
    #[serde(rename = "build_notes.changed")]
    BuildNotesChanged(BuildNotes),
    // One aside after its answer grew or it ended or was told, whole, so a client replaces the one it holds by `aside_id`.
    #[serde(rename = "session.aside")]
    SessionAside(Aside),
    // A Job's sorting, asks or story moved: the Job it names, for a client to read again.
    #[serde(rename = "session.story")]
    SessionStory(StoryChanged),
    // What calls the person, whole, and the news since the last one: when the list or the news moved.
    #[serde(rename = "calls.changed")]
    CallsChanged(CallsChanged),
    // The mods on this machine, whole, whenever one was added, changed or switched.
    #[serde(rename = "mods.changed")]
    ModsChanged(ModList),
    // settings.json, whole, after a save or a hand edit — or a refusal of one.
    #[serde(rename = "settings.changed")]
    SettingsChanged(SettingsList),
    // A Studio after any write to it, whole, so an open whiteboard replaces what it holds. `#1285`.
    #[serde(rename = "studio.changed")]
    StudioChanged(Studio),
    #[serde(rename = "studio.deleted")]
    StudioDeleted(StudioDeleted),
    // A Job on your words acting on a Studio, as its own kind beside the `studio.changed` the
    // same write publishes. `#1288`.
    #[serde(rename = "studio.job_acted")]
    StudioJobActed(StudioJobActed),
    // A person's words were sent to a running Job.
    #[serde(rename = "operator.words_sent")]
    WordsSent(WordsSent),
    // A session after any fact about it, whole, so a client replaces the row it
    // holds. `docs/concepts/session.md`.
    #[serde(rename = "session.changed")]
    SessionChanged(SessionRecord),
    // Something in the map of the Jobs a Job started may have moved: the Job it names, for a client to read `get_job_map` again.
    #[serde(rename = "job_map.changed")]
    JobMapChanged(crate::JobMapChanged),
    // One Job's graphs, whole, and the rows its feeds took since the last, after a show, a withdraw or a
    // read. `docs/practices/protocol/a-job-shows-a-live-graph.md`.
    #[serde(rename = "graphs.changed")]
    GraphsChanged(crate::GraphsChanged),
    // A new reading of the machine, or a change to a limit, with the gate after it. `docs/concepts/vitals.md`.
    #[serde(rename = "vitals.changed")]
    VitalsChanged(crate::VitalsChanged),
    // One row of a hosted session's thread, appended or replaced by its id. Since 23.49.
    #[serde(rename = "session.row")]
    SessionRow(SessionRowChanged),
    // A subagent's own thread moved, for a client holding it to read `get_session_subagent` again.
    #[serde(rename = "session.subagent")]
    SessionSubagent(SessionSubagentChanged),
    // A row held from another Mac went: that Mac left it out of its rows, or was forgotten.
    #[serde(rename = "session.removed")]
    SessionRemoved(SessionRemoved),
    // A Job's For you moved: read `get_for_you` for it again. `docs/practices/protocol/for-you.md`.
    #[serde(rename = "session.for_you")]
    SessionForYou(crate::ForYouChanged),
    // A Job's shell opened or ended, whoever opened or ended it. Its output is
    // `observe_session_run`'s, on the run id these carry.
    #[serde(rename = "terminal.opened")]
    TerminalOpened(JobTerminal),
    #[serde(rename = "terminal.exited")]
    TerminalExited(JobTerminal),
    // An agent's `show_terminal`: Bridge brings this tab to the front without moving the person.
    #[serde(rename = "terminal.shown")]
    TerminalShown(JobTerminal),
    // An agent's act on its Job browser, held by Fleet until Bridge answers it by `request_id`.
    #[serde(rename = "browser.request")]
    BrowserRequest(BrowserRequest),
    // The owner answered or dismissed a page's ask in Needs you, for Bridge to settle in the tab.
    #[serde(rename = "browser.ask_answered")]
    BrowserAskAnswered(BrowserAskAnswered),
    // A repository's Autopilot (#2092), after any change to it, whole.
    #[serde(rename = "autopilot.changed")]
    AutopilotChanged(Autopilot),
    // The answers a running Autopilot gave and the person has not reviewed, whole.
    #[serde(rename = "autopilot.decisions_changed")]
    AutopilotDecisionsChanged(AutopilotDecisions),
    // The plan's windows after a session read them moving, whole. `docs/concepts/machine.md`.
    #[serde(rename = "plan_usage.changed")]
    PlanUsageChanged(PlanUsage),
    // The default model's step down after any change to it, whole. `docs/concepts/machine.md`, *Quota*.
    #[serde(rename = "model_downshift.changed")]
    ModelDownshiftChanged(ModelDownshiftState),
    // His projects after any write to one, and the tasks in none, whole, as `list_projects` answers them.
    // `docs/practices/protocol/projects.md`.
    #[serde(rename = "projects.changed")]
    ProjectsChanged(Projects),
    // The acts waiting for a Mac that could not be reached, every Mac's, whole, after one was kept, sent, refused or taken back.
    // `docs/practices/protocol/his-other-macs-fleets-half.md`.
    #[serde(rename = "queued.changed")]
    QueuedChanged(QueuedList),
    // This Mac's Kit, or how it stands against a linked Mac, changed: Bridge reads `get_kit_link` again, and a linked
    // Mac reads `share_kit` again. `docs/concepts/kit.md`, *Over the Mac link*.
    #[serde(rename = "kit.changed")]
    KitChanged(crate::KitChanged),
    // A save of the Cockpit home's layout was made on this Mac: a linked Mac reads `share_home_layout` again.
    #[serde(rename = "home_layout.changed")]
    HomeLayoutChanged(crate::HomeLayoutChanged),
    // The agents' account signed out or in, or its sign-in started or ended, whole.
    // `docs/concepts/session/a-job-whose-sign-in-expired.md`.
    #[serde(rename = "agent_sign_in.changed")]
    AgentSignInChanged(AgentSignIn),
    // A harness Fleet installs and signs in moved: an install or sign-in started or ended, whole.
    // `docs/practices/protocol/a-harness-installed-and-signed-in.md`.
    #[serde(rename = "harness_setup.changed")]
    HarnessSetupChanged(crate::HarnessSetup),
    // A run of an agent about one pull request moved: queued, running, done or failed, whole.
    // `docs/concepts/pull-review.md`, *Agent runs*.
    #[serde(rename = "review_run.changed")]
    ReviewRunChanged { run: ReviewRun },
    // The read of the forge behind kept Reviews lists ended: the fresh lists whole, or why it did not give them.
    // `docs/practices/protocol.md`, *The Reviews tab*.
    #[serde(rename = "review_lists.changed")]
    ReviewListsChanged(crate::pull_reviews::ReviewListsChanged),
    // A place held up for a walk of a pull request moved: checking out, starting, ready, failed or
    // closed, whole. `docs/concepts/pull-review.md`, *Walk*.
    #[serde(rename = "review_walk.changed")]
    ReviewWalkChanged { walk: crate::review_walks::ReviewWalk },
    // A Job's watches after any change to one, whole, as `list_watches` answers them: a start, a
    // reading, a weighing, a stop or an end. `docs/design/fleet-watches-ci-and-deploys-for-a-job.md`.
    #[serde(rename = "watches.changed")]
    WatchesChanged(WatchList),
    // The bug reports agents made of Armada, every one on this Mac, whole, after one was made, kept or dropped.
    #[serde(rename = "bug_reports.changed")]
    BugReportsChanged(BugReports),
    // What a Job holds and where it stands, whole, after an instance was taken on or moved.
    #[serde(rename = "job_lifecycles.changed")]
    JobLifecyclesChanged(JobLifecycles),
    // What changed in a Job's thread as Fleet folds it: the items from `from` to the end, and the head.
    #[serde(rename = "job_thread.tail")]
    JobThreadTail(JobThreadTail),
    // A change reached back further than a tail carries: a client that holds the item reads its window again.
    #[serde(rename = "job_thread.changed")]
    JobThreadChanged(JobThreadChanged),
    // A rule or a lifecycle a Job kept for every Job was begun, approved or dismissed in a repository, with the repository alone.
    #[serde(rename = "keep_drafts.changed")]
    KeepDraftsChanged(KeepDraftsChanged),
    // Fleet raised, settled or closed one of its own asks: a client that draws To review reads `list_to_review` again.
    // `docs/practices/protocol/fleet-asks-in-to-review.md`.
    #[serde(rename = "fleet_asks.changed")]
    FleetAsksChanged,
    // One entry Fleet just kept for the timeline. Since 23.82.
    #[serde(rename = "timeline.appended")]
    TimelineAppended(TimelineAppended),
    // One step of a project's librarian run started or ended. `docs/concepts/feature-catalog.md`, *Librarian*.
    #[serde(rename = "librarian.step")]
    LibrarianStep(crate::LibrarianStepMoved),
    // A note sent to a feature's Jobs went to one: the first to claim it, or the one Fleet gave it to.
    #[serde(rename = "note.claimed")]
    NoteClaimed(crate::NoteClaimed),
    // A background act failed after its request was answered, so the refusal rides the stream.
    #[serde(rename = "act.failed")]
    ActFailed(ActFailed),
}

impl Event {
    /// The dotted name this publishes under — `operations/`'s own key.
    ///
    /// **Read out of the serialisation, never matched.** A `match` here would
    /// be a second spelling of the `#[serde(rename)]` lines above, and the two
    /// would disagree the first kind somebody added to one of them.
    pub fn kind(&self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|value| value.get("kind")?.as_str().map(str::to_string))
            // Unreachable: the enum is externally tagged with `kind` and every
            // variant's body is a struct. Answered rather than panicked,
            // because this runs on the publish path of every event.
            .unwrap_or_default()
    }

    /// The Manifest this event's body names, where it names one: at its top
    /// level, read out of the serialisation for [`Event::kind`]'s reason, or
    /// inside the one record a kind carries whole.
    pub fn about(&self) -> Option<String> {
        let inside = match self {
            Event::ReviewRunChanged { run } => Some(&run.manifest_id),
            Event::ReviewWalkChanged { walk } => Some(&walk.manifest_id),
            Event::TimelineAppended(appended) => appended.event.manifest_id.as_ref(),
            _ => {
                let value = serde_json::to_value(self).ok()?;
                return value.get("manifest_id")?.as_str().map(str::to_string);
            }
        };
        inside.map(|manifest_id| manifest_id.as_str().to_string())
    }

    /// Whose this event is, for a count scoped to one repository.
    /// `docs/practices/protocol.md`, *Whose an event is*.
    pub fn reach(&self) -> EventReach {
        if self.is_the_machines() {
            return EventReach::Machine;
        }
        if let Some(manifest) = self.about() {
            return EventReach::Manifest(manifest);
        }
        serde_json::to_value(self)
            .ok()
            .and_then(|value| value.get("session_id")?.as_str().map(str::to_string))
            .map_or(EventReach::Unsaid, EventReach::Session)
    }

    /// The kinds about the machine and no repository's work. **Declared, never
    /// inferred**: a kind left off this list is one repository's.
    fn is_the_machines(&self) -> bool {
        matches!(
            self,
            Event::ModsChanged(_)
                | Event::SettingsChanged(_)
                | Event::VitalsChanged(_)
                | Event::PlanUsageChanged(_)
                | Event::ModelDownshiftChanged(_)
                | Event::KitChanged(_)
                | Event::HomeLayoutChanged(_)
                | Event::AgentSignInChanged(_)
                | Event::HarnessSetupChanged(_)
        )
    }
}

/// Whose an event is, for a count scoped to one repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventReach {
    /// The machine's, which every repository's caller counts.
    Machine,
    /// The work of the Manifest named, counted for that repository's caller alone.
    Manifest(String),
    /// One Job's, named by its session id alone: counted for the Manifest that Job's
    /// `session.changed` names. `armada-fm4j`.
    Session(String),
    /// Some repository's work with nothing in its body to say whose. **Left
    /// out of every scoped count, and where a kind added later falls**, so a
    /// new kind cannot show one repository's activity to another.
    Unsaid,
}
