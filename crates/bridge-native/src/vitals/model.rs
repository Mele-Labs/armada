//! What the Vitals page draws, worked out from Fleet's `get_vitals` and the limits as they stand on the page: each tile's state, its
//! readings and its graph. What the gate is doing is Fleet's (`VitalsGate`), said here as the chip says it. Nothing here touches
//! the screen.

use std::collections::BTreeMap;
use std::rc::Rc;

use ipc::graph::Row;
use ipc::{DiskCleanup, LimitChange, LimitChangedBy, SettingValue, Vitals, VitalsDoing, VitalsReading, VitalsShort, VitalsSpan, VitalsWho};
use serde_json::{json, Value};

use crate::graph::compile::{self, Chart};
use crate::look::{token, Token};

/// Who a change in the log is by, where it was the person.
pub const YOU: &str = "You";

/// How far back the graphs reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Span {
    Quarter,
    Hour,
    Six,
    Day,
}

impl Span {
    pub const ALL: [Span; 4] = [Span::Quarter, Span::Hour, Span::Six, Span::Day];

    pub fn label(self) -> &'static str {
        match self {
            Span::Quarter => "15m",
            Span::Hour => "1h",
            Span::Six => "6h",
            Span::Day => "24h",
        }
    }

    /// As VoiceOver reads it.
    pub fn said(self) -> &'static str {
        match self {
            Span::Quarter => "15 minutes",
            Span::Hour => "1 hour",
            Span::Six => "6 hours",
            Span::Day => "24 hours",
        }
    }

    /// The span Fleet answered for.
    pub fn of(span: VitalsSpan) -> Span {
        match span {
            VitalsSpan::Quarter => Span::Quarter,
            VitalsSpan::Hour => Span::Hour,
            VitalsSpan::Six => Span::Six,
            VitalsSpan::Day => Span::Day,
        }
    }

    /// The span as `get_vitals` names it.
    pub fn wire(self) -> VitalsSpan {
        match self {
            Span::Quarter => VitalsSpan::Quarter,
            Span::Hour => VitalsSpan::Hour,
            Span::Six => VitalsSpan::Six,
            Span::Day => VitalsSpan::Day,
        }
    }

    /// The time between two ticks of every graph's time axis, in milliseconds, so the tiles tick alike whatever their y labels.
    pub fn tick_every(self) -> f64 {
        let minutes = match self {
            Span::Quarter => 2.,
            Span::Hour => 10.,
            Span::Six => 60.,
            Span::Day => 180.,
        };
        minutes * 60_000.
    }

    /// The span `vitals_span`'s slot is on.
    pub fn at(slot: u8) -> Option<Span> {
        Span::ALL.get(usize::from(slot)).copied()
    }
}

/// Who started a compile.
pub const WHO: [&str; 4] = ["armada check", "Fleet build", "rust-analyzer", "bare cargo"];

/// A change to a limit, by him or a Job.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub id: u64,
    pub who: String,
    pub key: String,
    pub at: i64,
    pub from: SettingValue,
    pub to: SettingValue,
}

impl Change {
    /// A row of Fleet's log, with who made it as the log column says it.
    pub fn of(change: &LimitChange) -> Change {
        let who = match &change.by {
            LimitChangedBy::Owner => YOU.to_string(),
            LimitChangedBy::Job { title, .. } => title.clone(),
            LimitChangedBy::Agent => AGENT.to_string(),
        };
        Change { id: change.id, who, key: change.key.clone(), at: change.at_ms, from: change.from.clone(), to: change.to.clone() }
    }
}

/// Who a change in the log is by, where an agent's door made it that Fleet could not place against a Job.
pub const AGENT: &str = "An agent";

/// The rows the change log draws, newest first: a change undone leaves it, and so does the Undo that put it back.
pub fn log(changes: &[LimitChange]) -> Vec<Change> {
    changes.iter().filter(|change| change.undone_by.is_none() && change.undoes.is_none()).map(Change::of).collect()
}

/// A reading of `vitals.changed` added to those held for `span`: those older than the span from it are dropped, and a long span is
/// kept as thin as Fleet sends it, the newest standing in for the one before it until a step has passed.
pub fn append(readings: &mut Vec<VitalsReading>, reading: VitalsReading, span: Span) {
    if readings.last().is_some_and(|last| last.at_ms >= reading.at_ms) {
        return;
    }
    let every = span.wire().every_ms();
    let thin = readings.len() >= 2 && readings[readings.len() - 1].at_ms - readings[readings.len() - 2].at_ms < every;
    if thin {
        readings.pop();
    }
    let from = reading.at_ms - span.wire().reach_ms();
    readings.push(reading);
    readings.retain(|one| one.at_ms >= from);
}

