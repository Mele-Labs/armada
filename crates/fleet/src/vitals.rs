//! The Vitals page's clock and its read: one reading of the machine every `timeouts.resourcePollSeconds`, kept a day in
//! the store and told as `vitals.changed`, and `get_vitals` over a span. `docs/concepts/vitals.md`.
//!
//! **A reading is taken off the async workers**: `sysctl`, `vm_stat`, `ps` and `df` once each, a look at the Check
//! slot files and the compiler pool's fifo. Each figure that would not read is `None`, never a zero.
//!
//! **Every process is put to a Job, Fleet or other apps** ([`roots_of`]): a Job's keeper, agent and open walk name it,
//! and so does the environment of what Fleet starts for it, a Check bay car's [`crate::check_bay::JOB_ENV`] and a walk
//! build's `ARMADA_SESSION`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use adapters::leasing::Holder;
use adapters::machine_vitals::{self, Keeper, Memory, Owner, Processes, Root, Starter, Work};
use api::Refusal;
use checks_runner::{CompilerPool, LoadWindow, Short, Standing};
use config::settings::{self as keys, Resolved};
use ipc::{CompileCores, Event, Setting, Vitals as VitalsAnswer, VitalsChanged, VitalsDoing, VitalsGate, VitalsReading, VitalsShare, VitalsShort, VitalsSpan, VitalsWho, WireError};
use tokio::task::JoinHandle;

use crate::daemon::Fleet;
use crate::peer::PeerOf;

internal! {
mod changing;
mod kept;
}

/// Every limit the Vitals page draws, in the order its tiles do. Each is a whole number: a count or seconds.
pub const KEYS: &[&str] = &[
    "limits.loadLimit",
    "limits.loadWindow",
    "limits.memorySparePercent",
    "limits.memoryPressureLevel",
    "limits.checksAtOnce",
    "limits.checksWhileShort",
    "limits.checkStartSpacingSeconds",
    "limits.compilerCoresKeptBack",
    "limits.dronesAtOnce",
    "limits.diskFloorGib",
    "limits.diskReclaimFloorGib",
    "limits.queueRequeuesPerCommit",
    "limits.slotBuildTrimAfterDays",
    "limits.slotBuildCeilingGib",
    "timeouts.buildSweepSeconds",
    "timeouts.resourcePollSeconds",
];

/// A span named by no word.
const SPAN_UNKNOWN: &str = "fleet.vitals_span";

/// The most changes `get_vitals` answers with.
pub const CHANGES_SHOWN: usize = 200;

/// The longest the per-Job pass may take on one reading, in milliseconds: the 5-second reading is not held up by a count
/// of the machine that costs more than this, so a pass over it is dropped and the next reading tries again.
pub const BY_JOB_BUDGET_MS: u64 = 50;

/// A reading is never taken more often than this, whatever the setting says.
const AT_MOST_EVERY: Duration = Duration::from_secs(1);

const GB: f64 = 1_000_000_000.;
const GIB: f64 = 1024. * 1024. * 1024.;

/// What the sampler holds between readings. Memory only: a restart starts the CPU figures again.
#[derive(Default)]
pub struct Vitals {
    pool: OnceLock<CompilerPool>,
    memory_total: OnceLock<u64>,
    last: Mutex<Option<Last>>,
    /// What each process Fleet started was found to be by its environment, so each is read once.
    rooted: Mutex<HashMap<u32, Option<Root>>>,
}

/// What the reading before saw, for the figures that are a change over time.
struct Last {
    at: Instant,
    compiles: HashMap<u32, (Starter, f64)>,
    fleet_cpu: Option<f64>,
}

impl Vitals {
    pub fn pool(&self) -> Option<&CompilerPool> {
        self.pool.get()
    }

    /// Keep the pool's handle, and whether this was the first.
    pub fn pooled(&self, pool: CompilerPool) -> bool {
        self.pool.set(pool).is_ok()
    }

