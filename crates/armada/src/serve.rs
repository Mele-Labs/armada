//! `armada serve` — Fleet, started by hand, serving no repository until one is added.
//!
//! # The order is the specification
//!
//! 1. Read any runtime file there: refuse over a live Fleet, replace a stale one.
//! 2. Read the folder given, if one was, as an add reads it, and **refuse
//!    before taking anything.** A folder found wrong after the bind costs a
//!    port and a runtime file, both given back. None given is none served: the
//!    working directory is not a repository by default.
//! 3. Open the store and **claim the listener's port out of it** —
//!    `fleet::listener`. After the refusal above, for step 2's reason.
//! 4. Bind the listener: loopback, at the port just claimed.
//! 5. Write the runtime file carrying the port **read back from the bound
//!    listener**. Publishing a number nobody listens on gives Bridge a socket
//!    that refuses and no way to tell that from a wedged Fleet.
//! 6. Assemble a Fleet serving nothing, on the store already open. Serve the
//!    folder given, then every remembered one.
//! 7. Serve the router, and reconcile every served repository against what this
//!    process can see in a task of its own. **Reads and health answer while it
//!    runs; a command waits for it**, because it moves Jobs and a command
//!    between two of its moves would race them. When it ends, the turn loop
//!    starts on the same `Arc` the router holds, since reconciliation can admit
//!    a queued Job that needs turning whether or not anything ever connects,
//!    and then commands are let through. A reconciliation that fails stops the
//!    server. Evidence a restart found pending is ruled on in a task started
//!    here, not inside the reconciliation: its gate can take a Job's whole
//!    Checks.
//! 8. Wait to be stopped. A stop during step 7 ends its task where it stands,
//!    as a crash would. The port goes back and the file's guard removes it.
//!
//! **`exit 0` on a permanent refusal is deliberately not implemented.**
//! `docs/concepts/fleet.md` requires it of a supervised Fleet; started by hand,
//! a refusal exiting `0` reads at the terminal as success. Starting over a live
//! Fleet is not a refusal — it exits `0` and names the pid holding the port.

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use adapters::{ActionsWorkflows, ApiForge, GitVcs, HeadlessAgent};
use adapter_traits::Model;
use config::settings::{self as keys, Key, Resolved};
use config::Roster;
use fleet::repositories::Locating;
use fleet::runtime::{self, Presence, RuntimeFile, Staleness};
use fleet::{
    detect_ceiling, BindConnectProbe, Bytes, CheckBudget, Clock,
    Concurrency, Fittings, Fleet, Headroom, Host, JudgeBudget, Mint, Noticing, Polling,
    PortRange, Spare, SystemClock, TheMachine, UlidMint,
};
use fleet::signing_in::{OverHttp, SigningIn};
use ipc::ProtocolId;
use store::Store;

use crate::agent::agent_binary_named_by;
use crate::AGENT_BINARY;

/// How long the forge or the central store may take to answer one sign-in call.
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(15);

/// The store, beside the runtime file rather than inside the repository.
///
/// Job history is machine state, not repository setup: a database under
/// `.armada/` would be a file every repository Armada is pointed at has to
/// remember to ignore, and two checkouts of one repository would each have
/// their own.
pub const STORE_FILE: &str = "armada.db";

/// The strict MCP configuration every Drone is spawned against.
///
/// Outside the repository, deliberately — a Drone that could read its own MCP
/// configuration could read the address it reports evidence to, and one that
/// could write it could name a different server.
pub const MCP_FILE: &str = "mcp.json";

/// Every number Fleet runs by is a setting now, read out of settings.json
/// against `config::settings`' table: what ships, and the argument for each
/// number, sit beside its entry there. **Two readings of the file are handed
/// in.** A live dial goes in as what ships on this machine — the defaults and
/// any variable set — and Fleet puts what the file chose over it at assembly
/// and at every save or hand edit (`fleet::tuning`). A value read once at start
/// is the file's at this start, and a change to it waits for the next one.
fn whole(n: i64) -> u32 {
    u32::try_from(n).unwrap_or(0)
}

fn days(n: i64) -> Duration {
    Duration::from_secs(u64::from(whole(n)) * 24 * 60 * 60)
}

/// The range every port claim on this machine comes from: the base and the
/// granule settings.json held at start, the ceiling the platform's.
fn port_range_of(at_start: &Resolved) -> PortRange {
    PortRange::of(
        u16::try_from(at_start.get(keys::PORT_RANGE_BASE)).unwrap_or(40_000),
        detect_ceiling(),
        u16::try_from(at_start.get(keys::PORT_BLOCK_GRANULE)).unwrap_or(8),
    )
}

/// A model the table holds, at the effort another setting names.
fn model_at(name: String, effort: String) -> Result<Model, Box<dyn Error>> {
    Model::named_at(&name, fleet::tuning::effort_of(&effort)).map_err(|refused| refused.said().into())
}

/// How often the pool is looked at for tokens a killed build took with it.
const BUILD_SLOTS_LOOK: Duration = Duration::from_secs(15);

/// The machine's one pool of compiler jobs, `kept_back` fewer than the cores, and the handle Fleet resizes it through
/// when `limits.compilerCoresKeptBack` is saved. `None` where it could not be made.
fn start_build_slots(machine: &std::path::Path, kept_back: u32) -> Option<checks_runner::CompilerPool> {
    let cores = std::thread::available_parallelism().map_or(2, |cores| cores.get() as u32);
    match checks_runner::BuildSlots::open(&machine.join("build-slots.fifo"), cores, kept_back) {
        Ok(slots) => {
            println!("build slots: {} compiler jobs for the machine's {cores} cores", slots.size());
            checks_runner::offer(slots.flags());
            let sizing = slots.sizing();
            checks_runner::keep(slots, BUILD_SLOTS_LOOK, |done| {
                eprintln!(
                    "build slots: {} free, {} restored, {} trimmed{}",
                    done.free,
                    done.restored,
                    done.trimmed,
                    if done.recreated { ", fifo recreated" } else { "" }
                );
            });
            Some(sizing)
        }
        Err(why) => {
            eprintln!("build slots: not made, builds keep their own width: {why}");
            None
        }
    }
}