/// The tiles, in the order they stand, two across.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    Load,
    Memory,
    Checks,
    Compiler,
    Drones,
    Disk,
    FleetCpu,
    CompileCpu,
    Changes,
    Unread,
    /// Under the rest, the width of the page: the machine by Job.
    ByJob,
}

impl Tile {
    pub const ALL: [Tile; 11] = [Tile::Load, Tile::Memory, Tile::Checks, Tile::Compiler, Tile::Drones, Tile::Disk, Tile::FleetCpu, Tile::CompileCpu, Tile::Changes, Tile::Unread, Tile::ByJob];

    pub fn id(self) -> &'static str {
        match self {
            Tile::Load => "load",
            Tile::Memory => "memory",
            Tile::Checks => "checks",
            Tile::Compiler => "compiler",
            Tile::Drones => "drones",
            Tile::Disk => "disk",
            Tile::FleetCpu => "fleet-cpu",
            Tile::CompileCpu => "compile-cpu",
            Tile::Changes => "changes",
            Tile::Unread => "unread",
            Tile::ByJob => "by-job",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Tile::Load => "Load",
            Tile::Memory => "Memory",
            Tile::Checks => "Checks",
            Tile::Compiler => "Compiler",
            Tile::Drones => "Drones",
            Tile::Disk => "Disk",
            Tile::FleetCpu => "Fleet CPU",
            Tile::CompileCpu => "Compile CPU by who started it",
            Tile::Changes => "Limit changes",
            Tile::Unread => "Limits with no reading",
            Tile::ByJob => "By Job",
        }
    }

    /// A glyph from the icon registry (`packages/icons/icons/`), each a usage proposed for this page.
    pub fn glyph(self) -> &'static str {
        match self {
            Tile::Load => "cpu",
            Tile::Memory => "memory-stick",
            Tile::Checks => "test-tube-diagonal",
            Tile::Compiler => "layers",
            Tile::Drones => "drone",
            Tile::Disk => "hard-drive",
            Tile::FleetCpu => "server",
            Tile::CompileCpu => "users",
            Tile::Changes => "scroll-text",
            Tile::Unread => "ruler",
            Tile::ByJob => "users",
        }
    }

    /// The settings that limit the tile's reading, drawn in its foot in this order.
    pub fn keys(self) -> &'static [&'static str] {
        match self {
            Tile::Load => &["limits.loadLimit", "limits.loadWindow"],
            Tile::Memory => &["limits.memorySparePercent", "limits.memoryPressureLevel"],
            Tile::Checks => &["limits.checksAtOnce", "limits.checksWhileShort", "limits.checkStartSpacingSeconds"],
            Tile::Compiler => &["limits.compilerCoresKeptBack"],
            Tile::Drones => &["limits.dronesAtOnce"],
            Tile::Disk => &["limits.diskFloorGib", "limits.diskReclaimFloorGib"],
            Tile::FleetCpu | Tile::CompileCpu | Tile::Changes | Tile::ByJob => &[],
            Tile::Unread => &["limits.queueRequeuesPerCommit", "limits.slotBuildTrimAfterDays", "limits.slotBuildCeilingGib", "timeouts.buildSweepSeconds", "timeouts.resourcePollSeconds"],
        }
    }

    /// The tile the arrows reach from this one, two across: none past an edge. By Job stands alone in the last row, so
    /// down from either tile above it reaches it and up from it the left one.
    pub fn moved(at: usize, key: &str) -> Option<usize> {
        let last = Tile::ALL.len() - 1;
        let to = match key {
            "left" if at % 2 == 1 => at - 1,
            "right" if at % 2 == 0 && at < last => at + 1,
            "up" if at >= 2 => at - 2,
            "down" if at + 2 > last && at / 2 < last / 2 => last,
            "down" => at + 2,
            _ => return None,
        };
        (to <= last).then_some(to)
    }
}

/// How a counted setting is changed on the page: stepped, typed with its unit, or picked from the gate's three windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Stepper,
    Field,
    Windows,
}

pub fn control_of(key: &str) -> Control {
    match key {
        "limits.checksAtOnce" | "limits.checksWhileShort" | "limits.dronesAtOnce" | "limits.compilerCoresKeptBack" | "limits.memoryPressureLevel" | "limits.queueRequeuesPerCommit" => Control::Stepper,
        "limits.loadWindow" => Control::Windows,
        _ => Control::Field,
    }
}