    fn last(&self) -> std::sync::MutexGuard<'_, Option<Last>> {
        self.last.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Everything one reading read, before it is a reading.
pub struct Taken {
    pub at_ms: i64,
    pub at: Instant,
    pub gate: checks_runner::Reading,
    pub memory: Memory,
    pub processes: Option<Processes>,
    pub disk_free: Option<u64>,
    pub slots: Option<Standing>,
    /// Asks in Fleet's own line, and how long the first has waited.
    pub places_waiting: (usize, Option<Duration>),
    pub pool: Option<(u32, Option<u32>)>,
    pub drones: u32,
    pub fleet_pid: u32,
    /// The machine put to its Jobs, counted off the async workers with the rest of the reading: [`counted`].
    pub by_job: ByJobPass,
}

/// What the per-Job pass left for a reading: [`roots_of`] and [`shares_of`] together, timed.
#[derive(Debug, Default)]
pub struct ByJobPass {
    /// Empty where the pass was skipped, or where the process table would not read.
    pub shares: Vec<VitalsShare>,
    /// Whole milliseconds the pass took. `None` where it did not run.
    pub ms: Option<u32>,
    pub skipped: bool,
}

/// A live Job as a reading names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveJob {
    pub id: String,
    pub title: String,
    /// Its agent's turn runs.
    pub working: bool,
}

/// Each Job's processes Fleet knows by pid: its keepers, by the socket each serves; its agent and its open walks,
/// from `known`; and each process Fleet started that carries a live Job in its `environment`, a walk build where it is
/// Fleet's own build. `rooted` holds what each pid's environment said, and is left with the pids still up.
pub fn roots_of(
    table: &Processes,
    fleet: u32,
    jobs: &[LiveJob],
    known: &[(u32, String)],
    environment: impl Fn(u32) -> Vec<String>,
    rooted: &mut HashMap<u32, Option<Root>>,
) -> HashMap<u32, Root> {
    let live = |id: &str| jobs.iter().any(|job| job.id == id);
    let root = |job: &str| Root { job: job.to_string(), walk_build: false };
    let mut roots: HashMap<u32, Root> = HashMap::new();
    for (pid, keeper) in table.keepers() {
        let job = match keeper {
            Keeper::Session(id) => jobs.iter().find(|job| job.id == id),
            Keeper::Terminal(stem) => jobs.iter().find(|job| terminal_hash(&job.id) == stem.split('-').next().unwrap_or_default()),
        };
        if let Some(job) = job {
            roots.insert(pid, root(&job.id));
        }
    }
    for (pid, job) in known.iter().filter(|(_, job)| live(job)) {
        roots.insert(*pid, root(job));
    }
    let under = table.under(fleet);
    rooted.retain(|pid, _| under.contains(pid));
    for pid in under {
        let found = rooted.entry(pid).or_insert_with(|| {
            let said = environment(pid);
            let value = |key: &str| said.iter().find_map(|one| one.strip_prefix(key)?.strip_prefix('=')).map(str::to_string);
            let walk_build = value(crate::build_turns::FLEETS_OWN_ENV).as_deref() == Some("1");
            value(crate::check_bay::JOB_ENV)
                .map(|job| Root { job, walk_build: false })
                .or_else(|| value(Holder::SESSION_ENV).map(|job| Root { job, walk_build }))
        });
        if let Some(found) = found.as_ref().filter(|found| live(&found.job)) {
            roots.insert(pid, found.clone());
        }
    }
    roots
}

/// To three places: a share is kept as JSON, and a figure this short reads back from it exactly.
fn thousandths(figure: f64) -> f64 {
    (figure * 1000.).round() / 1000.
}

/// The hash a Job's terminal keepers name their sockets by: `crate::terminal_keeping::Files::of`.
fn terminal_hash(job: &str) -> String {
    let files = crate::terminal_keeping::Files::of(std::path::Path::new(""), job, 0);
    files.socket.file_stem().and_then(|stem| stem.to_str()).and_then(|stem| stem.split('-').next()).unwrap_or_default().to_string()
}