/// Serve until a signal says stop, adding `repository` first where one is given.
///
/// **The one argument is added, as `add_repository` would add it**, and kept
/// for the launchers that name one. Without it Fleet serves what it remembers,
/// which on a fresh install is nothing.
pub async fn serve(repository: Option<PathBuf>) -> Result<(), Box<dyn Error>> {
    // First, so every line below lands in a file that rotates: launchd's own cannot.
    log_file::keep_capped_from_env();
    let path = runtime::machine_path()?;

    let presence = runtime::read(&path)?;
    if let Presence::Running(live) = &presence {
        // Not a timeout and not a guess: the pid in that file is held by the
        // process that wrote it, so there is a Fleet, and starting a second one
        // would leave two writers over one store.
        eprintln!(
            "Fleet is already running as pid {} on port {}.",
            live.pid, live.port
        );
        return Ok(());
    }

    let machine = path
        .parent()
        .expect("the runtime file has a directory")
        .to_path_buf();
    // settings.json, read for what Fleet is started as. Read again once the
    // store is open, in case the first start carries the store's rows into it.
    let early = crate::settings::in_machine(&machine);
    // Before the port and before the runtime file. A Manifest Armada will not
    // have is a refusal that costs nothing to discover here and costs a bound
    // socket and a published file to discover later.
    let machine_facts = machine_facts(early.at_start())?;
    // The roster workflows are checked against is the one the picker offers:
    // two lists would be two answers to "is this a model this machine has".
    let kit = crate::setup::kit(std::path::Path::new(&machine_facts.home))?;
    let roster = Roster::of(&machine_facts.models.models);
    // Reads a folder a person adds, and holds every served `armada.yml`'s watch.
    let kit_home = kit.to_string_lossy().to_string();
    let locator = Arc::new(crate::locating::Locator::at(&machine, kit, roster));
    let given = match repository {
        Some(folder) => Some(locator.located(&folder).map_err(|why| why.to_string())?),
        None => None,
    };
    println!(
        "{} — model {}",
        match &given {
            Some(located) => format!("adding {}", located.root),
            None => String::from("no repository given"),
        },
        machine_facts.models.default
    );

    let vacancy = presence
        .vacancy(&path)
        .expect("a presence that is not running yields a vacancy");
    match vacancy.replacing() {
        Some(Staleness::PidDead) => {
            println!("replacing a runtime file left by a Fleet that did not exit cleanly");
        }
        Some(Staleness::PidHeldByAnother { .. }) => {
            println!("replacing a runtime file whose pid now belongs to something else");
        }
        None => {}
    }

    // The store, opened here rather than inside `assemble`: the port this
    // process binds is claimed out of it, and a claim needs a store to be made
    // in. Everything above this line refuses without having taken anything.
    std::fs::create_dir_all(&machine)?;
    // **Before anything that can start a build**: every Drone, Session, scout,
    // Check and seed warm-up Fleet spawns from here takes its compiler jobs
    // from this one pool. A Fleet that cannot make it builds as it did, at a
    // width each, and says so.
    let compilers = start_build_slots(&machine, whole(early.now().get(keys::COMPILER_CORES_KEPT_BACK)));
    let mut store = Store::open(&machine.join(STORE_FILE))?;
    if !store.unknown_migrations().is_empty() {
        println!(
            "the database has migrations this build does not know, all additive, so it is opened: {}",
            store.unknown_migrations().join(", ")
        );
    }

    // The store's saved limits and preferences, carried into settings.json at
    // the first start that finds no file, and never read again after.
    match fleet::settings::migrated(&store, &machine.join(crate::settings::SETTINGS_FILE)) {
        Ok(moved) if moved.is_empty() => {}
        Ok(moved) => println!("settings.json written from the store's saved rows: {}", moved.join(", ")),
        Err(why) => eprintln!("{why}"),
    }
    let settings = crate::settings::in_machine(&machine);
    if let Some(refused) = settings.refused() {
        eprintln!("{} was not taken: {refused}", settings.path().display());
        eprintln!("Fleet starts on the last good copy, or the shipped settings where it has none; correct the file");
    }
    for key in settings.now().saved().document().keys().filter(|key| config::settings::entry(key).is_none()) {
        println!("settings.json names `{key}`, which this build does not have: it is kept and not read");
    }
    let at_start = settings.at_start().clone();
    // The tables that prune on write are told how much to keep before anything writes to one.
    let whole_of = |value: i64| u32::try_from(value).unwrap_or(u32::MAX);
    store.keeping(store::Retention {
        timeline_days: whole_of(at_start.get(keys::TIMELINE_DAYS)),
        mac_act_run_days: whole_of(at_start.get(keys::MAC_ACT_RUN_DAYS)),
        vitals_hours: whole_of(at_start.get(keys::VITALS_HOURS)),
        request_runs: usize::try_from(at_start.get(keys::REQUEST_RUNS)).unwrap_or(usize::MAX),
    });
    let turn_interval = Duration::from_millis(u64::from(whole(at_start.get(keys::TURN_INTERVAL_MS))));

    // One range for every claim on this machine — a Job's span, the main
    // checkout's, and this one. Its ceiling is detected from the platform's
    // ephemeral floor, so nothing here hands out a port the kernel will also
    // assign. See `fleet::ports`.
    let port_range = port_range_of(&at_start);
    // Bound at the port just claimed, and claimed again where something took
    // it first. The port written into the file is still read back from the
    // listener rather than taken from the claim, so it is a port something is
    // listening on by construction.
    let listener = fleet::bound_listener(
        &mut store,
        port_range,
        &BindConnectProbe,
        SystemClock::new().now(),
    )?;
    listener.set_nonblocking(true)?;
    let listener = tokio::net::TcpListener::from_std(listener)?;
    let bound = listener.local_addr()?;

    let published = RuntimeFile::publish(vacancy, bound.port(), ProtocolId::current())?;
    println!(
        "Fleet running: pid {}, port {}, protocol {} — {}",
        published.file().pid,
        published.file().port,
        published.file().protocol_id,
        published.path().display()
    );

    // Two things need this Fleet and both get it. The router serves it and the
    // loop below turns it; a Fleet only one of them could hold would be either
    // unserved or — as it was — dispatched and never settled.
    let models_reader = Arc::new(crate::agent::AgentModels { agent: machine_facts.agent.clone(), path: machine_facts.path.clone() });
    let install_path = machine_facts.path.clone();
    // Kit's shared home writes into the person's own folders, so it is handed what assembly consumes.
    let (person_home, kit_dir) = (machine_facts.home.clone(), kit_home.clone());
    let fleet = assemble(
        &machine,
        store,
        bound.port(),
        machine_facts,
        kit_home,
        Arc::clone(&locator) as Arc<dyn Locating>,
        settings,
    )?;
    let fleet = Arc::new(fleet);
    // The Phone Gateway, on a listener of its own, while the Mac is opted in.
    let phone = Arc::new(crate::pocketing::Phone::new(&machine, bound.port()));
    // Pairing through his store: the stores Fleet's projects name that this Mac joined. Weak, as Fleet holds the
    // Phone in turn.
    phone.reaching_stores_with(Arc::new(crate::pocketing::StoresFromFleet {
        joined: {
            let fleet = Arc::downgrade(&fleet);
            Arc::new(move || fleet.upgrade().map(|fleet| fleet.stores_joined_here()).unwrap_or_default())
        },
        client_id: {
            let fleet = Arc::downgrade(&fleet);
            Arc::new(move || fleet.upgrade().map(|fleet| fleet.sign_in_client_id()).unwrap_or_default())
        },
    }));
    fleet.switching_phone_with(Arc::clone(&phone) as Arc<dyn fleet::phone::PhoneSwitch>);
    // The compiler pool, resized from here on when its setting is saved.
    if let Some(compilers) = compilers {
        fleet.pooling_compilers_with(compilers);
    }
    phone.start_if_marked();
    // Kit's pieces on this Mac, which cross to his other Macs over the link.
    fleet.sharing_home_with(fleet::home::HomeFittings {
        mods: Arc::new(adapters::Folder::at(machine.join("mods"))),
        kit: Arc::new(adapters::Folder::at(&kit_dir)),
        harness: Arc::new(adapters::AgentHome::at(&person_home, &install_path)),
    });
    // Asked of the agent CLI once the listener is up, off this path: Fleet serves the built-in
    // names, saying it has not read them, until the answer is in.
    fleet.reading_models_with(models_reader);
    tokio::spawn({
        let fleet = Arc::clone(&fleet);
        async move { fleet.models_asked().await }
    });
    // Where the second harness's proxy key is kept, and where its sign-in stands, read the same way:
    // after the listener is up, said on the stream once it is in.
    fleet.keeping_proxy_keys_with(Arc::new(adapters::CodexProxyKeys));
    tokio::spawn({
        let fleet = Arc::clone(&fleet);
        async move { fleet.harness_sign_in_read().await }
    });
    // The browser the Playwright tool drives, installed once per start where this Mac has none. A
    // Job started after it ends is told the shell; one started before is told how to install it.
    tokio::task::spawn_blocking(move || {
        if adapters::browser_shell::ensure_installed(&install_path) == adapters::browser_shell::Install::Failed {
            eprintln!("  no headless browser was installed: {}", adapters::browser_shell::INSTALL_COMMAND);
        }
    });
    // A save or a hand edit to settings.json, handed to Fleet once it settles.
    let _settings_watch = crate::settings::watched_by(
        Arc::clone(&fleet),
        machine.join(crate::settings::SETTINGS_FILE),
    );
    // Before any repository is served, so every watch hands its re-read to Fleet.
    locator.bind(&fleet);

    // **Nothing runs until this has.** A Job the store says was running is
    // asked about: a Drone is spawned into a session of its own, so it outlives
    // the Fleet that started it and may still be working. What is gone is
    // `interrupted`; what is still there is adopted, and the Job carries on
    // with a Drone nothing can speak to.
    // The folder given, then the repositories added before this start, so their
    // Jobs are reconciled too. Records move and watches start as each is served.
    if let Some(located) = given {
        if let Err(why) = fleet.served_at_start(located).await {
            eprintln!("  the repository given is not served: {why}");
        }
    }
    for why in fleet.served_again().await {
        eprintln!("  a remembered repository is not served: {why}");
    }
    // **Served before it has reconciled**: reconciliation reads and moves every
    // Job, and the listener answered nothing for all of it. Reads and health
    // answer at once; a command waits on `reconciliation`, so nothing races the
    // Job moves below. `api::Reconciliation`. A Job's gate is not part of it.
    let reconciliation = api::Reconciliation::begun();
    let events = fleet.events();
    // The loops that move Jobs start inside the boot, after `reconcile`, and
    // only then are commands let through.
    let boot = {
        let fleet = Arc::clone(&fleet);
        let events = events.clone();
        move |reconciliation: api::Reconciliation| async move {
            // An app's own copy of the mod, before any Job reads it: filled on a fresh install and
            // replaced when an update brings another version.
            fleet.mod_filled_at_start().await;
            let reconciled = match fleet.reconcile().await {
                Ok(reconciled) => reconciled,
                Err(why) => return Err(why.to_string()),
            };
            // **Sessions taken back, not restarted.** A hosted session's agent
            // runs under a keeper that outlives Fleet; reattaching replays what
            // it said while Fleet was down.
            let kept = fleet.reattached_sessions().await;
            if kept > 0 {
                println!("  {kept} hosted job(s) reattached to a keeper that outlived the last Fleet");
            }
            // The Jobs' terminals the same way: their shells ran on under keepers, and come back under
            // the ids they had before any watch listens to one.
            let terminals = fleet.reattached_terminals().await;
            if terminals > 0 {
                println!("  {terminals} job terminal(s) reattached to a keeper that outlived the last Fleet");
            }
            // A hand off the last Fleet stopped partway is finished or put back, so one Job is live.
            let healed = fleet.handoffs_healed().await;
            if healed > 0 {
                println!("  {healed} hand off(s) the last Fleet left partway settled");
            }
            // Each project's settings of the Operator, written once for the first mate's contract draft.
            let kept = fleet.first_mate_settings_kept().await;
            if kept > 0 {
                println!("  {kept} project(s)' Operator settings written under first-mate/ for the first mate");
            }
            // Said only where it happened: every boot after the one that converted
            // them prints nought, and a line saying so every time would be noise.
            if reconciled.recognised > 0 {
                println!(
                    "  {} Link on a Studio is now the Issue, Pull request or Epic its address names",
                    reconciled.recognised
                );
            }

            // What happens to Jobs, Sessions, pull requests and slots, kept with its instant
            // for the Cockpit's timeline. Before anything can start one.
            fleet::timeline::keep_timeline(Arc::clone(&fleet));
            // A Session's step, the nudge for one skipped, and the judge at a step's boundary.
            fleet::rail_following::keep_the_rail(Arc::clone(&fleet));
            // What calls the person and which of it he has not opened, told as `calls.changed` after every row and merge line.
            fleet::standing_calls::keep_the_calls(Arc::clone(&fleet));
            // The parent of a Session its agent started is told when that one needs the owner, ends or merges.
            fleet::linked_following::keep_the_linked(Arc::clone(&fleet));
            // The map of the Jobs a Job started is told to move for each Job above one whose row did.
            fleet::job_map::keep_the_job_maps(Arc::clone(&fleet));
            // A project's session is told when any hosted Job ends or one of its pull requests merges, from here on.
            fleet::project_session::keep_the_ends_told(Arc::clone(&fleet)).await;
            // What a Job holds, standing in its lifecycles' states, read from the events Fleet hears.
            fleet::lifecycles::keep_the_lifecycles(Arc::clone(&fleet));
            // What happens to a Job, handed to the rules it started with.
            fleet::lifecycles::keep_the_rules(Arc::clone(&fleet));
            // The gates its plan names, kept as Fleet sees each close.
            fleet::gate_keeping::keep_the_gates(Arc::clone(&fleet));
            // A done claim's retro, written once its turn ends, and his Yes ending a Job once its pull request merges.
            fleet::done_claims::keep_the_done_claims(Arc::clone(&fleet));
            // A run's state, told to Bridge after each of its servers' own facts.
            fleet::app_runs::keep_the_runs(Arc::clone(&fleet));
            // The threads clients read are followed, and a change to one is told as a tail.
            fleet::thread_keeping::keep_the_threads(Arc::clone(&fleet));
            // A Session dispatched to wait on another starts when the condition it named is met.
            fleet::after_following::keep_the_waiting(Arc::clone(&fleet));
            // Main and the open pull requests, on the merge notice's interval but not
            // behind a turn, which waits on every Job's Checks.
            fleet::main_ci::keep_reading_main(
                Arc::clone(&fleet),
                turn_interval,
                |why| eprintln!("main was not read: {why}"),
            );
            // A Job's open pull request is read again the moment the forge says it changed. The reading
            // above stays what it is: this is only earlier, and an account without events never sees it.
            fleet::pull_hearing::keep_hearing_pulls(
                Arc::clone(&fleet),
                Arc::new(adapters::ApiPullEvents::shared()),
                |line| eprintln!("{line}"),
            );
            // Each Job's watches: a command run when due, on a timer of their own, and the notices they owe.
            fleet::watches::keep_running_watches(Arc::clone(&fleet), fleet::watches::EVERY);
            // Pull requests and issues, for the same reason: a landing is told to its Job
            // without waiting behind a Check.
            fleet::notice_loop::keep_noticing(
                Arc::clone(&fleet),
                turn_interval,
                |why| eprintln!("a pull request or issue was not read: {why}"),
            );
            // Each served repository's merge line, published when its hub moves.
            fleet::merge_lines::keep_reading(
                Arc::clone(&fleet),
                events.clone(),
                fleet.timeline().clone(),
                fleet::merge_lines::EVERY,
            );
            // Each backlog Fleet writes to, synced after a write is seen in it and on a timer.
            fleet::backlog_syncing::keep_syncing(
                Arc::clone(&fleet),
                fleet::backlog::LOOK_EVERY,
                |said| eprintln!("{said}"),
            );
            // A review asked of him by name, told once a request as a call, every five minutes.
            fleet::review_requests::keep_asking_for_reviews(
                Arc::clone(&fleet),
                fleet::review_requests::EVERY,
                |said| eprintln!("{said}"),
            );
            // `GET /worktrees` kept in memory and read again behind its requests.
            fleet::keep_worktrees_warm(Arc::clone(&fleet));
            // A hosted session refused a slot for a full pool, leased one when one frees.
            fleet::session_host::queueing::keep_granting_slots(
                Arc::clone(&fleet),
                fleet::session_host::queueing::EVERY,
            );
            // The mods folder, rescanned so a mod a session wrote reaches Bridge.
            fleet::mods::keep_reading(Arc::clone(&fleet), fleet::mods::EVERY);
            // The agent CLI updates itself under a running Fleet, and its names then mean newer models.
            fleet::models_read::keep_reading_models(Arc::clone(&fleet), fleet::models_read::EVERY);
            // The local language model, fetched into the machine directory the first time, then loaded.
            fleet::language_model::keep_loading(
                Arc::clone(&fleet),
                machine.join("models"),
                adapters::language_model::load,
                |said| eprintln!("  {said}"),
            );
            // Build output, trimmed in every checkout of each served repository and reclaimed when the disk runs short.
            fleet.keep_sweeping(|said| eprintln!("{said}"));
            // The Vitals page's reading of the machine, every `timeouts.resourcePollSeconds`, kept a day.
            fleet::vitals::keep_reading_vitals(Arc::clone(&fleet));
            fleet::keep_ending_orphans(fleet::orphans::EVERY, |said| eprintln!("{said}"));
            reconciliation.finished();
            // After every loop that moves a Job runs and commands are let through, so a Job whose
            // process died with a turn open is started into a Fleet that can answer it.
            tokio::spawn({
                let fleet = Arc::clone(&fleet);
                async move { fleet.open_turns_started().await }
            });
            Ok(())
        }
    };
    // Each minute's events by kind and Job, to be read against `BACKLOG`. #1759.
    let clock = SystemClock::new();
    api::tally_every(events.clone(), api::TALLY_EVERY, move |tally| {
        eprintln!("{} {tally}", clock.now().as_str());
    });
    let run_id = ipc::RunId::carried(UlidMint::new().ulid().as_str());
    // Kept past the move below, for the main checkout's own port span: its
    // release happens here, once, after the turn loop has drained — not from
    // inside a Fleet method the way a Job's own release is, because there is
    // no Job whose transition would carry it. See `fleet::ports`.
    let fleet_for_shutdown = Arc::clone(&fleet);
    // The boot is handed the only holder, so a boot that fails or is ended answers every command
    // waiting on it. `booting::serve_reconciling`.
    let app = move |reconciliation: &api::Reconciliation| {
        api::router(api::Served::sharing(fleet, run_id, events).reconciling(reconciliation))
    };
    println!("serving {} on {bound}", api::SERVED.len());

    // **With connect info**, because a Session's call is attributed by the process on the other
    // end of its connection and `ConnectInfo` is how that peer reaches the handler. See
    // `fleet::peer`.
    // Stopped while still reconciling, the task is ended where it stands: what it leaves half
    // done is what a crash leaves, and the next boot repairs it.
    // **Every held ask is answered the moment a stop arrives**: graceful shutdown waits on the
    // calls in flight, and one held for a person would keep it waiting until Fleet is killed. #2663.
    let asking = Arc::clone(&fleet_for_shutdown);
    let stop = async move {
        stop_requested().await;
        asking.asks_ended_for_stop();
    };
    crate::booting::serve_reconciling(listener, reconciliation, app, stop, boot).await?;

    // After teardown, never before it: the turn in flight has finished. **No server is stopped
    // here**: a Job's or the main checkout's leads a session of its own and the next Fleet
    // adopts it, so a checkout with one up keeps its span. `docs/concepts/fleet.md`, *Servers*
    // — the main checkout's span is held for as long as Fleet runs, and released once, here.
    fleet_for_shutdown.released_checkout_ports().await;
    // A native walk is a window on this Fleet's port, so it does not outlive it, unlike a server.
    fleet_for_shutdown.native_walks_stopped();
    // A build held for its turn is stopped, and nothing but a Fleet continues it.
    fleet_for_shutdown.builds_released();
    // Fleet's own listener port, given back beside the main checkout's span
    // and at the same moment. A release that does not happen — a crash — is
    // not a port lost: the next start reads the row and takes the port up
    // again once the probe agrees nothing is on it. See `fleet::listener`.
    fleet_for_shutdown.released_listener_port().await;

    // Dropping it removes the file, which is what makes this a clean exit. An
    // exit that skips the drop leaves the file stale, and the next start
    // replaces it — the two halves of the same rule.
    drop(published);
    println!("Fleet stopped");
    Ok(())
}