/// The load averages the gate can read, in minutes.
pub const WINDOWS: [i64; 3] = [1, 5, 15];

/// A reading against its limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Under,
    Near,
    Over,
}

impl State {
    pub fn hue(self) -> Token {
        match self {
            State::Under => token::STATUS_COMPLETED_SUCCESS,
            State::Near => token::STATUS_AWAITING_REVIEW,
            State::Over => token::STATUS_COMPLETED_FAILED,
        }
    }

    pub fn wash(self) -> Token {
        match self {
            State::Under => token::STATUS_COMPLETED_SUCCESS_BG,
            State::Near => token::STATUS_AWAITING_REVIEW_BG,
            State::Over => token::STATUS_COMPLETED_FAILED_BG,
        }
    }

    pub fn said(self) -> &'static str {
        match self {
            State::Under => "Under its limit",
            State::Near => "Near its limit",
            State::Over => "Over its limit",
        }
    }

    /// Over past the limit, near within 15% of it, else under.
    fn of(value: f64, limit: f64) -> State {
        if value > limit {
            State::Over
        } else if value >= limit * 0.85 {
            State::Near
        } else {
            State::Under
        }
    }
}

/// A limit as the page stands on it: its value, and whether that is only typed so far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limit {
    pub at: f64,
    pub unsaved: bool,
}

pub type Limits = BTreeMap<String, Limit>;

fn limit(limits: &Limits, key: &str) -> Limit {
    limits.get(key).copied().unwrap_or(Limit { at: 0., unsaved: false })
}

/// One key under a graph: a series in its colour slot, or a limit drawn dashed.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    Series { name: String, slot: usize, note: Option<&'static str> },
    Rule { name: String, unsaved: bool },
}

/// One graph of a tile, and the keys under it.
#[derive(Clone, Debug)]
pub struct Graph {
    pub id: &'static str,
    pub chart: Rc<Chart>,
    pub legend: Vec<Mark>,
    /// A limit on it is only typed: its rules are drawn in the accent.
    pub unsaved: bool,
    /// Its height in steps of the largest space.
    pub tall: f32,
    pub name: String,
}

/// What a tile draws.
#[derive(Clone, Debug)]
pub struct Face {
    pub tile: Tile,
    /// None where nothing limits the reading.
    pub state: Option<State>,
    pub big: String,
    pub sub: String,
    pub graphs: Vec<Graph>,
}

/// What the chip says the gate does with the next Check: why it holds them, as Fleet read the newest reading.
pub fn short_said(short: &VitalsShort) -> String {
    match short {
        VitalsShort::Memory { level, .. } => format!("Checks held: memory pressure {level}"),
        VitalsShort::Load { load, limit, window_minutes } => format!("Checks held: load {load} over {limit} ({window_minutes} min)"),
    }
}

fn load_of(reading: &VitalsReading, window: i64) -> Option<f64> {
    match window {
        1 => reading.load1,
        5 => reading.load5,
        _ => reading.load15,
    }
}

fn row(value: Value) -> Row {
    value.as_object().cloned().unwrap_or_default()
}

/// A figure as the tiles write it: whole where it is whole, else one place.
pub fn figure(value: f64) -> String {
    if (value - value.round()).abs() < 0.05 {
        format!("{}", value.round() as i64)
    } else {
        format!("{value:.1}")
    }
}

/// Where a press of Cleanup on the Disk tile stands.
#[derive(Clone, Debug, PartialEq)]
pub enum Cleanup {
    Idle,
    Running,
    Done(DiskCleanup),
    Refused(String),
}

/// What a cleanup freed and when, in this Mac's clock: `Freed 321 GiB at 13:04`, or `Nothing to free at 13:04` where it freed none.
pub fn cleanup_said(done: &DiskCleanup) -> String {
    const MIB: f64 = 1_048_576.;
    let at = chrono::DateTime::parse_from_rfc3339(&done.at).map(|at| format!(" at {}", at.with_timezone(&chrono::Local).format("%H:%M"))).unwrap_or_default();
    let mib = done.freed_bytes as f64 / MIB;
    match done.freed_bytes {
        0 => format!("Nothing to free{at}"),
        _ if mib < 1024. => format!("Freed {} MiB{at}", mib.round().max(1.) as u64),
        _ => format!("Freed {} GiB{at}", figure(mib / 1024.)),
    }
}