/// The machine by whom it is used, as the reading carries it: each Job busiest first, then Fleet, then other apps.
pub fn shares_of(table: &Processes, fleet: u32, jobs: &[LiveJob], roots: &HashMap<u32, Root>) -> Vec<VitalsShare> {
    let uses = table.uses(fleet, roots);
    let mut shares: Vec<VitalsShare> = Vec::new();
    for (owner, used) in &uses {
        let (cores, memory_gb) = (thousandths(used.cores), thousandths(used.resident as f64 / GB));
        let share = match owner {
            Owner::Job(id) => {
                let job = jobs.iter().find(|job| job.id == *id);
                let doing = match used.busiest() {
                    Some(Work::CargoCheck) => Some(VitalsDoing::CargoCheck),
                    Some(Work::CargoBuild) => Some(VitalsDoing::CargoBuild),
                    Some(Work::Tests) => Some(VitalsDoing::Tests),
                    Some(Work::WalkBuild) => Some(VitalsDoing::WalkBuild),
                    None => job.is_some_and(|job| job.working).then_some(VitalsDoing::Agent),
                };
                let title = job.map_or_else(|| id.clone(), |job| job.title.clone());
                VitalsShare { who: VitalsWho::Job { session_id: id.clone(), title }, cores, memory_gb, doing }
            }
            Owner::Fleet => VitalsShare { who: VitalsWho::Fleet, cores, memory_gb, doing: None },
            Owner::Other => VitalsShare { who: VitalsWho::OtherApps, cores, memory_gb, doing: None },
        };
        shares.push(share);
    }
    let rank = |share: &VitalsShare| match share.who {
        VitalsWho::Job { .. } => 0,
        VitalsWho::Fleet => 1,
        VitalsWho::OtherApps => 2,
    };
    let title = |share: &VitalsShare| match &share.who {
        VitalsWho::Job { title, session_id } => (title.clone(), session_id.clone()),
        _ => Default::default(),
    };
    shares.sort_by(|a, b| rank(a).cmp(&rank(b)).then(b.cores.total_cmp(&a.cores)).then_with(|| title(a).cmp(&title(b))));
    shares
}

/// Milliseconds since the epoch, now.
pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

/// The reading `taken` makes, against what the reading before saw, which it then replaces.
pub fn reading_of(vitals: &Vitals, taken: Taken) -> VitalsReading {
    let compiles = taken.processes.as_ref().map(|table| table.compiles(taken.fleet_pid)).unwrap_or_default();
    let fleet_cpu = taken.processes.as_ref().and_then(|table| table.cpu_of(taken.fleet_pid));
    let mut last = vitals.last();
    let since = last.as_ref().map(|before| taken.at.duration_since(before.at).as_secs_f64());
    let compile_cores = match (last.as_ref(), since, &taken.processes) {
        (Some(before), Some(seconds), Some(_)) if seconds > 0. => {
            let cores = machine_vitals::compile_cores(&before.compiles, &compiles, seconds);
            let of = |starter| cores.get(&starter).copied().unwrap_or(0.);
            Some(CompileCores {
                armada_check: of(Starter::ArmadaCheck),
                fleet_build: of(Starter::FleetBuild),
                rust_analyzer: of(Starter::RustAnalyzer),
                bare_cargo: of(Starter::BareCargo),
            })
        }
        _ => None,
    };
    let fleet_cpu_percent = match (last.as_ref().and_then(|before| before.fleet_cpu), fleet_cpu, since) {
        (Some(was), Some(now), Some(seconds)) if seconds > 0. => Some((now - was).max(0.) / seconds * 100.),
        _ => None,
    };
    *last = Some(Last { at: taken.at, compiles, fleet_cpu });
    if let Some(total) = taken.memory.total {
        let _ = vitals.memory_total.set(total);
    }
    let (fleet_waiting, fleet_longest) = taken.places_waiting;
    let slots = taken.slots.unwrap_or_default();
    let longest = slots.longest.max(fleet_longest);
    let load = taken.gate.load;
    VitalsReading {
        at_ms: taken.at_ms,
        load1: load.map(|load| load[0]),
        load5: load.map(|load| load[1]),
        load15: load.map(|load| load[2]),
        busy_cores: taken.processes.as_ref().map(Processes::busy_cores),
        pressure: taken.gate.pressure,
        memory_used_gb: taken.memory.used.map(|bytes| bytes as f64 / GB),
        compressed_gb: taken.memory.compressed.map(|bytes| bytes as f64 / GB),
        swap_used_gb: taken.memory.swap_used.map(|bytes| bytes as f64 / GB),
        swap_total_gb: taken.memory.swap_total.map(|bytes| bytes as f64 / GB),
        disk_free_gib: taken.disk_free.map(|bytes| bytes as f64 / GIB),
        fleet_cpu_percent,
        check_slots_in_use: whole(slots.in_use),
        check_slots: whole(slots.of),
        checks_waiting: whole(slots.waiting + fleet_waiting),
        longest_wait_seconds: longest.map(|wait| wait.as_secs()),
        compiler_tokens_in_use: taken.pool.and_then(|(_, in_use)| in_use),
        compiler_pool: taken.pool.map(|(size, _)| size),
        drones_working: taken.drones,
        compile_cores,
        by_job: taken.by_job.shares,
        by_job_ms: taken.by_job.ms,
        by_job_skipped: taken.by_job.skipped,
    }
}

