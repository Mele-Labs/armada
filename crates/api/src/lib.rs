//! HTTP and WebSocket transport, on one listener.
//!
//! **This crate does not depend on `fleet`**, which is what makes the daemon
//! core drivable in tests with zero network. The two run as one process and
//! talk over an in-process channel; the seam is real even though the process
//! boundary is not. [`Queries`] and [`Commands`] are stated here and
//! implemented in `fleet`, so the dependency points one way and
//! `cargo tree -p api` names no `fleet`; [`Daemon`] is the three together and
//! the bound [`router`] takes. They speak `ipc` DTOs and nothing else: **no
//! `core_model` type appears anywhere in this crate**, so there is no shape
//! here through which a domain field could reach the wire unredacted.
//!
//! **axum, with its built-in WebSocket upgrade as an extractor in the same
//! router**, so there is no second port and no assembly step. gRPC and `tonic`
//! were rejected on measured cost: +43 crates, and a hard build failure on a
//! clean machine with no `protoc`. Queries and commands are request-response
//! and go over HTTP; only unsolicited pushes need the socket, and who initiates
//! is the whole rule.
//!
//! **A subset of the inventory, and a stream.** [`SERVED`] is the operations M1
//! needs, named with `crates/ipc/operations/`'s own keys. The rest of the
//! inventory, the `/v0` lifeboat and version-skew handling belong to Ship and
//! are neither built nor stubbed here.

/// A form's edits to `armada.yml`, as edits rather than as a file.
/// Which door a request came through, named before a handler sees it.
mod acting;
/// The account a machine is signed in to: its profiles, signing in and out.
mod accounting;
/// A Judge on demand: asked of an artifact, and its notes sent, dismissed or opened.
mod judge;
/// Side questions put to a Job, kept out of its thread.
mod asides;
/// What the owner said in a Job, sorted by kind, his asks, and a Job's story.
mod story;
/// The shared home: Kit's rows against it, the acts that settle one, and what syncs.
mod homing;
mod amending;
mod answers;
mod browsing;
/// Who the listener answers at all: a page in a browser is refused before any
/// handler runs. **The seam's one rule about callers**, and `#1460`.
mod callers;
mod commands;
/// Words typed for a running Job, and the calls a Job puts to a person.
mod conversing;
mod daemon;
/// The agent's door: the HTTP surface, spoken as MCP. **Who may open it is
/// `#698`; what it is scoped to is here.**
mod door;
/// The Manifest file's two routes: read its text, and write a corrected one
/// back. Journey 9, *Editing*.
mod editing;
/// The reads that belong to no Job: the roster, the machine, the spend and
/// what crossed the stream.
mod fleetwide;
/// One Job's own log, followed off the file Fleet already writes.
/// **The third voice in the activity log.**
mod following;
mod hosted_sessions;
/// `get_artifact` and `get_project_artifacts`: artifacts read across a project's Jobs.
mod artifact_reads;
mod importing;
mod run_memory;
mod notice_mutes;
/// A repository's open issues. #91.
mod issues;
/// A repository working its own backlog. #2092.
mod autopilots;
/// Kit's MCP servers, and each Manifest's word over one. `#1275`.
mod kit;
mod kit_files;
/// A file in any copy, read and saved, and an edit in his checkout handed to a new Job.
mod file_copies;
/// Share: pieces made into a package, read, added to Kit, and bound.
mod sharing;
/// The build Fleet runs on, read, and the restart onto another.
mod building;
/// Fleet's four changeable limits, read and saved.
mod limiting;
/// Setup's proposals, an edit to one, and its Write.
mod manifest_proposals;
mod mcp;
/// Mods: folders on this machine that change how Bridge looks.
mod mods;
/// His other Macs, as this Mac's Phone Gateway reaches Fleet for them.
mod other_macs;
/// The phone's routes, each cut to the Jobs in a shared project.
mod phone_share;
mod mac_terminals;
/// Acts on a Job another Mac holds, sent there, and what another Mac sends here.
mod mac_acts;
mod clashing;
mod placed;
/// A person's Bridge preferences, read and saved. `limiting`'s shape one
/// table over.
mod preferring;
/// A repository's projects: tasks a person wrote and issues he linked.
mod projects;
mod system_map;
/// A project's feature library over the wire.
mod features;
/// UAT rounds of a feature's or a sub project's test cases.
mod uat_rounds;
mod pull_request_panel;
mod pull_requests;
mod queries;
/// Natural Search and the Walk tool's routes, beside a pull request's runs.
mod review_walks;
/// The owner's notes on a pull request's lines.
mod pull_request_notes;
mod pull_review_memory;
mod receipts;
mod reconciling;
/// The run sheet's routes: a person's run of one Manifest entry in a Job's
/// worktree, and what the runs left.
mod rehearsing;
/// Rules a person always-allowed for a Manifest's repository, read and taken
/// back — kept by Fleet itself since `#836`, never `armada.yml`.
mod repositories;
mod repository_allow;
/// The test map, read for a set of paths. `docs/concepts/test-map.md`.
mod test_map;
/// Requests: an HTTP request filled from a repository's environments, and its collections.
mod requests;
/// A Job's retro and the Lessons listing. Since 23.12.
mod retros;
/// What Armada learned, and a person's acts on it.
mod logbook;
/// What a person taught, and the entry and mods they keep.
mod teaching;
mod standing_rules;
mod routes;
mod too_large;
mod scoped;
/// Everything a handler is given. **Next door to the table**, which is what
/// the gate rule reads.
mod served;
mod servers;
mod sessions;
mod shown;
mod styles;
/// `get_design_library`, `propose_component` and `answer_component`: the Design place's library.
mod design_library;
/// settings.json, read and saved.
mod settling;
mod sockets;
mod terminals;
mod stream;
/// A Studio's routes: the list, one Studio, and every act on one. `#1285`.
mod studios;
/// What happened across the Fleet in a window of time. Since 23.82.
mod timeline;
/// One slot's leases and checkouts, for the Cockpit's Bay pane.
mod bay_history;
/// A person's run's output, on a socket of its own per run — never `/events`.
mod watching_run;
mod watching_session_run;
/// A command Fleet runs on a cadence for one Job: started, weighed, stopped and listed.
mod watches;
/// A Job's live graphs: shown, fed, withdrawn and listed.
mod graphs;
/// His margin threads on a Job's page, and the agent's answers and suggested edits.
mod margins;
/// A repository's app run from Bridge: several servers held as one run.
mod app_runs;
/// Workspaces, lifecycles and rules, and what a Job holds: reads.
mod lifecycles;