/// A series layer: a line, or an area where `fill`; a step where the figure counts things.
fn series_layer(fill: bool, step: bool, sort: &[&str], measure: &str) -> Value {
    let interpolate = if step { "step-after" } else { "monotone" };
    json!({
        "mark": {"type": if fill { "area" } else { "line" }, "interpolate": interpolate},
        "encoding": {
            "x": {"field": "at", "type": "temporal"},
            "y": {"field": "v", "type": "quantitative", "title": measure},
            "color": {"field": "s", "type": "nominal", "sort": sort}
        }
    })
}

fn rule_layer(at: f64) -> Value {
    json!({"mark": {"type": "rule", "strokeDash": [4, 4]}, "encoding": {"y": {"datum": at}}})
}

fn chart_of(layers: Vec<Value>, rows: &[Row]) -> Option<Rc<Chart>> {
    let spec = ipc::graph::read_spec(&json!({ "layer": layers }).to_string()).ok()?;
    compile::compile(&spec, rows, &BTreeMap::<String, Vec<Row>>::new()).ok().map(Rc::new)
}

/// What one series reads off a reading: nothing where the machine did not give that figure.
type Read = fn(&VitalsReading) -> Option<f64>;

/// The rows of each named series over the span, leaving out a figure not read.
fn rows_of(readings: &[VitalsReading], series: &[(&str, Read)]) -> Vec<Row> {
    readings.iter().flat_map(|one| series.iter().filter_map(move |(name, read)| read(one).map(|v| row(json!({"at": one.at_ms, "v": v, "s": name}))))).collect()
}

/// A graph of `series`, with a dashed rule at each limit given, and its keys.
#[allow(clippy::too_many_arguments)]
fn graph(id: &'static str, name: &str, measure: &str, readings: &[VitalsReading], series: &[(&str, Read)], fill: bool, step: bool, rules: &[(String, Limit)], tall: f32, note: Option<(usize, &'static str)>) -> Option<Graph> {
    let names: Vec<&str> = series.iter().map(|(name, _)| *name).collect();
    let mut layers = vec![series_layer(fill, step, &names, measure)];
    layers.extend(rules.iter().map(|(_, limit)| rule_layer(limit.at)));
    let chart = chart_of(layers, &rows_of(readings, series))?;
    let mut legend: Vec<Mark> = chart
        .series
        .iter()
        .enumerate()
        .map(|(at, one)| Mark::Series { name: one.name.clone(), slot: one.slot, note: note.filter(|(which, _)| *which == at).map(|(_, said)| said) })
        .collect();
    legend.extend(rules.iter().map(|(said, limit)| Mark::Rule { name: said.clone(), unsaved: limit.unsaved }));
    Some(Graph { id, chart, legend, unsaved: rules.iter().any(|(_, limit)| limit.unsaved), tall, name: name.to_string() })
}

// What each series reads off a reading.
fn load1(one: &VitalsReading) -> Option<f64> {
    one.load1
}
fn load5(one: &VitalsReading) -> Option<f64> {
    one.load5
}
fn load15(one: &VitalsReading) -> Option<f64> {
    one.load15
}
fn busy(one: &VitalsReading) -> Option<f64> {
    one.busy_cores
}
fn used(one: &VitalsReading) -> Option<f64> {
    one.memory_used_gb
}
fn swap(one: &VitalsReading) -> Option<f64> {
    one.swap_used_gb
}
fn pressure(one: &VitalsReading) -> Option<f64> {
    one.pressure.map(f64::from)
}
fn running(one: &VitalsReading) -> Option<f64> {
    Some(f64::from(one.check_slots_in_use))
}
fn waiting(one: &VitalsReading) -> Option<f64> {
    Some(f64::from(one.checks_waiting))
}
fn tokens(one: &VitalsReading) -> Option<f64> {
    one.compiler_tokens_in_use.map(f64::from)
}
fn drones(one: &VitalsReading) -> Option<f64> {
    Some(f64::from(one.drones_working))
}
fn disk(one: &VitalsReading) -> Option<f64> {
    one.disk_free_gib
}
fn fleet(one: &VitalsReading) -> Option<f64> {
    one.fleet_cpu_percent
}
fn who0(one: &VitalsReading) -> Option<f64> {
    one.compile_cores.map(|by| by.armada_check)
}
fn who1(one: &VitalsReading) -> Option<f64> {
    one.compile_cores.map(|by| by.fleet_build)
}
fn who2(one: &VitalsReading) -> Option<f64> {
    one.compile_cores.map(|by| by.rust_analyzer)
}
fn who3(one: &VitalsReading) -> Option<f64> {
    one.compile_cores.map(|by| by.bare_cargo)
}