/// The three things Fleet reads out of its own environment.
///
/// **Read before the bind**, with the repository's setup, so that a machine
/// that is not set up refuses without having taken a port or published a
/// runtime file. They are the only values below that come from the process
/// rather than from a repository or from a constant.
struct MachineFacts {
    /// The operator's home. The agent CLI reads its credentials from it, which
    /// is the confinement's known floor — see `fleet::HostPaths`.
    home: String,
    /// Who the operator is. **The agent CLI will not authenticate without it**,
    /// however readable its credentials are — measured against a live Drone,
    /// where `USER` was the only difference between working and
    /// `Not logged in`. Read here with the others so a machine missing it
    /// refuses before the bind rather than at spawn.
    user: String,
    /// What a Drone's `PATH` is set to. Assembled here, and handed both to the
    /// Drone and to the probe below, so the `PATH` a named binary is looked for
    /// on is the `PATH` it will be run from.
    path: String,
    /// The headless agent CLI. The settings default unless
    /// [`AGENT_BINARY`] names one — **an override, not a requirement.**
    agent: HeadlessAgent,
    /// The Codex CLI, where it is installed: a Job may name it whatever `harness.agent` says.
    codex: Option<String>,
    /// What a Job naming no harness runs on.
    harness: adapters::HostedHarness,
    /// The models a Job may name, and the one it gets when it names none. The
    /// same shape as `agent`, and the second half of the same missing piece:
    /// until this was read, a proposal with no model was stored and died at
    /// dispatch as "no model was named".
    models: ipc::ModelChoices,
}

