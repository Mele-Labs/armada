//! What the Vitals page reads off the operating system beside the gate's own reading: memory, the compressor and
//! swap, and the process table once a reading, from which the cores busy, Fleet's own CPU and every compile by who
//! started it are worked out. `docs/concepts/vitals.md`.
//!
//! **Darwin's names, kept here**, as every platform spelling is: `hw.memsize`, `vm.swapusage` and `vm_stat`. Each
//! figure is `None` where the command would not say, which is anywhere else.
//!
//! **One `ps` a reading.** Its `%cpu` column summed is the cores busy, a decaying average the kernel keeps, so no
//! tick counters are read; its `time` column is each process's CPU so far, which two readings turn into cores. Its
//! `rss` column is each process's resident memory, and its ancestry puts every process to a Job, Fleet or nothing
//! Fleet knows ([`Processes::uses`]).

use std::collections::HashMap;
use std::process::Stdio;

/// Memory as the operating system counts it, in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    pub total: Option<u64>,
    /// What Activity Monitor calls used: apps' own pages, wired and the compressor's.
    pub used: Option<u64>,
    /// The pages the compressor occupies.
    pub compressed: Option<u64>,
    pub swap_total: Option<u64>,
    pub swap_used: Option<u64>,
}

/// Read memory now: one `sysctl` and one `vm_stat`, at utility priority.
pub fn memory() -> Memory {
    let sysctl = said("sysctl", &["-n", "hw.memsize", "vm.swapusage"]);
    let mut lines = sysctl.as_deref().unwrap_or_default().lines();
    let total = lines.next().and_then(|line| line.trim().parse().ok());
    let swap = lines.next().and_then(swap_usage);
    let pages = said("vm_stat", &[]).as_deref().and_then(vm_pages);
    Memory {
        total,
        used: pages.map(|pages| pages.used),
        compressed: pages.map(|pages| pages.compressed),
        swap_total: swap.map(|(total, _)| total),
        swap_used: swap.map(|(_, used)| used),
    }
}

/// `program` run with `args`, what it printed where it succeeded.
fn said(program: &str, args: &[&str]) -> Option<String> {
    let out = crate::background::command(program).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// `total = 8192.00M  used = 6900.00M  free = 1292.00M  (encrypted)`, as bytes total and used.
pub fn swap_usage(said: &str) -> Option<(u64, u64)> {
    let figure = |name: &str| {
        let after = said.split(&format!("{name} = ")).nth(1)?;
        let value = after.split_whitespace().next()?;
        megabytes(value)
    };
    Some((figure("total")?, figure("used")?))
}

fn megabytes(value: &str) -> Option<u64> {
    let (number, unit) = value.split_at(value.find(|c: char| c.is_ascii_alphabetic())?);
    let number: f64 = number.parse().ok()?;
    let scale = match unit {
        "K" => 1024.,
        "M" => 1024. * 1024.,
        "G" => 1024. * 1024. * 1024.,
        _ => return None,
    };
    Some((number * scale) as u64)
}

/// Used and compressed bytes off a `vm_stat` listing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pages {
    pub used: u64,
    pub compressed: u64,
}

/// `vm_stat`'s listing: the page size off its header, then apps' pages (anonymous less purgeable), wired and the
/// compressor's.
pub fn vm_pages(said: &str) -> Option<Pages> {
    let page: u64 = said.split("page size of ").nth(1)?.split_whitespace().next()?.parse().ok()?;
    let count = |name: &str| -> Option<u64> {
        let line = said.lines().find(|line| line.trim_start().starts_with(name))?;
        line.rsplit(':').next()?.trim().trim_end_matches('.').parse().ok()
    };
    let anonymous = count("Anonymous pages")?;
    let purgeable = count("Pages purgeable").unwrap_or(0);
    let wired = count("Pages wired down")?;
    let compressor = count("Pages occupied by compressor")?;
    Some(Pages { used: (anonymous.saturating_sub(purgeable) + wired + compressor) * page, compressed: compressor * page })
}