/// The figures read off the newest reading, joined as a tile's sub-reading writes them; a figure not read leaves its part out.
fn joined(parts: &[Option<String>]) -> String {
    parts.iter().flatten().cloned().collect::<Vec<_>>().join(", ")
}

/// Every tile's face, for the readings Fleet sent for the span shown and the limits as the page stands on them.
pub fn faces(vitals: &Vitals, limits: &Limits) -> Vec<Face> {
    let last = vitals.readings.last().cloned().unwrap_or_default();
    Tile::ALL.iter().map(|tile| face(*tile, vitals, &last, limits)).collect()
}

fn face(tile: Tile, vitals: &Vitals, last: &VitalsReading, limits: &Limits) -> Face {
    let shown = vitals.readings.as_slice();
    let cores = f64::from(vitals.cores);
    let none = |big: String, sub: String| Face { tile, state: None, big, sub, graphs: Vec::new() };
    match tile {
        Tile::Load => {
            let most = limit(limits, "limits.loadLimit");
            let window = limit(limits, "limits.loadWindow").at as i64;
            let read = load_of(last, window);
            let mut series: Vec<(&str, Read)> = vec![("1 min", load1 as Read)];
            if window == 5 {
                series.push(("5 min", load5));
            }
            series.push(("15 min", load15));
            let read_at = series.iter().position(|(name, _)| *name == format!("{window} min"));
            let rules = if most.at > 0. { vec![(format!("Limit {}", figure(most.at)), most)] } else { Vec::new() };
            let busy = graph("busy", "Busy cores", "Cores", shown, &[("Busy cores", busy as Read)], true, false, &[], 2., None);
            let graphs = graph("load", "Load", "Load", shown, &series, false, false, &rules, 3.5, read_at.map(|at| (at, "Gate reads"))).into_iter().chain(busy).collect();
            let busy_said = last.busy_cores.map(|busy| format!("{busy:.1} of {} cores busy", figure(cores)));
            Face {
                tile,
                state: read.filter(|_| most.at > 0.).map(|read| State::of(read, most.at)),
                big: read.map(|read| format!("{read:.1}")).unwrap_or_default(),
                sub: joined(&[Some(format!("{window} min load")), busy_said]),
                graphs,
            }
        }
        Tile::Memory => {
            let spare = limit(limits, "limits.memorySparePercent");
            let level = limit(limits, "limits.memoryPressureLevel");
            let most = vitals.memory_gb.map(|memory| Limit { at: memory * (1. - spare.at / 100.), unsaved: spare.unsaved });
            let free = vitals.memory_gb.zip(last.memory_used_gb).map(|(memory, used)| (memory - used) / memory * 100.);
            let pressed = last.pressure.map(|now| level.at > 0. && f64::from(now) >= level.at);
            let state = match (pressed, free) {
                (None, None) => None,
                _ if pressed == Some(true) || free.is_some_and(|free| free < spare.at) => Some(State::Over),
                _ if free.is_some_and(|free| free < spare.at + 5.) => Some(State::Near),
                _ => Some(State::Under),
            };
            let series: [(&str, Read); 2] = [("In use", used), ("Swap", swap)];
            let rules: Vec<(String, Limit)> = most.map(|most| (format!("In use limit {} GB", figure(most.at)), most)).into_iter().collect();
            let used = graph("memory", "Memory in use and swap", "GB", shown, &series, false, false, &rules, 3.5, None);
            let pressure_rules = if level.at > 0. { vec![(format!("Level {}", figure(level.at)), level)] } else { Vec::new() };
            let pressure = graph("pressure", "Memory pressure", "Level", shown, &[("Pressure", pressure as Read)], false, true, &pressure_rules, 2., None);
            let in_use = last.memory_used_gb.map(|used| match vitals.memory_gb {
                Some(memory) => format!("{} of {} GB", figure(used), figure(memory)),
                None => format!("{} GB", figure(used)),
            });
            let swapped = last.swap_used_gb.map(|swap| match last.swap_total_gb {
                Some(total) => format!("swap {} of {} GB", figure(swap), figure(total)),
                None => format!("swap {} GB", figure(swap)),
            });
            Face {
                tile,
                state,
                big: last.pressure.map(|now| format!("Pressure {now}")).unwrap_or_default(),
                sub: joined(&[in_use, last.compressed_gb.map(|compressed| format!("{} GB compressed", figure(compressed))), swapped]),
                graphs: used.into_iter().chain(pressure).collect(),
            }
        }
        Tile::Checks => {
            let at_once = limit(limits, "limits.checksAtOnce");
            let while_short = limit(limits, "limits.checksWhileShort");
            let series: [(&str, Read); 2] = [("Running", running), ("Waiting", waiting)];
            let rules = [(format!("At once {}", figure(at_once.at)), at_once), (format!("While short {}", figure(while_short.at)), while_short)];
            let (now, waits) = (f64::from(last.check_slots_in_use), f64::from(last.checks_waiting));
            let state = if now > at_once.at {
                State::Over
            } else if waits > 0. {
                State::Near
            } else {
                State::Under
            };
            let longest = last.longest_wait_seconds.map(|seconds| format!("longest {} min", (seconds as f64 / 60.).round() as i64));
            let sub = if waits > 0. { joined(&[Some(format!("{} waiting", figure(waits))), longest]) } else { "None waiting".into() };
            Face { tile, state: Some(state), big: format!("{} running", figure(now)), sub, graphs: graph("checks", "Checks running and waiting", "Checks", shown, &series, false, true, &rules, 3.5, None).into_iter().collect() }
        }
        Tile::Compiler => {
            let kept = limit(limits, "limits.compilerCoresKeptBack");
            let pool = Limit { at: (cores - kept.at).max(0.), unsaved: kept.unsaved };
            let series: [(&str, Read); 1] = [("Tokens in use", tokens)];
            let held = last.compiler_tokens_in_use.map(f64::from);
            Face {
                tile,
                state: held.map(|held| State::of(held, pool.at)),
                big: held.map(|held| format!("{} of {}", figure(held), figure(pool.at))).unwrap_or_default(),
                sub: format!("Pool: {} cores less {} kept back", figure(cores), figure(kept.at)),
                graphs: graph("compiler", "Compiler tokens in use", "Tokens", shown, &series, true, true, &[(format!("Pool {}", figure(pool.at)), pool)], 3.5, None).into_iter().collect(),
            }
        }
        Tile::Drones => {
            let most = limit(limits, "limits.dronesAtOnce");
            let now = f64::from(last.drones_working);
            let state = if now > most.at {
                State::Over
            } else if now >= most.at {
                State::Near
            } else {
                State::Under
            };
            let series: [(&str, Read); 1] = [("Running", drones)];
            Face {
                tile,
                state: Some(state),
                big: format!("{} of {}", figure(now), figure(most.at)),
                sub: "Drones running".into(),
                graphs: graph("drones", "Drones running", "Drones", shown, &series, false, true, &[(format!("At once {}", figure(most.at)), most)], 3.5, None).into_iter().collect(),
            }
        }
        Tile::Disk => {
            let floor = limit(limits, "limits.diskFloorGib");
            let reclaim = limit(limits, "limits.diskReclaimFloorGib");
            let state = last.disk_free_gib.map(|free| {
                if free < floor.at {
                    State::Over
                } else if free < reclaim.at {
                    State::Near
                } else {
                    State::Under
                }
            });
            let series: [(&str, Read); 1] = [("Free", disk)];
            let rules = [(format!("Keep free {} GiB", figure(floor.at)), floor), (format!("Reclaim under {} GiB", figure(reclaim.at)), reclaim)];
            Face { tile, state, big: last.disk_free_gib.map(|free| format!("{} GiB", figure(free))).unwrap_or_default(), sub: "Free on the slots' volume".into(), graphs: graph("disk", "Disk free", "GiB", shown, &series, true, false, &rules, 3.5, None).into_iter().collect() }
        }
        Tile::FleetCpu => {
            let series: [(&str, Read); 1] = [("Fleet", fleet)];
            Face { tile, state: None, big: last.fleet_cpu_percent.map(|cpu| format!("{}%", cpu.round() as i64)).unwrap_or_default(), sub: "Fleet's own process".into(), graphs: graph("fleet-cpu", "Fleet CPU", "Percent of a core", shown, &series, true, false, &[], 3.5, None).into_iter().collect() }
        }
        Tile::CompileCpu => {
            let series: [(&str, Read); 4] = [(WHO[0], who0), (WHO[1], who1), (WHO[2], who2), (WHO[3], who3)];
            let by_who = last.compile_cores.map(|by| [by.armada_check, by.fleet_build, by.rust_analyzer, by.bare_cargo]);
            let total = by_who.map(|by| by.iter().sum::<f64>());
            let most = by_who.and_then(|by| by.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map(|(at, cores)| format!("Most: {} {:.1}", WHO[at], cores))).unwrap_or_default();
            Face { tile, state: None, big: total.map(|total| format!("{total:.1} cores")).unwrap_or_default(), sub: most, graphs: graph("compile-cpu", "Compile CPU by who started it", "Cores", shown, &series, true, false, &[], 3.5, None).into_iter().collect() }
        }
        Tile::Changes | Tile::Unread | Tile::ByJob => none(String::new(), String::new()),
    }
}