fn machine_facts(settings: &Resolved) -> Result<MachineFacts, Box<dyn Error>> {
    let home = std::env::var("HOME")?;
    let user = std::env::var("USER")?;
    let own = this_binary().and_then(|exe| Some(exe.parent()?.to_string_lossy().to_string()));
    let path = drone_path_over(
        &home,
        &std::env::var("PATH").unwrap_or_default(),
        &settings.get(keys::HARNESS_DRONE_PATH),
        own.as_deref(),
    );
    // Unnamed is the ordinary case and the adapter's default answers it. Named
    // and wrong is somebody having tried to point Fleet at something, and is
    // refused here — before the port, before the runtime file.
    let binary = config::settings::entry(keys::HARNESS_BINARY_PATH.name()).expect("in the table");
    let named = match (settings.overridden_by_env(binary), settings.chosen(keys::HARNESS_BINARY_PATH)) {
        (Some(_), _) => Some((settings.get(keys::HARNESS_BINARY_PATH), AGENT_BINARY)),
        (None, Some(chosen)) if !chosen.trim().is_empty() => Some((chosen, "harness.binaryPath in settings.json")),
        _ => None,
    };
    let agent = agent_binary_named_by(named, &path)?;
    // Not probed. Whether a model name is one this account may use is a
    // question only the vendor answers, and asking it would put a network call
    // before the bind.
    let models = ipc::ModelChoices {
        runs_on: Vec::new(),
        models: settings.models(),
        default: settings.get(keys::MODELS_DEFAULT),
        session: settings.get(keys::MODELS_SESSION),
        harnesses: settings.options_of(config::settings::entry(keys::HARNESS_AGENT.name()).expect("in the table")),
        offered: Vec::new(),
        read: ipc::ModelsRead::default(),
    };
    let codex = crate::agent::codex_on_path(&path);
    let harness = crate::agent::harness_chosen(&settings.get(keys::HARNESS_AGENT), codex.as_deref());
    Ok(MachineFacts {
        home,
        user,
        path,
        agent,
        codex,
        harness,
        models,
    })
}