/// Who started a compile, nearest first up its ancestry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Starter {
    /// An `armada check` someone ran.
    ArmadaCheck,
    /// Fleet itself: a gate's Check, a seed warm-up, a scout.
    FleetBuild,
    RustAnalyzer,
    /// Anything else: an agent's own `cargo`, a terminal's.
    BareCargo,
}

/// What a process's own name is when it compiles.
const COMPILERS: [&str; 4] = ["rustc", "rustdoc", "cargo", "clippy-driver"];

/// The lines that hold an agent's process rather than Fleet's own work, so a compile under one is the agent's.
const KEEPERS: [&str; 2] = ["armada session-keep", "armada terminal-keep"];

/// The compiler cache's own name, for its server and for each client cargo runs as `rustc-wrapper`.
const SCCACHE: &str = "sccache";

/// The unit a compile line builds: its crate name and the metadata hash cargo gives each unit, `None` where either is
/// missing, so two compiles of one crate are never taken for each other.
fn unit_of(line: &str) -> Option<(&str, &str)> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let crate_name = words.windows(2).find(|pair| pair[0] == "--crate-name").map(|pair| pair[1])?;
    let metadata = words.iter().find_map(|word| word.trim_start_matches("-C").strip_prefix("metadata="))?;
    Some((crate_name, metadata))
}

/// The deepest ancestry walked: a cycle or a table read mid-change never loops.
const DEEPEST: usize = 32;

/// One row of the table.
#[derive(Clone, Debug, PartialEq)]
struct Process {
    parent: u32,
    /// CPU seconds spent so far.
    cpu: f64,
    /// Percent of one core, as the kernel's decaying average.
    percent: f64,
    /// Resident memory, in bytes.
    resident: u64,
    /// The process's own name, `ps`'s `ucomm`.
    name: String,
    compiler: bool,
    line: String,
}

/// A keeper's line, named by its socket's file stem: a Job's id for an agent's, a hash of it for a terminal's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Keeper {
    Session(String),
    Terminal(String),
}

/// A process whose Job Fleet knows: its agent, its keeper, its walk, or one carrying the Job in its environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Root {
    pub job: String,
    /// A walk build Fleet runs for the Job: everything under it is that build's.
    pub walk_build: bool,
}

/// Whom a process is put to: the Job of the nearest [`Root`] up its ancestry, Fleet, or nothing Fleet knows.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Owner {
    Job(String),
    Fleet,
    Other,
}

/// What a process is busy with, as its name and the `cargo` above it say.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Work {
    CargoCheck,
    CargoBuild,
    Tests,
    WalkBuild,
}

/// What one owner's processes took at one table.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Use {
    /// Every process's `%cpu`, as cores.
    pub cores: f64,
    /// Every process's resident memory, in bytes. A page two processes share is counted in each.
    pub resident: u64,
    /// The cores each kind of work took; a kind with a process standing and no CPU is there at nought.
    pub work: HashMap<Work, f64>,
}

impl Use {
    /// The work that took the most cores, or the first of those standing where none took any.
    pub fn busiest(&self) -> Option<Work> {
        self.work.iter().max_by(|a, b| a.1.total_cmp(b.1).then(b.0.cmp(a.0))).map(|(work, _)| *work)
    }
}

/// The process table at one moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Processes {
    rows: HashMap<u32, Process>,
}

/// `ps` once, at utility priority. `None` where it would not run.
pub fn processes() -> Option<Processes> {
    said("ps", &["-axww", "-o", "pid=,ppid=,time=,%cpu=,rss=,ucomm=,args="]).map(|listing| Processes::read(&listing))
}

