//! The Vitals page's clock and its read: one reading of the machine every `timeouts.resourcePollSeconds`, kept a day in
//! the store and told as `vitals.changed`, and `get_vitals` over a span. `docs/concepts/vitals.md`.
//!
//! **A reading is taken off the async workers**: `sysctl`, `vm_stat`, `ps` and `df` once each, a look at the Check
//! slot files and the compiler pool's fifo. Each figure that would not read is `None`, never a zero.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use adapters::machine_vitals::{self, Memory, Processes, Starter};
use api::Refusal;
use checks_runner::{CompilerPool, LoadWindow, Short, Standing};
use config::settings::{self as keys, Resolved};
use ipc::{CompileCores, Event, Setting, Vitals as VitalsAnswer, VitalsChanged, VitalsGate, VitalsReading, VitalsShort, VitalsSpan, WireError};
use tokio::task::JoinHandle;

use crate::daemon::Fleet;

mod changing;
mod kept;

/// Every limit the Vitals page draws, in the order its tiles do. Each is a whole number: a count or seconds.
pub(crate) const KEYS: &[&str] = &[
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
pub(crate) const CHANGES_SHOWN: usize = 200;

/// A reading is never taken more often than this, whatever the setting says.
const AT_MOST_EVERY: Duration = Duration::from_secs(1);

const GB: f64 = 1_000_000_000.;
const GIB: f64 = 1024. * 1024. * 1024.;

/// What the sampler holds between readings. Memory only: a restart starts the CPU figures again.
#[derive(Default)]
pub(crate) struct Vitals {
    pool: OnceLock<CompilerPool>,
    memory_total: OnceLock<u64>,
    last: Mutex<Option<Last>>,
}

/// What the reading before saw, for the figures that are a change over time.
struct Last {
    at: Instant,
    compiles: HashMap<u32, (Starter, f64)>,
    fleet_cpu: Option<f64>,
}

impl Vitals {
    pub(crate) fn pool(&self) -> Option<&CompilerPool> {
        self.pool.get()
    }

    /// Keep the pool's handle, and whether this was the first.
    pub(crate) fn pooled(&self, pool: CompilerPool) -> bool {
        self.pool.set(pool).is_ok()
    }

    fn last(&self) -> std::sync::MutexGuard<'_, Option<Last>> {
        self.last.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Everything one reading read, before it is a reading.
pub(crate) struct Taken {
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
}

/// Milliseconds since the epoch, now.
pub(crate) fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

/// The reading `taken` makes, against what the reading before saw, which it then replaces.
pub(crate) fn reading_of(vitals: &Vitals, taken: Taken) -> VitalsReading {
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
    }
}

fn whole(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// What the gate does with `reading` under the limits in `settings`: `crate::limits::gate_limits`, as every Check reads it.
pub(crate) fn gate_of(reading: Option<&VitalsReading>, settings: &Resolved) -> VitalsGate {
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
pub(crate) fn within(readings: Vec<VitalsReading>, span: VitalsSpan) -> Vec<VitalsReading> {
    let mut kept: Vec<VitalsReading> = Vec::new();
    for one in readings {
        if kept.last().is_none_or(|last| one.at_ms - last.at_ms >= span.every_ms()) {
            kept.push(one);
        }
    }
    kept
}

/// Take a reading every `timeouts.resourcePollSeconds`, read again after each, until the runtime ends.
pub fn keep_reading_vitals<H, V, W>(fleet: Arc<Fleet<H, V, W>>) -> JoinHandle<()>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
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

impl<H, V, W> Fleet<H, V, W>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    /// Read the machine now. `None` only where the blocking pool is gone, as at a stop.
    pub(crate) async fn vitals_taken(&self) -> Option<Taken> {
        let machine = Arc::clone(self.machine());
        let volume: Option<PathBuf> = self.repositories().served().first().map(|served| PathBuf::from(served.root()));
        let slots = self.check_places().slots().cloned();
        let pool = self.vitals().pool().cloned();
        let mut taken = tokio::task::spawn_blocking(move || Taken {
            at_ms: now_ms(),
            at: Instant::now(),
            gate: checks_runner::machine_reading(),
            memory: machine_vitals::memory(),
            processes: machine_vitals::processes(),
            disk_free: volume.and_then(|volume| machine.disk_free_at(&volume)).map(|free| free.count()),
            slots: slots.and_then(|slots| slots.standing().ok()),
            places_waiting: (0, None),
            pool: pool.map(|pool| (pool.size(), pool.in_use())),
            drones: 0,
            fleet_pid: std::process::id(),
        })
        .await
        .ok()?;
        taken.places_waiting = self.check_places().waiting();
        taken.drones = whole(self.hosts().turns_quiet().len());
        Some(taken)
    }

    /// Make `taken` a reading, keep it, and tell it. A reading the store would not keep is still told.
    pub(crate) async fn vitals_kept(&self, taken: Taken) -> VitalsReading {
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
    pub(crate) fn vitals_limits(&self) -> Vec<Setting> {
        let listed = self.machine_settings().listed().settings;
        KEYS.iter().filter_map(|key| listed.iter().find(|one| one.key == *key).cloned()).collect()
    }

    /// `get_vitals`.
    pub(crate) async fn vitals_now(&self, span: Option<String>) -> Result<VitalsAnswer, Refusal> {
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