/// What a pass that made `shares` in `took` leaves for the reading: the shares and the whole milliseconds it took, or,
/// over [`BY_JOB_BUDGET_MS`], no shares and the skip. The pass is never cut off; only its result is dropped.
pub fn counted(shares: Vec<VitalsShare>, took: Duration) -> ByJobPass {
    let ms = Some(u32::try_from(took.as_millis()).unwrap_or(u32::MAX));
    if took > Duration::from_millis(BY_JOB_BUDGET_MS) {
        ByJobPass { shares: Vec::new(), ms, skipped: true }
    } else {
        ByJobPass { shares, ms, skipped: false }
    }
}

fn whole(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// What the gate does with `reading` under the limits in `settings`: `crate::limits::gate_limits`, as every Check reads it.
pub fn gate_of(reading: Option<&VitalsReading>, settings: &Resolved) -> VitalsGate {
    let limits = crate::limits::gate_limits(settings);
    let read = reading.map(|reading| checks_runner::Reading {
        load: match (reading.load1, reading.load5, reading.load15) {
            (Some(one), Some(five), Some(fifteen)) => Some([one, five, fifteen]),
            _ => None,
        },
        pressure: reading.pressure,
    });
    let short = read.and_then(|read| limits.short(&read)).map(|short| match short {
        Short::Memory { level, at } => VitalsShort::Memory { level, at },
        Short::Load { load, limit, window } => VitalsShort::Load { load, limit, window_minutes: minutes(window) },
    });
    VitalsGate { short, while_short: whole(limits.while_short) }
}

fn minutes(window: LoadWindow) -> u32 {
    match window {
        LoadWindow::One => 1,
        LoadWindow::Five => 5,
        LoadWindow::Fifteen => 15,
    }
}

/// The readings `span` draws: those inside it, up to the newest, thinned to one every `span.every_ms()`.
pub fn within(readings: Vec<VitalsReading>, span: VitalsSpan) -> Vec<VitalsReading> {
    let mut kept: Vec<VitalsReading> = Vec::new();
    for one in readings {
        if kept.last().is_none_or(|last| one.at_ms - last.at_ms >= span.every_ms()) {
            kept.push(one);
        }
    }
    kept
}

/// Take a reading every `timeouts.resourcePollSeconds`, read again after each, until the runtime ends.
pub fn keep_reading_vitals(fleet: Arc<Fleet>) -> JoinHandle<()> {
    tokio::spawn(async move {
        loop {
            if let Some(taken) = fleet.vitals_taken().await {
                fleet.vitals_kept(taken).await;
            }
            let every: Duration = fleet.machine_settings().now().get(keys::RESOURCE_POLL_SECONDS);
            tokio::time::sleep(every.max(AT_MOST_EVERY)).await;
        }
    })
}

impl Fleet {
    /// Read the machine now. `None` only where the blocking pool is gone, as at a stop.
    pub async fn vitals_taken(&self) -> Option<Taken> {
        let machine = Arc::clone(self.machine());
        let volume: Option<PathBuf> = self.repositories().served().first().map(|served| PathBuf::from(served.root()));
        let slots = self.check_places().slots().cloned();
        let pool = self.vitals().pool().cloned();
        let (jobs, known) = self.vitals_jobs().await;
        let peers = Arc::clone(self.peers());
        let rooted = std::mem::take(&mut *self.vitals().rooted.lock().unwrap_or_else(PoisonError::into_inner));
        let (mut taken, rooted) = tokio::task::spawn_blocking(move || {
            let fleet_pid = std::process::id();
            let processes = machine_vitals::processes();
            let mut rooted = rooted;
            // The whole pass is here, so the reading on the async worker only copies what it left.
            let began = Instant::now();
            let by_job = processes
                .as_ref()
                .map(|table| {
                    let roots = roots_of(table, fleet_pid, &jobs, &known, |pid| peers.environment(pid), &mut rooted);
                    counted(shares_of(table, fleet_pid, &jobs, &roots), began.elapsed())
                })
                .unwrap_or_default();
            let taken = Taken {
                at_ms: now_ms(),
                at: Instant::now(),
                gate: checks_runner::machine_reading(),
                memory: machine_vitals::memory(),
                processes,
                disk_free: volume.and_then(|volume| machine.disk_free_at(&volume)).map(|free| free.count()),
                slots: slots.and_then(|slots| slots.standing().ok()),
                places_waiting: (0, None),
                pool: pool.map(|pool| (pool.size(), pool.in_use())),
                drones: 0,
                fleet_pid,
                by_job,
            };
            (taken, rooted)
        })
        .await
        .ok()?;
        *self.vitals().rooted.lock().unwrap_or_else(PoisonError::into_inner) = rooted;
        taken.places_waiting = self.check_places().waiting();
        taken.drones = whole(self.hosts().turns_quiet().len());
        Some(taken)
    }

    /// Every live Job with its title and whether its turn runs, and the pids Fleet holds for them: each agent and each
    /// open walk.
    async fn vitals_jobs(&self) -> (Vec<LiveJob>, Vec<(u32, String)>) {
        let sessions = {
            let store = self.store().lock().await;
            store.find_sessions(&store::SessionSearch { state: Some(store::SessionState::Live), ..Default::default() }).unwrap_or_default()
        };
        let working: Vec<String> = self.hosts().turns_quiet().into_iter().map(|(id, _)| id).collect();
        let mut known: Vec<(u32, String)> = self.native_walks().pids();
        let jobs: Vec<LiveJob> = sessions
            .into_iter()
            .map(|session| {
                let id = session.id.to_string();
                if let Some(pid) = self.hosts().of(&id).state().process.as_ref().and_then(|one| one.pid()) {
                    known.push((pid, id.clone()));
                }
                LiveJob { title: session.title.clone().filter(|title| !title.trim().is_empty()).unwrap_or_else(|| id.clone()), working: working.contains(&id), id }
            })
            .collect();
        (jobs, known)
    }

    /// Make `taken` a reading, keep it, and tell it. A reading the store would not keep is still told.
    pub async fn vitals_kept(&self, taken: Taken) -> VitalsReading {
        let reading = reading_of(self.vitals(), taken);
        let kept = self.store().lock().await.keep_vitals_reading(&kept::kept(&reading));
        if let Err(why) = kept {
            let envelope = core_model::Envelope::new(self.now(), core_model::Level::Warn, core_model::Component::Fleet, self.run().clone(), "a reading of the machine was not kept")
                .with_field("why", core_model::FieldValue::Str(why.to_string()));
            crate::transcript::note_aloud(&envelope);
        }
        let gate = gate_of(Some(&reading), &self.machine_settings().now());
        self.publish(Event::VitalsChanged(VitalsChanged { reading: Some(reading.clone()), gate, changes: Vec::new() }));
        reading
    }

    /// The limits the page draws, in its order, as `get_settings` lists them.
    pub fn vitals_limits(&self) -> Vec<Setting> {
        let listed = self.machine_settings().listed().settings;
        KEYS.iter().filter_map(|key| listed.iter().find(|one| one.key == *key).cloned()).collect()
    }

    /// `get_vitals`.
    pub async fn vitals_now(&self, span: Option<String>) -> Result<VitalsAnswer, Refusal> {
        let span = match span.as_deref().map(str::trim) {
            None | Some("") => VitalsSpan::Hour,
            Some(said) => VitalsSpan::named(said).ok_or_else(|| {
                Refusal::Unacceptable(WireError::raised(SPAN_UNKNOWN, format!("`{said}` is not a span: 15m, 1h, 6h or 24h"), self.run_id()))
            })?,
        };
        let (readings, changes) = {
            let store = self.store().lock().await;
            let readings = store.vitals_readings(now_ms() - span.reach_ms()).map_err(|why| self.ledger_fault(why))?;
            let changes = store.limit_changes(CHANGES_SHOWN).map_err(|why| self.ledger_fault(why))?;
            (readings, changes)
        };
        let readings = within(readings.iter().map(kept::wire).collect(), span);
        let gate = gate_of(readings.last(), &self.machine_settings().now());
        Ok(VitalsAnswer {
            span,
            readings,
            cores: whole(std::thread::available_parallelism().map_or(1, |cores| cores.get())),
            memory_gb: self.vitals().memory_total.get().map(|bytes| *bytes as f64 / GB),
            limits: self.vitals_limits(),
            gate,
            changes: changes.iter().map(kept::change).collect(),
        })
    }
}