/// The Fleet `serve` assembles.
type Served = Fleet;

/// Everything Fleet is made of, resolved once, here.
///
/// The clock, the mint, the two host paths and the agent binary are all
/// resolved at this one point and handed down. Nothing below reads its own
/// inputs from the process — which is what lets `fleet` be driven by a test
/// that plants a fixed instant and a countable id.
fn assemble(
    machine: &std::path::Path,
    store: Store,
    port: u16,
    facts: MachineFacts,
    kit_home: String,
    locator: Arc<dyn Locating>,
    settings: fleet::settings::MachineSettings,
) -> Result<Served, Box<dyn Error>> {
    // What ships on this machine, for every live dial; the file's own values
    // are Fleet's to put over them. `at_start` is for what is read once.
    let shipped = settings.shipped();
    let at_start = settings.at_start().clone();
    let port_range = port_range_of(&at_start);
    let MachineFacts {
        home,
        user,
        path,
        agent,
        codex,
        harness,
        models,
    } = facts;
    // The proxy the second harness signs in through, kept in the Keychain by a sign-in before this
    // start. Asked only where that harness is installed, so a Mac without it never asks the Keychain.
    let codex_proxy = match codex.as_ref().map(|_| adapters::CodexProxyKeys.proxy()) {
        Some(Ok(proxy)) => proxy,
        Some(Err(why)) => {
            eprintln!("  the harness's proxy was not read from the Keychain: {why}");
            None
        }
        None => None,
    };

    // The machine directory was created before the store was opened in it.
    // Where Fleet keeps its own copy of a Job's attachments, outside every
    // worktree — `drafted()` writes here at proposal time and `dispatch`
    // copies from here into the worktree a Drone can see.
    let attachments_dir = machine.join("attachments");
    std::fs::create_dir_all(&attachments_dir)?;
    let keepers_dir = fleet::session_host::keepers_dir(&machine, std::path::Path::new(&home), &user)?;

    // A Studio's frames, beside the Studio's records rather than inside the
    // database — a screenshot in a row is read on every graph read. `#1290`.
    let studio_frames_dir = machine.join("studios");
    std::fs::create_dir_all(&studio_frames_dir)?;

    // The Operator's journal of the week, a markdown file per week, which every call of its reads.
    let operator_journal_dir = machine.join("operator").join("journal");

    // The mods, one folder each. Made here so a person has somewhere to look; a
    // session that scaffolds one makes it again if it is gone.
    let mods_dir = machine.join("mods");
    std::fs::create_dir_all(&mods_dir)?;
    // The mod an app carries beside this binary, where this is an app's. A symlinked `armada`, such
    // as the one the installer links, is followed to the app first.
    let mod_bundle = this_binary().and_then(|exe| adapters::agent_mod::bundle_beside(&exe));

    // Where the machine's agent-facing files sit: the Session door and the scout's servers are
    // written beside this path.
    let mcp_config = machine.join(MCP_FILE);

    // The Judge and the Jobs' host both run the program the Drone runs, so a
    // machine that named one through the override names all three — a second
    // variable would let any pair disagree about which binary is installed.
    let judge_binary = agent.program().to_string();
    let judge_model = model_at(shipped.get(keys::MODELS_JUDGE), shipped.get(keys::EFFORT_JUDGE))?;
    let proposer_model = model_at(shipped.get(keys::MODELS_PROPOSER), shipped.get(keys::EFFORT_PROPOSER))?;
    let retro_model = model_at(shipped.get(keys::MODELS_RETRO), String::new())?;
    // The client is built with its waits in it, on its first call, so they are said before anything makes it.
    adapters::GitHubApi::timed(
        at_start.get(keys::FORGE_CONNECT_SECONDS),
        at_start.get(keys::FORGE_REQUEST_SECONDS),
        at_start.get(keys::FORGE_DOWNLOAD_SECONDS),
        at_start.get(keys::FORGE_BACKOFF_SECONDS),
        Duration::from_secs(60 * u64::try_from(at_start.get(keys::FORGE_BACKOFF_MAX_MINUTES)).unwrap_or(0)),
    );
    // One client for every forge call Fleet makes, so they share its connections.
    let forge = ApiForge::new();
    // A provider no tracker here answers to is looked up among the machine's tracker mods, then the built-in ones.
    let mod_switches = fleet::mods::ModSwitches::default();
    let tracker_mods = fleet::mods::TrackerMods::in_dir(mods_dir.clone(), mod_switches.clone()).with_built_ins(fleet::mods::BuiltIns::compiled());
    let trackers = forge.trackers().taught_by(Arc::new(tracker_mods));
    let fleet = Fleet::assembled(Fittings {
        store,
        harness: Arc::new(agent),
        vcs: Arc::new(GitVcs::with_forge(forge.clone()).seeding(crate::leasing::seed)),
        work: Arc::new(GitVcs::with_forge(forge)),
        clock: Arc::new(SystemClock::new()),
        mint: Arc::new(UlidMint::new()),
        starting_in: None,
        host: Host {
            path,
            home: home.clone(),
            user,
            mcp_config: mcp_config.to_string_lossy().to_string(),
            attachments_dir: attachments_dir.to_string_lossy().to_string(),
            keepers_dir: keepers_dir.to_string_lossy().to_string(),
            terminal_keeper: fleet::terminal_keeping::Starting::this_binary(std::path::Path::new(&home)),
            studio_frames_dir: studio_frames_dir.to_string_lossy().to_string(),
            operator_journal_dir: operator_journal_dir.to_string_lossy().to_string(),
            mods_dir: mods_dir.to_string_lossy().to_string(),
            mod_bundle: mod_bundle.map(|bundle| bundle.to_string_lossy().to_string()),
            mod_switches,
            built_in_mods: fleet::mods::BuiltIns::compiled(),
            kit_home,
            // `judge_binary`'s reason: the same override reaches the Jobs' host.
            // `#943`.
            agent_binary: judge_binary.clone(),
            codex_binary: codex,
            codex_proxy,
            harness,
            // The port the listener actually bound, which is the same one
            // written into `mcp.json` above — one value, so a Drone's
            // connection to the address it was given is the connection Fleet
            // matches its port against. See `fleet::peer`.
            port,
        },
        locating: locator,
        // The setup a person already has, read from their own home to be shown
        // in Kit — `#1491`. **It reads and cannot write**, and nothing it
        // returns can reach a Drone: `adapters::mcp` writes a Drone's servers
        // from `core_model::a_drone_resolves` and from nothing else.
        setup: Arc::new(
            adapters::ExistingSetup::over(adapters::Home::at(&home), &home)
                .in_repositories(|root| Box::new(adapters::Home::at(root))),
        ),
        port_range,
        run_log_retention: days(shipped.get(keys::RUN_LOG_DAYS)),
        action_authority: match shipped.get(keys::WORDS_CAN_ACT) {
            true => fleet::on_your_words::Authority::Acting,
            false => fleet::on_your_words::Authority::ReadOnly,
        },
        ask_hold: fleet::asks::AskHold::of(at_start.get(keys::ASK_HOLD_SECONDS)),
        // The kernel, because the question is which process holds a socket.
        // `fleet::peer` holds the measurement that chose it over `lsof`.
        peers: Arc::new(fleet::peer::Kernel),
        concurrency: Concurrency::of(whole(shipped.get(keys::DRONES_AT_ONCE)) as usize),
        // The shell, not a platform crate: `fleet::headroom` carries the
        // argument, which is `fleet::process`'s and is about one spelling on
        // both platforms rather than about convenience.
        // The operator's home, for this one bundled reading. A Job's own
        // repository is read at admission, on its own volume — `fleet::admitting`.
        machine: Arc::new(TheMachine::watching(&home)),
        headroom: Headroom::of(
            Spare::percent(whole(shipped.get(keys::MEMORY_SPARE_PERCENT))),
            Bytes::gibibytes(u64::from(whole(shipped.get(keys::DISK_FLOOR_GIB)))),
        ),
        checks_at_once: fleet::ChecksAtOnce::of(whole(shipped.get(keys::CHECKS_AT_ONCE)) as usize),
        check_slots: crate::declared::machine_slots_for_fleet(),
        polling: Polling::every(shipped.get(keys::RESOURCE_POLL_SECONDS)),
        noticing: Noticing::every(shipped.get(keys::MERGE_NOTICE_SECONDS)),
        budget: CheckBudget::of(shipped.get(keys::CHECK_SECONDS)),
        // The same CLI, invoked as a call rather than as a session. The
        // spelling of the model is the adapter's; this crate never learns it.
        judge: Arc::new(HeadlessAgent::at(judge_binary)),
        judge_budget: JudgeBudget::of(shipped.get(keys::JUDGE_SECONDS)),
        proposer_budget: JudgeBudget::of(shipped.get(keys::PROPOSER_SECONDS)),
        judge_model,
        proposer_model,
        retro_model,
        // The tracker and link reader each repository's Manifest chose; the
        // forge's own where it chose none. #91.
        trackers: Arc::new(trackers),
        // The one CI provider Scan follows; the rest read as not followed.
        ci_configuration: Arc::new(ActionsWorkflows),
        models,
        events: api::Broadcaster::new(),
        session_quiet: at_start.get(keys::SESSION_QUIET_SECONDS),
        // The forge's device flow and the central store, in the machine
        // directory. Neither is reached until a person starts a sign-in, and
        // both are made for each call so none is held across an async worker.
        signing_in: SigningIn::new(
            machine,
            Arc::new(adapters::ForgeSignIn::new(SIGN_IN_TIMEOUT)),
            Arc::new(OverHttp::within(SIGN_IN_TIMEOUT)),
            Arc::new(SystemClock::new()),
        ),
        // A claim on a red main reaches the store the same way, and a take waits on it.
        reaching: Arc::new(fleet::red_claim::OverTheWire::within(fleet::red_claim::STORE_TIMEOUT)),
        // A store's deploy tries the tunnel's Cloudflare sign-in first, and keeps a token he pasted in
        // his own keychain.
        deploying: {
            let tunnel_machine = machine.to_path_buf();
            fleet::store_deploy::Deploying {
                cloudflare: Arc::new(adapters::HttpCloudflare::new(fleet::store_deploy::CLOUDFLARE_TIMEOUT)?),
                tokens: Arc::new(adapters::KeychainCloudflareTokens::new()),
                tunnel: Arc::new(move || pocket::tunnel_sign_in(&tunnel_machine)),
                script: Arc::from(adapters::STORE_WORKER),
                token_page: adapters::CLOUDFLARE_TOKEN_PAGE.to_string(),
            }
        },
        settings,
        // Requests' secret variables are kept in the person's own keychain: never in a file,
        // which a commit or a package could carry.
        requests: fleet::requesting::Requesting {
            sender: Arc::new(adapters::HttpRequests::within(fleet::requesting::TIMEOUT)),
            secrets: Arc::new(adapters::KeychainSecrets::in_default_keychain()),
            shell: Arc::new(adapters::LoginShell::new()),
        },
        // A project's metric tokens: one keychain item per tool, never in a file.
        metric_tokens: Arc::new(adapters::KeychainSecrets::metric_tokens_in_default_keychain()),
        // A feature's picture: Playwright's headless shell, or the kept native Bridge's walk check.
        capture: Arc::new(fleet::picture_capture::Headless),
    });
    Ok(fleet)
}

