//! The daemon core: the [`Fleet`] a process is. It is assembled from
//! [`mod@fittings`], answers through [`mod@answering`], and hands what it holds
//! to the crate around it through [`mod@seams`].
//!
//! **A refused transition is not survivable.** Every move goes through
//! `Job::transition` or `Job::transition_step`, and no arm below logs an
//! `Adrift::IllegalMove` or `Adrift::IllegalStepMove` and continues: a refusal
//! means Fleet asked for what the edge table says cannot happen, a bug in Fleet.
//!
//! **The store is behind one lock**, [`crate::store_lock`], taken for as short a
//! time as a read or a write takes and never across a Check or a Judge call.
//! [`Fleet::merge_end`] is a second and sits outside it, for the reason its
//! field gives.

use std::sync::Arc;

use adapter_traits::{AgentHarness, CiConfiguration, Delivery, ModelClient, Trackers, Vcs, WorkProduct};
use core_model::Ulid;
use tokio::sync::Mutex;

use crate::clock::Clock;
use crate::headroom::{Headroom, Machine};
use crate::mint::Mint;
use crate::peer::PeerOf;

internal! {
mod answering;
}
pub use answering::Reconciled;
internal! {
mod fittings;
mod rereading;
mod seams;
}

pub use fittings::Local;
pub use fittings::{Fittings, Host, StartingIn};

/// The version control Fleet holds: the repository's half and the forge's in one object. Held
/// as a trait object so Fleet compiles once, in this crate, and not again for every adapter.
/// `Any`, so a test reaches the fake it fitted.
pub trait VersionControl: Vcs + Delivery + std::any::Any + Send + Sync {}
impl<T: Vcs + Delivery + std::any::Any + Send + Sync> VersionControl for T {}