/// The hues a Job's swatch and its band in the graph take, in the order Jobs are given them.
pub const JOB_HUES: [Token; 6] = [token::CHART_1, token::CHART_2, token::CHART_3, token::CHART_4, token::CHART_5, token::CHART_6];

/// Each Job's hue by its id, an index into [`JOB_HUES`], kept while the page is open so a Job keeps its colour.
pub type Hues = BTreeMap<String, usize>;

/// A hue for each Job the readings name that has none: the first no Job in them holds, the first time it is seen.
pub fn hued(readings: &[VitalsReading], hues: &mut Hues) {
    let mut named: Vec<&str> = Vec::new();
    for share in readings.iter().flat_map(|one| one.by_job.iter()) {
        if let VitalsWho::Job { session_id, .. } = &share.who {
            if !named.contains(&session_id.as_str()) {
                named.push(session_id);
            }
        }
    }
    for id in &named {
        if hues.contains_key(*id) {
            continue;
        }
        let held: Vec<usize> = named.iter().filter_map(|one| hues.get(*one).copied()).collect();
        let free = (0..JOB_HUES.len()).find(|at| !held.contains(at)).unwrap_or(held.len() % JOB_HUES.len());
        hues.insert(id.to_string(), free);
    }
}

/// A share's colour: a Job's hue, Fleet's, or every other app's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Swatch {
    Job(usize),
    Fleet,
    Other,
}