impl Processes {
    /// A `ps -o pid=,ppid=,time=,%cpu=,rss=,ucomm=,args=` listing. **A short line is skipped**: the table changes while
    /// it is walked. The name is the sixth field, so a name with a space is never taken for a compiler's.
    pub fn read(listing: &str) -> Processes {
        let mut rows = HashMap::new();
        for line in listing.lines() {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let [pid, parent, cpu, percent, resident, name, ..] = fields[..] else { continue };
            let (Ok(pid), Ok(parent), Some(cpu), Ok(percent), Ok(kib)) = (pid.parse(), parent.parse(), seconds(cpu), percent.parse(), resident.parse::<u64>()) else { continue };
            let process = Process { parent, cpu, percent, resident: kib * 1024, name: name.to_string(), compiler: COMPILERS.contains(&name), line: line.to_string() };
            rows.insert(pid, process);
        }
        // **A compile sccache's server runs is put under the client that asked for it**: the server is launchd's
        // child, so its rustc reached no starter and counted as bare cargo (armada-p6uv). The client, cargo's child,
        // carries the same unit on its line.
        let clients: HashMap<(&str, &str), u32> = rows
            .iter()
            .filter(|(_, one)| one.name == SCCACHE)
            .filter_map(|(pid, one)| Some((unit_of(&one.line)?, *pid)))
            .collect();
        let moved: Vec<(u32, u32)> = rows
            .iter()
            .filter(|(_, one)| one.compiler && rows.get(&one.parent).is_some_and(|parent| parent.name == SCCACHE))
            .filter_map(|(pid, one)| Some((*pid, *clients.get(&unit_of(&one.line)?)?)))
            .collect();
        for (pid, client) in moved {
            if let Some(one) = rows.get_mut(&pid) {
                one.parent = client;
            }
        }
        Processes { rows }
    }

    /// Every keeper in the table, by pid, with the socket it serves.
    pub fn keepers(&self) -> Vec<(u32, Keeper)> {
        self.rows
            .iter()
            .filter_map(|(pid, one)| {
                let stem = |verb: &str| {
                    let after = one.line.split_once(verb)?.1;
                    let socket = &after[..after.find(".sock")?];
                    Some(socket.rsplit('/').next()?.trim().to_string()).filter(|stem| !stem.is_empty())
                };
                let keeper = match (stem("armada session-keep "), stem("armada terminal-keep ")) {
                    (Some(id), _) => Keeper::Session(id),
                    (None, Some(stem)) => Keeper::Terminal(stem),
                    (None, None) => return None,
                };
                Some((*pid, keeper))
            })
            .collect()
    }

    /// The processes whose ancestry reaches `fleet` before any keeper: what Fleet started, Fleet itself left out.
    pub fn under(&self, fleet: u32) -> Vec<u32> {
        let keeper = |one: &Process| KEEPERS.iter().any(|keeper| one.line.contains(keeper));
        self.rows
            .iter()
            .filter(|(pid, one)| **pid != fleet && !keeper(one))
            .filter(|(pid, _)| {
                let mut at = **pid;
                for _ in 0..DEEPEST {
                    let Some(one) = self.rows.get(&at) else { return false };
                    if one.parent == fleet {
                        return true;
                    }
                    if keeper(one) || one.parent == at {
                        return false;
                    }
                    at = one.parent;
                }
                false
            })
            .map(|(pid, _)| *pid)
            .collect()
    }

    /// What each owner took: every process put to the nearest of `roots` up its ancestry, itself first, else to Fleet
    /// where the walk reaches `fleet`, else to nothing Fleet knows. The cores of the whole table are what
    /// [`busy_cores`](Self::busy_cores) reads, so the owners add up to the machine.
    pub fn uses(&self, fleet: u32, roots: &HashMap<u32, Root>) -> HashMap<Owner, Use> {
        let mut uses: HashMap<Owner, Use> = HashMap::new();
        for (pid, one) in &self.rows {
            let (owner, walk_build) = self.owner_of(*pid, fleet, roots);
            let work = if walk_build { Some(Work::WalkBuild) } else { self.work_of(one) };
            let used = uses.entry(owner).or_default();
            used.cores += one.percent / 100.;
            used.resident += one.resident;
            if let Some(work) = work {
                *used.work.entry(work).or_default() += one.percent / 100.;
            }
        }
        uses
    }

    fn owner_of(&self, mut pid: u32, fleet: u32, roots: &HashMap<u32, Root>) -> (Owner, bool) {
        for _ in 0..DEEPEST {
            if let Some(root) = roots.get(&pid) {
                return (Owner::Job(root.job.clone()), root.walk_build);
            }
            if pid == fleet {
                return (Owner::Fleet, false);
            }
            let Some(one) = self.rows.get(&pid) else { break };
            if one.parent == pid {
                break;
            }
            pid = one.parent;
        }
        (Owner::Other, false)
    }

