//! What `api` needs from the daemon, and the refusals it may answer with.
//!
//! # These traits are the reason `api` does not depend on `fleet`
//!
//! They are stated here, where the transport is, and implemented over there,
//! where the Jobs are. `cargo tree -p api` names no `fleet`, and the daemon
//! core stays drivable in a test with **no socket, no port and no process** —
//! a fake implements the three and the same router serves it.
//!
//! # It speaks DTOs, not Jobs
//!
//! Every signature in the three modules below is `ipc` vocabulary. That is
//! where the redaction sits: Fleet converts at this boundary, so a field added
//! to `core_model::Job` reaches the wire only when somebody writes the line
//! that puts it there. `api` never sees a domain type, and nothing in this
//! crate can leak one.
//!
//! # Three, and the line is not a line count
//!
//! A query decodes no body, answers no 201 and has no refusal meaning the
//! machine would not admit a move; a command is the opposite of all three; a
//! tool's caller is a Drone rather than Bridge and its refusal carries no
//! status code at all. `crate::queries`, `crate::commands` and `crate::mcp`
//! drew that line through the transport, and the trait was the one place in
//! this crate that did not follow it. Each module below states its own half.

mod accounts;
mod asides;
mod story;
mod admitting;
mod judge;
mod app_runs;
mod authoring;
mod clashing;
mod commands;
mod features;
mod conversing;
mod hosted_sessions;
mod lifecycles;
mod issues;
mod logbook;
mod margins;
mod teaching;
mod standing_rules;
mod mods;
mod other_macs;
mod projects;
mod project_boards;
mod pull_request_panel;
mod pull_requests;
mod queries;
mod rehearsing;
mod requests;
mod retros;
mod sessions;
mod settings;
mod shared_home;
mod studios;
mod watches;
mod graphs;

pub use accounts::Accounts;
pub use asides::Asides;
pub use story::Story;
pub use admitting::{offerable, operator_rows, Admitting, WordsReach, Redirector, Steerer};
pub use authoring::Authoring;
pub use clashing::Clashing;
pub use commands::Commands;
pub use features::Features;
pub use conversing::Conversations;
pub use hosted_sessions::{HostedSessions, SealedPage, StoredFile};
pub use sessions::ShownFile;
pub use issues::{Autopilots, Issues};
pub use lifecycles::Lifecycles;
pub use logbook::Logbook;
pub use margins::Margins;
pub use teaching::Teaching;
pub use standing_rules::StandingRulesKept;
pub use mods::Mods;
pub use other_macs::{ActAnswered, ActBegun, ActTurn, OtherMacs, TerminalShared, CONVERSATION_PIECE};
pub use projects::Projects;
pub use project_boards::ProjectBoards;
pub use pull_request_panel::PullRequestPanel;
pub use pull_requests::PullRequests;
pub use queries::Queries;
pub use rehearsing::Rehearsing;
pub use requests::{Requests, RunsAsked};
pub use retros::Retros;
pub use sessions::Sessions;
pub use settings::Settings;
pub use shared_home::SharedHome;
pub use judge::JudgeReadings;
pub use app_runs::AppRuns;
pub use studios::Studios;
pub use watches::Watches;
pub use graphs::Graphs;

// The twins `#[twin]` writes, one beside each trait.
pub use accounts::DynAccounts;
pub use admitting::DynAdmitting;
pub use app_runs::DynAppRuns;
pub use asides::DynAsides;
pub use authoring::DynAuthoring;
pub use clashing::DynClashing;
pub use commands::DynCommands;
pub use conversing::DynConversations;
pub use features::DynFeatures;
pub use graphs::DynGraphs;
pub use hosted_sessions::DynHostedSessions;
pub use issues::{DynIssues, DynAutopilots};
pub use judge::DynJudgeReadings;
pub use lifecycles::DynLifecycles;
pub use logbook::DynLogbook;
pub use margins::DynMargins;
pub use mods::DynMods;
pub use other_macs::DynOtherMacs;
pub use projects::DynProjects;
pub use project_boards::DynProjectBoards;
pub use pull_request_panel::DynPullRequestPanel;
pub use pull_requests::DynPullRequests;
pub use queries::DynQueries;
pub use rehearsing::DynRehearsing;
pub use requests::DynRequests;
pub use retros::DynRetros;
pub use sessions::DynSessions;
pub use settings::DynSettings;
pub use shared_home::DynSharedHome;
pub use story::DynStory;
pub use studios::DynStudios;
pub use teaching::DynTeaching;
pub use standing_rules::DynStandingRulesKept;
pub use watches::DynWatches;

use ipc::WireError;