impl Swatch {
    pub fn token(self) -> Token {
        match self {
            Swatch::Job(at) => JOB_HUES[at % JOB_HUES.len()],
            Swatch::Fleet => token::FG_MUTED,
            Swatch::Other => token::BORDER_DEFAULT,
        }
    }
}

/// What Fleet and every other app are called in the tile.
pub const FLEET: &str = "Fleet";
pub const OTHER_APPS: &str = "Other apps";

/// What a Job's chip says it is doing.
pub fn doing_said(doing: VitalsDoing) -> &'static str {
    match doing {
        VitalsDoing::CargoCheck => "cargo check",
        VitalsDoing::CargoBuild => "cargo build",
        VitalsDoing::Tests => "Tests",
        VitalsDoing::WalkBuild => "Walk build",
        VitalsDoing::Agent => "Agent",
    }
}

/// One row of the By Job tile, as the newest reading has it.
#[derive(Clone, Debug, PartialEq)]
pub struct ShareRow {
    /// The Job's id, or `fleet` or `other-apps`: what the row's ids are made of.
    pub key: String,
    pub name: String,
    pub swatch: Swatch,
    /// Of the whole machine's CPU.
    pub percent: f64,
    pub memory_gb: f64,
    pub doing: Option<&'static str>,
}

impl ShareRow {
    /// As VoiceOver reads the row.
    pub fn said(&self) -> String {
        let figures = format!("{}, {}% of the CPU, {} GB", self.name, self.percent.round() as i64, figure_gb(self.memory_gb));
        match self.doing {
            Some(doing) => format!("{figures}, {doing}"),
            None => figures,
        }
    }
}

/// Memory as the rows write it: one place.
pub fn figure_gb(gb: f64) -> String {
    format!("{gb:.1}")
}

/// The By Job tile: the graph over the span, a key a share it holds, and a row a share of the newest reading.
#[derive(Clone, Debug, Default)]
pub struct ByJob {
    pub graph: Option<Graph>,
    /// Each of the graph's series' colour, by its slot.
    pub slots: Vec<Swatch>,
    pub legend: Vec<(String, Swatch)>,
    pub rows: Vec<ShareRow>,
    /// Milliseconds the newest reading's count took, where Fleet timed it.
    pub took_ms: Option<u32>,
    /// The newest reading's count ran over Fleet's budget and was dropped: the rows and graph stand on the last reading
    /// that was counted.
    pub skipped: bool,
}

impl ByJob {
    /// What the tile's header tooltip says of the newest reading, where it was counted and timed.
    pub fn counted_said(&self) -> Option<String> {
        self.took_ms.filter(|_| !self.skipped).map(|ms| format!("Counted in {ms} ms"))
    }

    /// The muted chip beside the header's name where the newest reading's count was dropped.
    pub fn skipped_said(&self) -> Option<String> {
        self.skipped.then(|| self.took_ms.map_or_else(|| "Skipped".to_string(), |ms| format!("Skipped: took {ms} ms")))
    }
}