/// The two per-user directories on a Drone's `PATH`, before the system ones.
///
/// `.cargo/bin` is where a repository's Checks find their toolchain.
/// `.local/bin` is **where the agent CLI's own native installer puts it** — a
/// Drone spawned without it died with *no such file or directory* on a machine
/// where the CLI was installed the ordinary way, because none of the six system
/// directories below is where that installer writes.
const PER_USER_DRONE_PATH: &[&str] = &[".cargo/bin", ".local/bin"];

/// This binary's own path, a symlink to it followed: the installer links `armada` into `~/.local/bin`
/// and the app's own folder is where the binary is.
fn this_binary() -> Option<std::path::PathBuf> {
    std::env::current_exe().ok()?.canonicalize().ok()
}

/// The `PATH` a Drone gets: the per-user directories above, then the standard
/// system locations.
///
/// Assembled rather than inherited. Adding an entry is a deliberate edit here,
/// which is the point — the list is a diff, not a default.
#[cfg(test)]
pub(crate) fn drone_path(home: &str) -> String {
    drone_path_with(home, "")
}

/// [`drone_path_over`] with the system directories settings.json ships.
#[cfg(test)]
pub(crate) fn drone_path_with(home: &str, inherited: &str) -> String {
    let shipped = config::settings::Resolved::default().get(keys::HARNESS_DRONE_PATH);
    drone_path_over(home, inherited, &shipped, None)
}