/// A daemon that answers all three surfaces.
///
/// **The name of the whole seam, and it has no method of its own.** It is what
/// [`Served`](crate::Served)'s constructors and the composition root take, because a
/// process serving the listener holds something that must answer everything. A
/// handler reaches one surface through [`Served`](crate::Served)'s accessor for it,
/// such as `served.queries()`, so a read that reached for a command names
/// `commands()` at the call. There is no accessor to the whole daemon.
///
/// **One spelling, not two.** The blanket implementation below means a type
/// implements the three and gets this free — `impl Daemon for` anything is not
/// something that compiles, so which of the two to write cannot be asked.
///
/// # Why events are not a fourth
///
/// They would have no method to declare. Fleet *publishes* into a
/// [`Broadcaster`](crate::Broadcaster) this crate hands it, so that call runs
/// from the daemon into the transport rather than the other way, which is the
/// only direction a trait here describes. What the socket asks the daemon for
/// is `list_jobs`, for the resync it opens with, and that is an ordinary read
/// behind a [`Queries`] bound; `get_job_events` is a history read and is a
/// query for the same reason.
///
/// # Why a conversation is a fourth
///
/// [`Conversations`] is whole on its own and is the part `#73` keeps movable,
/// so its module argues it rather than this one.
///
/// # Why who opened the door is a fifth
///
/// [`Admitting`] answers for a caller rather than for a Job or a message, and
/// its module says why the answer is placed rather than asked for. [`Studios`]
/// is a sixth and [`Retros`] a seventh, each for a reason its own module gives.
/// [`Authoring`] is one more, for [`Retros`]' reason, and [`Sessions`] another,
/// [`HostedSessions`] one more beside it, and [`Clashing`] and [`PullRequests`] two
/// more, [`Rehearsing`] split out of [`Commands`], [`Mods`] and [`Settings`], and [`Accounts`] and [`Requests`] beside them, [`Logbook`] with them, [`Teaching`] beside it, [`Watches`], [`SharedHome`] beside [`Accounts`], [`JudgeReadings`] beside [`Sessions`], [`AppRuns`] beside [`Rehearsing`], [`Projects`] beside [`Issues`], [`ProjectBoards`] beside it, [`Lifecycles`] and [`Graphs`] beside [`Watches`], [`Margins`] beside them, and [`OtherMacs`] beside [`Settings`].
pub trait Daemon:
    Queries
    + Commands
    + Conversations
    + Admitting
    + Studios
    + Retros
    + Logbook
    + Teaching
    + StandingRulesKept
    + Authoring
    + Sessions
    + HostedSessions
    + Clashing
    + PullRequests
    + PullRequestPanel
    + Issues
    + Projects
    + ProjectBoards
    + Autopilots
    + Rehearsing
    + Mods
    + Settings
    + Accounts
    + SharedHome
    + JudgeReadings
    + Asides
    + Story
    + Requests
    + Watches
    + Graphs
    + AppRuns
    + Lifecycles
    + Margins
    + OtherMacs
    + Features
{
}

impl<
        D: Queries
            + Commands
            + Conversations
            + Admitting
            + Studios
            + Retros
            + Logbook
            + Teaching
            + StandingRulesKept
            + Authoring
            + Sessions
            + HostedSessions
            + Clashing
            + PullRequests
            + PullRequestPanel
            + Issues
            + Projects
            + ProjectBoards
            + Autopilots
            + Rehearsing
            + Mods
            + Settings
            + Accounts
            + SharedHome
            + JudgeReadings
            + Asides
            + Story
            + Requests
            + Watches
            + Graphs
            + AppRuns
            + Lifecycles
            + Margins
            + OtherMacs
            + Features,
    > Daemon for D
{
}

/// [`Daemon`] as a `dyn`: what [`Served`](crate::Served) holds and every handler reaches.
///
/// **Why the router does not take a `D: Daemon`.** Generic handlers compiled every route again in
/// each crate that named the daemon's type, `armada` and `fleet-router` each, at over 6 GB of one
/// compile. Over this trait object they compile once, here, and a daemon's crate builds only the
/// forwarding its twins write. Each future is boxed, once per call. `docs/spikes/ci-test-compile.md`,
/// *The router over a trait object*.
pub trait DynDaemon:
    DynQueries
    + DynCommands
    + DynConversations
    + DynAdmitting
    + DynStudios
    + DynRetros
    + DynLogbook
    + DynTeaching
    + DynStandingRulesKept
    + DynAuthoring
    + DynSessions
    + DynHostedSessions
    + DynClashing
    + DynPullRequests
    + DynPullRequestPanel
    + DynIssues
    + DynProjects
    + DynProjectBoards
    + DynAutopilots
    + DynRehearsing
    + DynMods
    + DynSettings
    + DynAccounts
    + DynSharedHome
    + DynJudgeReadings
    + DynAsides
    + DynStory
    + DynRequests
    + DynWatches
    + DynGraphs
    + DynAppRuns
    + DynLifecycles
    + DynMargins
    + DynOtherMacs
    + DynFeatures
{
}

impl<D: Daemon> DynDaemon for D {}

/// A request the daemon would not serve.
///
/// Four variants because a caller has four different things to do about them,
/// and "the request failed" is not an answer anybody can act on. The status is
/// derived here rather than carried on [`WireError`]: an HTTP code is the
/// transport's, and putting one on the wire type would give the lifeboat's job
/// to the protocol.
#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    /// Nothing by that id, or that name. It was invented, or it is gone.
    NotFound(WireError),
    /// The thing exists and the machine does not admit the move.
    IllegalMove(WireError),
    /// **The request decoded and names something that cannot work.** A proposal
    /// naming a workflow or a Manifest Fleet does not hold, or carrying a blank
    /// model where nothing configured supplies one.
    ///
    /// The fourth variant, added because those three had nowhere honest to go.
    /// A 400 belongs to the transport and means the bytes did not become a
    /// request; a 500 says the daemon broke, which sends the caller to retry
    /// something that will fail identically forever. This says: the request is
    /// well-formed, the values in it are not, and the message names them.
    Unacceptable(WireError),
    /// Something under the daemon failed. Not the caller's doing, and retrying
    /// the same request is reasonable.
    Fault(WireError),
}

impl Refusal {
    /// The HTTP status this answers with.
    pub fn status(&self) -> u16 {
        match self {
            Refusal::NotFound(_) => 404,
            Refusal::IllegalMove(_) => 409,
            Refusal::Unacceptable(_) => 422,
            Refusal::Fault(_) => 500,
        }
    }

    pub fn error(&self) -> &WireError {
        match self {
            Refusal::NotFound(error)
            | Refusal::IllegalMove(error)
            | Refusal::Unacceptable(error)
            | Refusal::Fault(error) => error,
        }
    }
}