/// Who a share is, and what the tile calls it.
fn whose(who: &VitalsWho) -> (String, String) {
    match who {
        VitalsWho::Job { session_id, title } => (session_id.clone(), title.clone()),
        VitalsWho::Fleet => ("fleet".into(), FLEET.into()),
        VitalsWho::OtherApps => ("other-apps".into(), OTHER_APPS.into()),
    }
}

fn swatch_of(who: &VitalsWho, hues: &Hues) -> Swatch {
    match who {
        VitalsWho::Job { session_id, .. } => Swatch::Job(hues.get(session_id).copied().unwrap_or(0)),
        VitalsWho::Fleet => Swatch::Fleet,
        VitalsWho::OtherApps => Swatch::Other,
    }
}

/// The By Job tile for the readings Fleet sent: the CPU each share took over the span as a percent of the machine,
/// stacked, in the order the newest reading lists them with a Job no longer up after the Jobs that are; and the newest
/// reading's shares as rows. A Job named twice by one title is told apart by its id.
pub fn by_job(vitals: &Vitals, hues: &Hues) -> ByJob {
    let cores = f64::from(vitals.cores.max(1));
    let percent = |used: f64| used / cores * 100.;
    let newest = vitals.readings.iter().rev().find(|one| !one.by_job.is_empty());
    let mut order: Vec<(String, String, Swatch, u8)> = Vec::new();
    let rank = |who: &VitalsWho| match who {
        VitalsWho::Job { .. } => 0,
        VitalsWho::Fleet => 2,
        VitalsWho::OtherApps => 3,
    };
    for share in newest.into_iter().flat_map(|one| one.by_job.iter()) {
        let (key, name) = whose(&share.who);
        order.push((key, name, swatch_of(&share.who, hues), rank(&share.who)));
    }
    for one in vitals.readings.iter().rev() {
        for share in &one.by_job {
            let (key, name) = whose(&share.who);
            if !order.iter().any(|(held, ..)| *held == key) {
                order.push((key, name, swatch_of(&share.who, hues), rank(&share.who).max(1)));
            }
        }
    }
    order.sort_by_key(|(.., rank)| *rank);
    let mut names: Vec<String> = Vec::new();
    for (key, name, ..) in &order {
        let twice = order.iter().filter(|(_, other, ..)| other == name).count() > 1;
        names.push(if twice { format!("{name} ({})", key.chars().take(6).collect::<String>()) } else { name.clone() });
    }
    let rows: Vec<Row> = vitals
        .readings
        .iter()
        .filter(|one| !one.by_job.is_empty())
        .flat_map(|one| {
            order.iter().zip(&names).map(move |((key, ..), name)| {
                let used = one.by_job.iter().find(|share| whose(&share.who).0 == *key).map_or(0., |share| share.cores);
                row(json!({"at": one.at_ms, "v": percent(used), "s": name}))
            })
        })
        .collect();
    let layer = json!({
        "mark": {"type": "area", "interpolate": "monotone"},
        "encoding": {
            "x": {"field": "at", "type": "temporal"},
            "y": {"field": "v", "type": "quantitative", "title": "Percent of the CPU", "scale": {"domain": [0, 100]}},
            "color": {"field": "s", "type": "nominal", "sort": names.clone()}
        }
    });
    let graph = (!rows.is_empty()).then(|| chart_of(vec![layer], &rows)).flatten().map(|chart| Graph { id: "by-job", chart, legend: Vec::new(), unsaved: false, tall: 3.5, name: "CPU by Job".into() });
    let rows = newest
        .into_iter()
        .flat_map(|one| one.by_job.iter())
        .map(|share| {
            let (key, _) = whose(&share.who);
            let name = order.iter().zip(&names).find(|((held, ..), _)| *held == key).map_or_else(|| whose(&share.who).1, |(_, name)| name.clone());
            ShareRow { key, name, swatch: swatch_of(&share.who, hues), percent: percent(share.cores), memory_gb: share.memory_gb, doing: share.doing.map(doing_said) }
        })
        .collect();
    let latest = vitals.readings.last();
    ByJob {
        graph,
        slots: order.iter().map(|(_, _, swatch, _)| *swatch).collect(),
        legend: names.into_iter().zip(order.iter().map(|(_, _, swatch, _)| *swatch)).collect(),
        rows,
        took_ms: latest.and_then(|one| one.by_job_ms),
        skipped: latest.is_some_and(|one| one.by_job_skipped),
    }
}