#[cfg(test)]
mod tests;

pub use acting::{asked_by, asking, carrying, via, BRIDGE, CALLER_HEADER, MAC, MAC_HEADER, PHONE};
pub use daemon::{
    offerable, Accounts, Admitting, AppRuns, Asides, Authoring, Commands, Conversations, Daemon,
    Autopilots, WordsReach, HostedSessions, Issues, JudgeReadings, Lifecycles, Logbook, Margins, Teaching, StandingRulesKept, Mods, Clashing, OtherMacs,
    Features, Graphs, Projects, PullRequestPanel, PullRequests, Queries, Redirector, Refusal, Rehearsing, Requests, Retros, RunsAsked, Sessions, Settings, SharedHome, Steerer,
    SealedPage, ShownFile, StoredFile, Story, Studios, Watches, ActAnswered, ActBegun, ActTurn, TerminalShared, CONVERSATION_PIECE,
};
pub use door::{door_within, door_without_a_manifest, offered, offered_to_a_first_mate, offered_without_a_manifest, Scope, DOOR_PATH};
pub use following::{Follow, Followed, LandOutput, SessionCheckLive, FOLLOW};
pub use mcp::Caller;
pub use reconciling::Reconciliation;
pub use routes::{router, Route, SERVED};
pub use served::Served;
pub use too_large::REQUEST_TOO_LARGE;
pub use stream::{
    tally_every, Broadcaster, Next, Subscription, Tally, BACKLOG, TALLIED, TALLY_EVERY,
};
pub use watching_session_run::{ObservedSessionRun, SessionRunEnd, SessionRunEvent, SESSION_RUN_BACKLOG};
pub use watching_run::{
    ObservedCheckoutRun, ObservedServer, RunChunk, RunFeed, RunSeen, RunWatch,
    RUN_BACKLOG,
};