/// The daemon core: **the only writer of Job state.**
pub struct Fleet {
    /// The store, the clock and the run id, as a subsystem crate is handed them. `fleet_context`.
    context: fleet_context::Context,
    /// Projects' system maps, read with the same context. `fleet_system_map`.
    system_maps: fleet_system_map::SystemMaps,
    /// The retros over the store. `fleet_retro`; the glue is `crate::retro`.
    retro: fleet_retro::RetroBook,
    /// The Logbook over the store, and its passes' running state. Never written down. `fleet_logbook`;
    /// the glue is `crate::logbook`.
    logbook: fleet_logbook::Logbooks,
    /// What the Jobs hold, over the store. `fleet_lifecycles`; the glue is `crate::lifecycles`.
    lifecycles: fleet_lifecycles::LifecycleBook,
    /// What the Autopilots keep, over the store. `fleet_autopilot`; the glue is `crate::autopilot`.
    autopilot: fleet_autopilot::AutopilotBook,
    /// The feature library over the store. `fleet_feature_library`; the glue is `crate::feature_library`.
    feature_library: fleet_feature_library::Library,
    harness: Arc<dyn AgentHarness + Send + Sync>,
    vcs: Arc<dyn VersionControl>,
    work: Arc<dyn WorkProduct + Send + Sync>,
    clock: Arc<dyn Clock>,
    mint: Arc<dyn Mint>,
    /// Every repository this Fleet serves. See [`crate::repositories`].
    repositories: Arc<crate::repositories::Repositories>,
    /// Reading a folder a person adds. The composition root's.
    locating: Arc<dyn crate::repositories::Locating>,
    /// Reading the setup a person already has, to show it — `crate::kit`. It
    /// reads and cannot write, and nothing it returns reaches a Drone. `#1491`.
    setup: Arc<dyn adapter_traits::HarnessSetup + Send + Sync>,
    host: Local,
    /// The range a Job's port span is claimed from, and the granule its width
    /// rounds up to. See [`crate::ports`].
    port_range: crate::ports::PortRange,
    /// Every live dial in force: what the composition root shipped, overlaid
    /// by settings.json. A `std` lock for `drones`' reason — never held across
    /// an `.await`. See [`crate::tuning`].
    tuning: std::sync::RwLock<crate::tuning::Tuning>,
    /// The dials as handed in, which a key removed from the file falls back to.
    shipped_tuning: crate::tuning::Tuning,
    /// settings.json: the file, what was in force at start, and the last good
    /// read. See [`crate::settings`].
    settings: crate::settings::MachineSettings,
    /// Signing in to an account, and the profiles joined. See [`crate::signing_in`].
    signing_in: crate::signing_in::SigningIn,
    /// The central store's other half: a repository's forge address and the
    /// store a profile is enrolled with. See [`crate::red_claim`].
    reaching: Arc<dyn crate::red_claim::Reaching>,
    /// Deploying a project's store. See [`crate::store_deploy`].
    deploying: crate::store_deploy::Deploying,
    judge: Arc<dyn ModelClient + Send + Sync>,
    trackers: Arc<dyn Trackers + Send + Sync>,
    /// The tracker, the issue lists last read from it, and when Fleet last
    /// wrote back. Never written down but for what was said — `crate::tracking`.
    tracking: crate::tracking::Tracking,
    ci_configuration: Arc<dyn CiConfiguration + Send + Sync>,
    models: ipc::ModelChoices,
    /// What the harness said it offers, and what asks it. See [`crate::models_read`].
    models_held: crate::models_read::ModelsHeld,
    /// What turns the Phone Gateway on and off. See [`crate::phone`].
    phone_held: crate::phone::PhoneHeld,
    /// The Reviews lists last read, and the forge's wait on reading them again. See [`crate::pull_review_kept`].
    review_lists_kept: crate::pull_review_kept::Kept,
    /// The shared home's adapters. See [`crate::home`].
    home_held: crate::home::HomeHeld,
    /// The default model's step down, never held but for what the store keeps. See [`crate::model_downshifting`].
    downshift: crate::model_downshifting::Holding,
    /// The agents' account signed out, for every Job at once. In memory. See [`crate::session_host::signed_out`].
    agent_sign_in: crate::session_host::signed_out::Held,
    /// Codex's install and sign-in. In memory. See [`crate::harness_setup`].
    harness_setup: crate::harness_setup::HarnessHeld,
    events: api::Broadcaster,
    /// The sessions Fleet hosts for Bridge. See [`crate::session_host`].
    sessions: crate::session_host::Hosts,
    /// Shell blocks run from a Session's thread. Never written down — `crate::session_running`.
    session_runs: crate::session_running::SessionRuns,
    /// Session Checks that are running, and a stop asked of one — `crate::session_check_live`.
    session_check_live: crate::session_check_live::SessionCheckLive,
    /// The addresses a session signs in with, until Bridge opens its window. A secret, never written down — `crate::window_sign_in`.
    window_sign_ins: crate::window_sign_in::SignIns,
    /// The Job browser's calls held for Bridge. Never written down — `crate::job_browser`.
    job_browser: crate::job_browser::Browsers,
    /// Every scout running, and the host that starts one. Outside `slots`:
    /// a scout takes no place under the concurrency cap. See [`crate::scout`].
    scouts: crate::scout::Scouts,
    /// Every repair running beside a broken Job, and the host that starts one. No session row and no
    /// place under the cap. See [`crate::repair`].
    repairs: crate::repair::Repairs,
    /// Everything that happened, entered as it did, for the Cockpit's timeline. Minted here: it
    /// holds the queue the writer reads. See [`mod@crate::timeline`].
    timeline: crate::timeline::Timeline,
    /// Wakes the worker that does what a Job's rules planned. In memory: a Fleet that starts finds the acts in the store. See [`crate::lifecycles::acting`].
    rule_acts: crate::lifecycles::acting::Owed,
    /// Which Job's builds run on a loaded machine, and what this Fleet stopped. In memory: a Fleet
    /// that starts continues what one before it left stopped. See [`crate::build_turns`].
    build_turns: std::sync::Mutex<crate::build_turns::Turns>,
    /// One start or end of a project's session at a time, and one writer of their journal. See [`crate::project_session`].
    project_session: crate::project_session::Seat,
    /// The notes he left on Bridge, watched until they are filed. See [`crate::notes_left`].
    notes: crate::notes_left::NotesWatch,
    /// The projects the seed of Armada's catalog does not fit, as this run found them. See [`crate::feature_library`].
    unseedable: std::sync::Mutex<std::collections::BTreeSet<String>>,
    machine: Arc<dyn Machine>,
    /// The headroom in force: shipped, or what a person saved. A `std` lock
    /// for `drones`' reason — never held across an `.await`. See
    /// [`crate::limits`], which is the only writer.
    headroom: std::sync::Mutex<Headroom>,
    /// The bound a person saved, which the width of a build is read off. See [`crate::limits`].
    concurrency: std::sync::Mutex<crate::slots::Concurrency>,
    /// The machine's places for Checks, and the limit in force: shipped, or what
    /// a person saved. One line for every Job and repository — `crate::places`.
    places: crate::places::Places,
    /// What the composition root handed in, kept so a save can say what
    /// shipped and an omitted field can fall back to it.
    shipped: crate::limits::Limits,
    /// The last `GET /worktrees`, served from memory. See [`crate::worktrees_kept`].
    kept: crate::worktrees_kept::Kept,
    /// What the forge-reading loops last saw. **Never written down**: what each decides is
    /// re-derived from the forge and the store every time, so a cursor that outlived the process
    /// would name a position in a list that has since changed.
    sweeping: Mutex<crate::noticing::Sweep>,
    /// Which files each live Job and Session has written, and the clashes found between them.
    /// Never written down, for `sweeping`'s reason; an `Arc` because a Drone's tap holds it —
    /// `crate::clashing`.
    writes: Arc<crate::clashing::Writes>,
    /// What each live Job holds in its project's store, and what it waits on. Never written down, for
    /// `sweeping`'s reason: a pass claims again after a restart — `crate::job_claims`.
    job_claims: crate::job_claims::JobClaims,
    /// Main's moves not yet fed to the test map. Never written down, for `sweeping`'s reason —
    /// `crate::test_map_feed`.
    feed: Arc<crate::test_map_feed::Feed>,
    /// Each repository's `when_base_moves:` runs, one at a time. Never written down, for
    /// `sweeping`'s reason — `crate::base_moves`.
    base_moves: crate::base_moves::BaseMoves,
    /// Each repository's warm build of the base, one at a time on the machine. Never written down,
    /// for `sweeping`'s reason — `crate::warm_builds`.
    warm_builds: crate::warm_builds::WarmBuilds,
    /// The Checks that close a plan's `checks_green` gates, queued by repository. Never written down —
    /// `crate::gate_checks`.
    gate_runs: crate::gate_checks::GateRuns,
    /// The cars waiting for the Check bay, queued by repository. Never written down — `crate::check_bay`.
    check_bay: crate::check_bay::CheckBay,
    /// What each repository holds and what each slot's holder changed, kept a while. Never written
    /// down, for `sweeping`'s reason; an `Arc` because a read is spawned — `crate::territory`.
    territory: Arc<crate::territory::Territory>,
    /// The agent runs about pull requests that are going right now, by key. Never written down:
    /// a row the store says is going that is not here died with the process that held it
    /// (`crate::review_runs`).
    review_going: Mutex<std::collections::BTreeSet<String>>,
    /// The stop each going review run listens for, by the same key. Never written down — `crate::review_runs`.
    review_stops: crate::review_runs::Stops,
    /// Whom each slot far behind its base was told to merge it. Never written down — `crate::behind_bay`.
    behind_told: crate::behind_bay::BehindTold,
    /// Which taught words were searched for an address in which repository. Never written down — `crate::teaching`.
    searched: crate::teaching::Searched,
    /// His projects as last read from their files. Never written down: the files are — `crate::project_files`.
    project_files: crate::project_files::Held,
    /// What plugins answered for the blocks of a document lately. Never written down — `crate::session_host::plugin_blocks`.
    plugin_answers: crate::session_host::PluginAnswers,
    /// The notices a Fleet rule batches, held until their window ends. Never written down — `crate::session_host::serving`.
    notice_batches: crate::session_host::NoticeBatches,
    /// Which Jobs were told which token rule. Rebuilt from the trip rows when needed — `crate::usage_rules`.
    usage_following: crate::usage_rules::Following,
    /// How long each workflow step usually takes, and which Jobs are drawn amber. Never written down — `crate::step_stalls`.
    step_times: crate::step_stalls::StepTimes,
    /// Which Jobs have a person's run out in their worktree, and how to stop
    /// it. Never written down, for `pressing`'s reason — `crate::rehearsing`.
    rehearsals: crate::rehearsing::Rehearsals,
    /// Which servers Fleet holds, a Job's and the main checkout's, and the last
    /// of each that ended. Never written down, for `rehearsals`' reason —
    /// `crate::servers`.
    servers: crate::servers::Servers,
    /// The native apps a Job's walks run, stopped with the walk, the Job, the slot and Fleet. Never
    /// written down — `crate::native_walks`.
    native_walks: crate::native_walks::NativeWalks,
    /// The native Bridge each walk is built as from its Job's commit, one at a time. Never written down - `crate::walk_builds`.
    walk_builds: crate::walk_builds::WalkBuilds,
    peers: Arc<dyn PeerOf>,
    /// What sends a request and the secrets it is filled with — `crate::requesting`.
    requests: crate::requesting::Requesting,
    /// The metric tokens this Mac's keychain holds, one per tool. Never written to a file, which a commit could carry.
    metric_tokens: Arc<dyn adapter_traits::RequestSecrets + Send + Sync>,
    /// What the librarian takes a feature's picture with — `crate::picture_capture`.
    capture: Arc<dyn crate::picture_capture::Capture>,
    /// The prototype parts being drawn for the phone now, in memory only — `crate::session_host::prototype_pictures`.
    prototype_drawing: crate::session_host::prototype_pictures::Drawing,
    /// What each project's metric recipes last read, in memory only — `crate::project_metrics`.
    metric_readings: crate::project_metrics::Readings,
    /// The graph recipes running now. Every graph itself is in the store: `crate::graphs`.
    graphs_running: crate::graphs::Running,
    /// The watch commands running now. Every watch itself is in the store: `crate::watches`.
    watches: crate::watches::Watches,
    /// The rebase-and-push tail, held by one Job at a time.
    ///
    /// **Every worktree is cut from one `.git`**, and whether two of them can
    /// rebase and push into it concurrently is not established — `#50` accepted
    /// the serialisation rather than discovering git's ref lockfiles by way of
    /// a Job dying at its push, unattended. So dispatch and the work run
    /// N-wide and this one part does not.
    ///
    /// **It is at the tail and not at admission.** A lock taken when a Job
    /// starts would be the single working slot again under another name; this
    /// one is taken when a Job's branch is touched and released when it has
    /// been.
    merge_end: Mutex<()>,
    /// What the sweep last found of the disk, for `get_health`. Never written down.
    disk: std::sync::Mutex<crate::sweeping::DiskState>,
    /// The Vitals page's compiler pool handle and what its last reading saw — `crate::vitals`. Memory only.
    vitals: crate::vitals::Vitals,
    /// When `origin main` was last fetched, for `get_fleet_build`. Nothing else
    /// of the build is held: the files `scripts/restart` leaves are the record.
    building: crate::building::Building,
    /// The build this process is, read as it started. See [`crate::running_build`].
    running_build: crate::running_build::RunningBuild,
    /// The offers' check, one at a time, and what was last said of them. Never written down: the offers are in the store — `crate::previewing`.
    previewing: crate::previewing::Previewing,
    /// The mod list as last published. Never written down: a rescan after a
    /// restart sets it again from the folder, and says nothing for doing so.
    mods: crate::mods::Told,
    /// The local language model once it is loaded — `crate::language_model`.
    language_model: crate::language_model::LanguageModel,
    /// The model's reads of Sessions' replies. Never written down — `crate::session_host::asks_model`.
    reply_reads: Arc<crate::session_host::asks_model::Reads>,
    /// The model's reads of whether a reply turns a Fleet tell down — `crate::session_host::tell_refusal`.
    refusal_reads: Arc<crate::session_host::asks_model::Reads>,
    /// The model's vectors of Sessions' waiting items, for folding ones that are one ask — `crate::session_host::dedup`.
    item_vectors: Arc<crate::session_host::dedup::Vectors>,
    /// The Usage page's waste and adjustments, kept five minutes — `crate::usage_memo`. Held in memory only.
    usage_memo: crate::usage_memo::Memo,
    /// The last print of each Job's For you — `crate::session_host::for_you`. Held in memory only.
    for_you_prints: std::sync::Mutex<std::collections::HashMap<String, u64>>,
    /// The model's reads of each sentence of a reply's close — `crate::session_host::extracting`.
    extract_reads: Arc<crate::session_host::asks_model::Reads<crate::session_host::extracting::Extracted>>,
    /// **This process's** run id, minted once at assembly.
    ///
    /// It names the emitter rather than a record, which is the one id a
    /// process mints for itself — and it is why a Fleet restart is visible as
    /// this value changing rather than as nothing at all.
    run: Ulid,
}
