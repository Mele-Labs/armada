//! The daemon: Sessions, worktrees, Checks, delivery and the machine they run on.
//!
//! Each module says what it is for; there is no second copy of that here,
//! because the tour this replaces went stale a milestone at a time. What
//! follows binds the crate rather than one file.
//!
//! **Fleet reaches an agent only through `adapter-traits`** — never a vendor CLI directly,
//! anywhere.
//!
//! **The OS lifecycle is its own module, orthogonal to scheduling.** v1 mixed
//! the two and its `schedule.rs` alone reached 2,929 lines.
//!
//! **The harness renders and Fleet starts.** Nothing in `adapters` spawns, so
//! [`Detached`](detach::Detached) is the only way a process begins here, and
//! every confinement property is a value a test reads rather than a process a
//! test runs.

// Fleet holds its adapters as trait objects, so this crate lays out its long-lived futures
// itself, and `keep_hearing_pulls`' runs past the default depth of 128.
#![recursion_limit = "256"]

/// A module private to `fleet`, and public to its test programs under `test-support`.
///
/// The tests that drive a whole Fleet live in `tests/<subject>/`, each a program of its own that
/// links this library, and reach what is private here through this. `docs/practices/rust.md`,
/// *Testing*. A build without the feature keeps each module as it is declared, so nothing
/// outside the crate may name one and the dead-code lint still reads it.
macro_rules! internal {
    ($($(#[$meta:meta])* $vis:vis mod $name:ident;)*) => {$(
        $(#[$meta])* #[cfg(feature = "test-support")] pub mod $name;
        $(#[$meta])* #[cfg(not(feature = "test-support"))] $vis mod $name;
    )*};
}

internal! {
pub mod adrift;
/// The commands a person allowed, kept as a list they can read and take back.
pub mod allowed;
/// A form's edits to `armada.yml`, placed a key at a time and written through
/// `editing::save`.
mod amending;
/// A repository working its own backlog. #2092.
pub mod asks;
pub mod auto_gate;
pub mod autopilot;
/// Saving a workflow definition, and reading the workflow folders again.
mod authoring;
/// The backlog Fleet writes to: each copy kept in step, and an issue claimed in it.
pub mod backlog;
/// Fleet syncing each backlog while it runs, and claiming an issue in one.
pub mod backlog_syncing;
pub mod basing;
/// What a Session has built: the rules between what Fleet observed and the record on its row.
mod build_facts;
mod build_record;
/// Which URLs and issues a Studio or Session names, looked up for what they are.
mod enriching;
/// Where the build record meets the store.
mod build_keeping;
/// Which files a Session and its subagents touched, read off the tool calls Fleet hears.
mod file_touching;
/// A Session's changes marked by the person, checked against its plan and worded for the agent.
mod plan_marks;
/// The ticket a plan's group works, where the agent left it blank.
mod plan_issues;
/// A Session's plan: versions, the diff between them, task progress and groups worked.
mod plan_record;
/// Where a Session's plan meets the store.
mod plan_keeping;
mod plan_mirror;
mod plan_mirroring;
mod backlog_closing;
/// Where a Session's Loadout meets the store.
mod loadout_keeping;
/// Where a Session's turn usage meets the store.
mod turn_ingest;
mod usage_following;
pub mod job_time;
mod job_timing;
pub mod usage_rules;
mod usage_summarising;
mod usage_adjust;
mod usage_memo;
mod usage_waste;
mod usage_job_timeline;
mod time_summarising;
mod turn_usage_keeping;
mod loadout_reading;
/// A Session's place in its workflow, read from what Fleet observed, and the nudge for a step skipped.
mod rail;
/// What ends each step of a workflow, derived from its anchor, for the workflow's page.
mod rail_ends;
mod step_stalls;
mod rail_lifecycle;
/// Where the rail meets the store.
mod rail_keeping;
/// What Fleet does when a Session's step moves.
pub mod linked_following;
/// The map of the Jobs a Job started, and `job_map.changed`.
pub mod job_map;
pub mod after_following;
pub mod rail_following;
/// Telling sessions the build Fleet and Bridge now run, once per build.
mod build_notices;
/// The build Fleet runs on and the detached restart onto another. `scripts/restart-build`.
mod build_start;
mod building;
pub mod running_build;
/// On a loaded machine, one Job's builds run and the others wait stopped, in turns.
mod build_turns;
/// Every build Fleet has run, kept for the Usage page.
mod builds_run;
/// The branches Jobs offer for the owner's preview: checked, told, watched and served.
mod previewing;
mod preview_carried;
mod preview_apps;
mod preview_macs;
/// The notes of the build the owner runs: read, marked looked at, and answered.
mod build_noting;
/// Try it: the steps of a Ready to try card that runs in the Job's own slot.
mod try_running;
/// The hours, builds and Jobs the Usage page reads time from.
mod time_reading;
/// What a repository runs in its checkout when the base moves there.
mod base_moves;
/// The one warm build of the base per repository that every lease clones its build folders from.
mod warm_builds;
mod gate_checks;
/// Each commit a Job pushes, compiled once in a warm worktree per repository while the bay is on.
mod check_bay;
/// The offered branches at the commits the Check bay passed, built together into a kept snapshot.
mod train;
/// The train's test lane: each car's chosen tests, one car at a time, which his Looks good waits on.
mod train_lane;
mod gate_holding;
mod gate_merges;
/// How long a Check may run.
mod budget;
/// The served checkout caught up whenever main moves.
mod behind_bay;
mod catching_up;
mod check_output;
mod checkouts;
/// Who wrote the same file as whom, and telling both.
mod clashing;
/// `api::Commands`, implemented over a real Fleet — the write half of the seam
/// `serving` holds the read half of. Three traits, three impl blocks, three
/// files, and no delegating signature between them.
pub mod commanding;
/// A copy of a person's own piece committed by a Job of its own: `commit_to_repository`.
mod committing;
mod configured;
pub mod daemon;
pub mod detach;
/// Whether the repository still has what `armada.yml` names. **A read of the
/// repository**, where `daemon::rereading` is a read of the file — a `run`
/// line naming a deleted script parses perfectly and says nothing.
mod drifting;
pub mod drone;
/// The Manifest file itself, read and written — the half of Journey 9's
/// *Editing* a person acts with. Save stops at the bytes.
mod editing;
/// Fetching a Job's base from the remote before a catch-up reads it.
mod fetching_the_base;
/// Walking the checkout for `search_files`, the `@` mention popup's read.
mod files;
/// A running Check's log, read for `observe_check_output` as it grows.
mod following;
mod framing;
mod group;
pub mod headroom;
/// The builds a restart keeps, and the swap back to the one before.
pub mod kept_builds;
/// The Cockpit's flight controls a person arranged, in `~/.armada`. `docs/concepts/kit.md`.
mod flight_controls;
/// Kit's MCP servers, resolved for one Manifest. `docs/concepts/kit.md`, `#1275`.
pub mod kit;
/// Fleet's local language model, shared by every reader.
pub mod language_model;
/// Kit's allowlist, in `~/.armada`. `docs/concepts/kit.md`.
pub mod kit_allowlist;
/// Kit's Add and Remove for a plugin or a skill, across the seam.
pub mod kit_pieces;
/// A Kit piece's file, read, saved and opened elsewhere, across the seam.
mod kit_files;
mod kit_open;
/// A Job's worktree is the pool slot it leased.
mod leasing;
/// Requests: an HTTP request filled from a repository's environments, and its collections.
pub mod requesting;
/// A UAT test account signed in by Fleet, its secrets typed by Bridge and never read by the agent.
pub mod account_signing;
pub mod picture_capture;
/// The Drones-at-once bound, memory share and disk floor a person saves, and
/// how a save reaches admission without a restart.
pub mod limits;
pub mod listener;
/// Main's CI, read off the forge on an interval.
pub mod main_ci;
mod main_fix;
pub(crate) mod main_hub;
/// A possible `armada.yml` per workspace, from Scan, and the Write that ends it.
pub mod manifest_proposal;
pub mod merge_lines;
/// A Job's lanes, worked out once for every client: `SessionRecord::lanes`.
mod job_lanes;
/// Where a Job's lanes meet the store and the record.
mod lane_keeping;
/// The merge line as a screen draws it, read once for every client: `get_merge_line_view`.
mod merge_line_view;
/// What calls the person and which of it he has not opened, read once for every client: `get_calls`, `calls.changed`.
pub mod standing_calls;
/// A review asked of him by name, looked for every five minutes and told once a request as a call.
pub mod review_requests;
mod act_failing;
mod model_downshift;
mod model_downshifting;
/// The models the harness offers, asked after Fleet is serving.
pub mod models_read;
/// Codex installed and signed in on Bridge's press.
pub mod harness_setup;
pub mod phone;
/// His other Macs: what this Mac shares with them through its Phone Gateway, and what it keeps of theirs.
mod other_macs;
mod other_mac_artifacts;
mod other_mac_session;
mod mac_terminals;
/// The Judge's four operations Fleet serves: the one read-only call, the readings kept, and the person's acts.
mod judge_serving;
/// What a Judge is shown, and how its answer is read and pinned. Pure.
pub mod judge;
/// Each kind of artifact of a Job, read into the words a Judge is shown.
mod judge_content;
/// A reading between the store's rows and the wire, and the message a sent note is.
mod judge_keeping;
/// The judge types a person has, and writing and deleting one.
mod judge_types;
/// Kit against the shared home, and what this machine syncs. `docs/concepts/kit.md`.
pub mod home;
/// Kit over the Mac link: what crosses to his other Macs, and the last-agreed marker that tells a clash.
mod kit_link;
/// Mods: folders on this machine that change how Bridge looks.
pub mod mods;
pub mod mint;
/// What Fleet saw happen, kept for the Cockpit's timeline. Since 23.82.
pub mod timeline;
/// A Job's thread folded once for every client: `get_job_thread` and `job_thread.tail`.
mod thread_view;
/// The threads a client read, held so a change reaches it as a tail.
pub mod thread_keeping;
/// Who held one slot and what was checked out in it, for the Cockpit's Bay pane.
mod bay_history;
/// The lines of code a pinned note's spot was drawn from, found by the words on screen.
pub mod note_locating;
pub mod notice_loop;
pub mod on_your_words;
/// One hosted session per project, kept for the first mate.
pub mod project_session;
/// A plan's paths meeting a plan on another of his Macs.
pub mod plan_overlap;
/// The notes he left on Bridge, filed as asks once they wait out.
pub mod notes_left;
/// A warning in Fleet's log.
mod warning;
/// A red main, a short disk and a new pull request, found due and not yet asked.
pub mod due_asks;
pub mod fleet_asks;
pub mod first_mate_settings;
/// What a Job may do to the Jobs it started, decided on values.
pub mod started_jobs;
pub mod noticing;
/// Drone groups whose Fleet is gone, found by the mark Fleet put on them.
pub mod orphans;
mod session_limit;
mod session_priority;
mod session_snooze;
/// What a Session's proposer is asked and how its answer reads, with the words the Job proposer shares.
mod session_proposer;
/// What the account writer is asked of a Session at work and how its answer reads.
mod session_account;
/// What the quick bar is offered beyond his saved lines: what the small model is asked, and how his sent lines rank.
mod session_quick;
pub mod peer;
/// A form's edit sent as a pull request, pending until the checkout has it.
mod pending_edit;
/// The machine's places for Checks, one line for every Job and repository. #1063.
pub mod places;
pub mod ports;
/// A person's Bridge preferences, five keys of settings.json in their older shape.
mod preferences;
/// The Cockpit home's layout, one per user, kept as a key of settings.json.
mod home_layout;
/// How the owner works with Jobs, said to a Job: the start note, the plan block and the checks' words.
mod ways;
pub mod preparing;
/// The probes Fleet can run on itself, and the Doctor modules it cannot.
/// **Not Doctor**, whose grid is ten modules and is not built.
mod probing;
/// The text of Copy debug report, read from what Fleet holds.
mod debug_reporting;
pub mod process;
/// The profiles a machine has joined, each with a directory of its own for its key.
pub mod profiles;
/// Starting a scout on a Studio, recording what it read, and stopping it.
mod promoting;
/// The prompts a person may override in settings.json: what ships, and what is in force.
pub mod prompts;
/// What happened to a pull request, told to the Sessions and Jobs that own it.
mod pull_notices;
/// A merge queue that holds runners for nothing or cannot get one: stopped, put back, and called stuck.
mod queue_watch;
/// Every comment on a pull request, filed for the Job that holds it, and a line when a reviewer speaks.
mod pull_comments;
mod pull_waits;
/// A pull request nobody reported, attached to the Session that worked its branch.
mod claiming;
mod pull_attaching;
mod feature_library;
/// Whose pull requests Fleet watches: the signed-in account's and the forge command line's.
mod my_pulls;
/// Who owns a pull request, from the Sessions ledger and the Jobs.
pub mod pull_hearing;
mod pull_owners;
/// Which Session or Job claimed a pull request, kept in the central store for the other machines.
mod pull_registry;
/// What a pull request's panel reads when it opens, and its comment box writes.
/// Since 23.83.
mod pull_request_panel;
mod pull_review_kept;
mod pull_review_lists;
mod pull_review_refresh;
mod pull_review_memory;
/// His latest review of a pull request and what came since: the page's *Your review* bar.
mod your_review;
/// Which agent a review run or a Judge reading is asked on.
mod review_harness;
/// The agent runs about a pull request, kept per commit. `docs/concepts/pull-review.md`.
mod review_runs;
mod check_sets;
/// When the review tools of a Job's rule run: on a push, and when the Job says it is ready.
mod check_triggers;
/// A Job's one fix round on its review tools, the leftovers card, the owner's acts and the merge hold.
mod check_rounds;
/// The spend cap on a pull request's review runs, and the owner letting held runs go on.
mod check_caps;
/// Review checks set to Ask me: the one ask a pull request raises, the owner's run and skip, and the hold.
mod check_asks;
/// Change sets, the overview and a practice check, in the run engine. `docs/concepts/pull-review.md`.
mod review_change_sets;
/// A change-set run's answer held to what it was told, and the diff's hunks it is told.
mod review_change_set_answers;
/// Natural Search: the person's words put to every open pull request. `docs/concepts/pull-review.md`.
mod review_searches;
/// Saved issue queries and the query writer. `docs/concepts/tracker.md`, *Saved queries*.
mod issue_queries;
/// A repository's projects: tasks a person wrote and issues he linked, kept on this Mac.
mod projects;
mod project_store;
pub mod store_deploy;
/// Projects his other Macs hold, kept here as read copies, and the edits made on them.
mod project_board;
mod system_map;
/// A project's live metrics, read with no model while its dashboard is open.
mod project_metrics;
/// A Job's live graphs, kept in the store, their recipes run on the watches' loop. `docs/practices/protocol/a-job-shows-a-live-graph.md`.
pub(crate) mod graphs;
mod project_copies;
/// A copy read as a project of this Mac's, so its values, issues, claims and features answer here.
mod project_copy_reads;
mod project_merging;
/// What Fleet sees that moves an idea: a quiz, a plan, a pull request, a build, a signed-off round.
mod idea_facts;
/// A task as an idea: its stage, moves and links between the store's words and the wire's.
mod project_ideas;
/// A project's pages: an idea's, a note, a sub project's.
mod project_pages;
/// The acts on an idea: a move, a link, the record of its moves.
mod project_idea_acts;
/// A Job's acts on ideas and pages: add an idea, propose a stage, write a page.
mod project_job_acts;
/// Acts on a Job another Mac holds, sent there or kept in order, and what another Mac sends here.
mod mac_acts;
/// Moving this Mac, another of his Macs, or both onto one build, keeping running Jobs.
mod mac_update;
/// A Refresh of both Macs, claimed so each Mac shows it running.
mod refresh_claim;
/// A walk or dev server of a Job on one of his Macs, opened on another through the signed link.
mod mac_pages;
/// A task act another Mac made on a shared project of this Mac, run here.
mod project_acts_held;
/// How work behaves, laid over its layers, and what a Job freezes of it at its start.
mod values;
/// His projects as files, kept where he chose for each, and the migration that makes them.
mod project_files;
mod project_learned;
mod project_holds;
/// What may leave this Mac for his other Macs: one filter, read from a Job's project at the moment of sending.
pub mod share;
/// The review tools and explanations a repository has, and writing one.
mod review_tools;
/// A Walk run: where the change runs, and the walk played there. `docs/concepts/pull-review.md`, *Walk*.
mod review_walk_runs;
/// A pull request's change held up for a walk: a bay, a server, and giving them back.
mod review_walks;
/// A native Bridge screen a Job shows, run from its own slot while the walk is open.
mod native_walks;
mod walk_builds;
/// Each walk of a built native walk played headless before he is asked about it.
mod walk_plays;
/// The look he approved on a native walk, kept as pictures and checked before the change lands.
mod approved_looks;
mod approved_looks_checking;
/// Where a pull request's change runs, and the places Fleet remembers.
mod walk_places;
mod pull_request_notes;
/// A pull request by repository and number, and the acts a Session takes on one.
/// Since 23.48.
mod pull_request_acts;
mod pull_requesting;
/// A person's refresh of one pull request: everything the pull reading does for it, now.
mod pull_refreshing;
/// The issues a Session works on: named by the person, or closed by its pull requests.
mod session_issues;
/// What a Job holds, standing in the states of its lifecycles, and the readers that say where.
pub mod lifecycles;
pub mod gate_keeping;
/// A Job's done claim: what is still open, the retro it starts, and his Yes ending the Job.
pub mod done_claims;
/// The web links a Session's person and agent write, kept on its ledger.
mod session_links;
/// What the owner said in a Job, sorted by kind, the asks that came of it, and a Job's story.
mod story;
/// Reading a Link in: the source, fetched by Fleet. `#1293`.
mod reading_in;
/// Links already on a Studio, read as what their addresses name — `#1394`.
mod recognising;
/// Where one repository's records live, off the checkout — the per-repository
/// key and the one-time move of what an older Fleet wrote under it.
pub mod records;
pub mod redaction;
mod refusing;
/// A person's run of one Manifest entry in a Job's worktree, and Undo from
/// the snapshot taken before it. **A rehearsal, never a verdict.**
mod rehearsing;
/// A command Fleet runs on a cadence for one Job, and the agent's weighing of it.
pub mod watches;
/// The repositories one Fleet serves, and adding one by folder.
pub mod repositories;
/// Which profile a repository claims and syncs as: matched by its owner, or chosen.
pub mod repository_profiles;
mod rescuing;
mod stranding;
/// A Job's retro: what got in the way while it ran. `docs/concepts/retro.md`.
mod retro;
mod review;
pub mod runtime;
mod saving;
pub mod saying;
/// Scan: reading a repository nobody set up for Armada. **It writes nothing,
/// because a [`scanning::Tree`] has no write on it.**
pub mod scanning;
mod scoping;
/// Each Job's own scratch folder, which the slot guard reads as a slot.
mod scratch;
/// The read-only agent a person starts from a Studio. `#1292`.
pub mod repair;
pub mod scout;
mod scouting;
pub mod seeding;
/// A held checkout's uncommitted files sent up as a pull request.
mod sending_checkout;
mod servers;
/// A repository's app started in development: its `runs:`, drafted, saved and held. `docs/concepts/manifest.md`.
pub mod app_runs;
pub mod serving;
/// The session ledger: what a harness says of an agent session. `docs/concepts/session.md`.
pub mod session_host;
mod session_check_live;
/// A person's own `armada.yml` for a repository, at the place its tiles are kept. `docs/concepts/manifest.md`.
pub mod kit_manifests;
/// How a repository runs, remembered from what its Jobs did. `docs/concepts/kit.md`.
mod machine_note;
mod run_memory;
/// What Fleet learns from every Session of a repository — `docs/concepts/logbook.md`.
mod logbook;
/// What a person taught: a Logbook entry for the agent note, and the mods it changes.
mod teaching;
mod standing_rules;
mod notice_mutes;
/// Folders and runs read from a person's agent CLI, and installing the mod into it.
mod session_import;
mod session_checking;
mod session_running;
/// A Job's terminal held by a keeper so it outlives Fleet. `docs/concepts/session/shared-terminal.md`.
pub mod terminal_keeping;
/// A shell action run from a flight control, in the slot a Session holds.
mod session_shell;
/// Pieces made into a package, read, and added to the person's own Kit.
mod sharing;
mod sessioning;
mod window_sign_in;
/// The Job browser's calls, held until Bridge answers them.
mod job_browser;
mod slot_holders;
mod slot_reclaiming;
/// A red main claimed in the central store, and the claim read back for the hub.
pub mod red_claim;
/// What each live Job holds, claimed in its project's store, and the waits and words that follow.
mod job_claims;
mod flaky_tests;
mod claims_list;
/// A red main whose pull request a Session merged is claimed for that Session, or for a fork of it.
mod session_red;
mod taking_red;
/// Signing in to an account with the forge's device flow, and enrolling the machine with the store.
pub mod signing_in;
pub mod slots;
/// The test map: collectors as plugs, laps written as edges, the map read for paths.
/// `docs/concepts/test-map.md`.
pub mod test_map;
/// Fleet feeding the test map from main moving and from an Autopilot bay.
mod test_map_feed;
/// A model reading the changed files no collector can measure into the test map.
mod test_map_reading;
/// The laps main's CI run recorded, fetched from the forge and kept as edges.
mod test_map_ci;
/// A Picture a person pastes onto a Studio, kept as a Note's frame is.
mod studio_pictures;
/// Runs a Studio holds, and what a node keeps of one past retention. `#1289`.
pub mod studio_runs;
/// Servers a Studio holds: started from one, and kept when they end. `#1345`.
pub mod studio_servers;
mod studio_sketches;
/// A repository's Studios, through the store and onto the stream. `#1285`.
mod studios;
mod subagents_resumed;
}
pub use worktrees_kept::keep_worktrees_warm;
internal! {
/// settings.json: the file, its watch's re-read, its save, and the move of the
/// store's saved rows into it. `docs/concepts/machine.md`, *settings.json*.
pub mod settings;
pub mod sweeping;
pub mod vitals;
/// What each served repository holds and where each agent has changed it, for the deck's map.
mod territory;
/// A repository's open issues, read from its tracker. #91.
mod tracking;
/// The tracker a Job asks, a project's replacing its repository's.
mod job_tracking;
/// The open issues of the tracker a project names.
mod project_issues;
/// Where a path an agent named lies in a repository, and its name from its worktree's root.
mod tree_paths;
/// The live dials settings.json moves, shipped and overlaid by saved.
pub mod tuning;
mod worktrees_kept;
/// The redactions the `Queries` and `Commands` impls call by hand. Split out to
/// keep those files, rather than their helpers, the thing that grows.
mod wire;
/// A pull request that changes a wire type, told to the Jobs whose branches read it.
mod wire_notices;
/// Which public wire types a pull request's patches change.
mod wire_types;
mod workflow_lifecycles;
mod workflow_page;
/// A change to a workflow an agent drafts for the owner to approve.
mod workflow_changes;
/// The draft of a workflow the owner and an agent edit, and Publish.
mod workflow_drafts;
mod workflow_versions;
/// Moving running Jobs to a workflow's new version: pins a publish makes, who is affected, and the move.
mod workflow_migrating;
/// The draft of a lifecycle, rule or autonomy default, and Publish.
mod piece_drafts;
/// The lifecycles a repository has and the Workspaces (sets of repositories) that scope them, read
/// from the places a piece is kept.
mod piece_places;
/// Saving and deleting one lifecycle, rule or autonomy default in Kit.
mod piece_saving;
pub mod workspaces;
}

#[cfg(any(test, feature = "test-support"))]
pub mod test_support;

/// The store lock, the clock and the model-call runner live below Fleet, in the crate every
/// subsystem crate shares; they keep their paths here. armada-b6yr.3.
pub use fleet_context::{clock, judging, store_lock, transcript};
pub use adrift::Adrift;
pub use budget::CheckBudget;
/// A UAT round's rules over its value: what a session runs, what a result may change, and when it is signed off.
pub use fleet_feature_library::uat_rounds;
pub use clock::{Clock, SystemClock};
pub use daemon::{Fittings, Fleet, Host, Reconciled, StartingIn, VersionControl};
pub use project_store::JoinedStore;
pub use detach::Detached;
pub use drone::{environment, HostPaths};
pub use headroom::{Bytes, Headroom, InUse, Machine, Polling, Reading, Short, Spare, TheMachine};
pub use judging::{CallFailed, Explaining, JudgeBudget};
pub use listener::{bound_listener, claimed_listener_port};
pub use mint::{Mint, UlidMint};
pub use peer::PeerOf;
pub use places::{Asking, ChecksAtOnce, Place, Places, Room, OVERTAKEN_AT_MOST};
pub use ports::{detect_ceiling, BindConnectProbe, PortRange, PortsRefused};
pub use process::{holder_of, Holder, ProbeFailed, StartedAt};
pub use redaction::Redactor;
pub use rehearsing::verify_steps;
pub use kit_manifests::{kit_manifest_copy, KitManifest};
pub use run_memory::places::kit_manifest;
pub use runtime::{
    listener_address, machine_path, Presence, PublishError, Published, ReadError, RuntimeFile,
    Staleness, Vacancy, FILE_NAME,
};
pub use seeding::{CopyOnWrite, NotCloned, TheVolume};
pub use slots::Concurrency;
pub use noticing::Noticing;
pub use orphans::keep_ending_orphans;
pub use wire::left_out_workflow;