    /// A compiler's work is the nearest `cargo`'s subcommand up its ancestry; a test binary under a `target` folder, or
    /// nextest, is Tests.
    fn work_of(&self, one: &Process) -> Option<Work> {
        if !one.compiler {
            let test_binary = one.line.split_whitespace().any(|word| word.contains("/target/") && word.contains("/deps/"));
            return (test_binary || one.name == "cargo-nextest").then_some(Work::Tests);
        }
        let mut at = one;
        for _ in 0..DEEPEST {
            if at.name == "cargo" {
                return Some(match subcommand(&at.line) {
                    Some("test" | "t" | "nextest" | "bench") => Work::Tests,
                    Some("build" | "b" | "run" | "r" | "install" | "rustc") => Work::CargoBuild,
                    _ => Work::CargoCheck,
                });
            }
            let Some(parent) = self.rows.get(&at.parent) else { break };
            at = parent;
        }
        Some(Work::CargoBuild)
    }

    /// Every process's `%cpu`, as cores.
    pub fn busy_cores(&self) -> f64 {
        self.rows.values().map(|one| one.percent).sum::<f64>() / 100.
    }

    /// CPU seconds `pid` has spent.
    pub fn cpu_of(&self, pid: u32) -> Option<f64> {
        self.rows.get(&pid).map(|one| one.cpu)
    }

    /// Each compiler's CPU seconds so far, by pid, with who started it. `fleet` is Fleet's own pid.
    pub fn compiles(&self, fleet: u32) -> HashMap<u32, (Starter, f64)> {
        self.rows.iter().filter(|(_, one)| one.compiler).map(|(pid, one)| (*pid, (self.starter(one.parent, fleet), one.cpu))).collect()
    }

    fn starter(&self, mut pid: u32, fleet: u32) -> Starter {
        for _ in 0..DEEPEST {
            if pid == fleet {
                return Starter::FleetBuild;
            }
            let Some(one) = self.rows.get(&pid) else { break };
            if one.line.contains("armada check") {
                return Starter::ArmadaCheck;
            }
            if one.line.contains("rust-analyzer") {
                return Starter::RustAnalyzer;
            }
            if KEEPERS.iter().any(|keeper| one.line.contains(keeper)) {
                break;
            }
            if one.parent == pid {
                break;
            }
            pid = one.parent;
        }
        Starter::BareCargo
    }
}

/// The word after `cargo` in a line, past its flags and toolchain: `cargo +nightly check` is `check`.
fn subcommand(line: &str) -> Option<&str> {
    let mut seen = false;
    for word in line.split_whitespace() {
        if word == "cargo" || word.ends_with("/cargo") {
            seen = true;
        } else if seen && !word.starts_with('-') && !word.starts_with('+') {
            return Some(word);
        }
    }
    None
}

/// Cores each starter's compiles took between two tables `seconds` apart: the CPU each spent since `before`, or all
/// of it for a compile that started since. A compile that ended between the two is not seen.
pub fn compile_cores(before: &HashMap<u32, (Starter, f64)>, now: &HashMap<u32, (Starter, f64)>, seconds: f64) -> HashMap<Starter, f64> {
    let mut cores: HashMap<Starter, f64> = HashMap::new();
    if seconds <= 0. {
        return cores;
    }
    for (pid, (starter, cpu)) in now {
        let since = before.get(pid).map_or(0., |(_, was)| *was);
        *cores.entry(*starter).or_default() += (cpu - since).max(0.) / seconds;
    }
    cores
}

/// `ps`'s `time`: `[dd-][hh:]mm:ss[.cc]`, as seconds.
fn seconds(said: &str) -> Option<f64> {
    let (days, rest) = match said.split_once('-') {
        Some((days, rest)) => (days.parse::<f64>().ok()?, rest),
        None => (0., said),
    };
    let mut total = 0.;
    for part in rest.split(':') {
        total = total * 60. + part.parse::<f64>().ok()?;
    }
    Some(days * 86_400. + total)
}