/// The per-user directories, Fleet's own `PATH`, then `system` —
/// `harness.dronePath` in settings.json. **The owner's toolchain, as his shell has it** (8 Oct 2026):
/// a Session started without nvm, pnpm or mise on its `PATH` went looking with
/// `find /`, and its context7 and gitnexus servers did not start. He chose that
/// Drones load all his user settings; their `PATH` follows. Fleet's `PATH` is
/// the one `scripts/restart` wrote from his shell. Relative entries and
/// repeats are dropped.
///
/// **`own` goes first**: the folder this binary runs from, so `armada` resolves for a Job whichever
/// way it was installed. An app's is `Contents/Resources/bin`, which no other entry is.
pub(crate) fn drone_path_over(home: &str, inherited: &str, system: &[String], own: Option<&str>) -> String {
    let mut entries: Vec<String> = own.filter(|dir| dir.starts_with('/')).map(String::from).into_iter().collect();
    for dir in PER_USER_DRONE_PATH.iter().map(|dir| format!("{home}/{dir}")) {
        if !entries.contains(&dir) {
            entries.push(dir);
        }
    }
    for dir in inherited.split(':').filter(|dir| dir.starts_with('/')) {
        if !entries.iter().any(|had| had == dir) && !system.iter().any(|one| one == dir) {
            entries.push(dir.to_string());
        }
    }
    entries.extend(system.iter().filter(|dir| !entries.contains(dir)).cloned().collect::<Vec<_>>());
    entries.join(":")
}

/// Wait for either of the two signals that mean stop.
///
/// `SIGTERM` because that is what a supervisor sends, `SIGINT` because that is
/// what the terminal this is started from sends. `SIGKILL` cannot be waited on,
/// which is exactly why the unclean-exit path has to be the one that needs no
/// code.
async fn stop_requested() {
    use tokio::signal::unix::{signal, SignalKind};

    // A signal handler that will not install is a daemon that cannot be asked
    // to stop, which is worse than one that stops now.
    let mut terminate = signal(SignalKind::terminate()).expect("SIGTERM can be waited on");
    let mut interrupt = signal(SignalKind::interrupt()).expect("SIGINT can be waited on");
    tokio::select! {
        _ = terminate.recv() => {}
        _ = interrupt.recv() => {}
    }
}
