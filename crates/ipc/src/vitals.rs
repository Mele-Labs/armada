//! The Vitals page on the wire: the machine read every `timeouts.resourcePollSeconds`, the limits that hold it with
//! what ships, what the Check gate is doing, and every change made to a limit, by whom. `docs/concepts/vitals.md`.
//!
//! **A figure the machine would not give is `null`**, never a zero: an unread swap is not an empty one.

use serde::{Deserialize, Serialize};

use crate::{Setting, SettingValue};

/// How far back `get_vitals` reaches: `?span=15m`, `1h`, `6h` or `24h`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VitalsSpan {
    #[serde(rename = "15m")]
    Quarter,
    #[serde(rename = "1h")]
    Hour,
    #[serde(rename = "6h")]
    Six,
    #[serde(rename = "24h")]
    Day,
}

impl VitalsSpan {
    /// The span a query names, or `None` for any other word.
    pub fn named(said: &str) -> Option<VitalsSpan> {
        match said {
            "15m" => Some(VitalsSpan::Quarter),
            "1h" => Some(VitalsSpan::Hour),
            "6h" => Some(VitalsSpan::Six),
            "24h" => Some(VitalsSpan::Day),
            _ => None,
        }
    }

    /// How far back it reaches, in milliseconds.
    pub fn reach_ms(self) -> i64 {
        match self {
            VitalsSpan::Quarter => 15 * 60_000,
            VitalsSpan::Hour => 60 * 60_000,
            VitalsSpan::Six => 6 * 60 * 60_000,
            VitalsSpan::Day => 24 * 60 * 60_000,
        }
    }

    /// The least time between two readings sent, so a long span sends about as many as an hour: every one for an hour
    /// or less, one a minute for six hours, one in five minutes for a day.
    pub fn every_ms(self) -> i64 {
        match self {
            VitalsSpan::Quarter | VitalsSpan::Hour => 0,
            VitalsSpan::Six => 60_000,
            VitalsSpan::Day => 5 * 60_000,
        }
    }
}

/// Cores busy compiling, by who started the compile, nearest first up its ancestry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CompileCores {
    /// Under an `armada check` someone ran.
    pub armada_check: f64,
    /// Started by Fleet itself: a gate's Check, a seed warm-up.
    pub fleet_build: f64,
    pub rust_analyzer: f64,
    /// Anything else, an agent's own `cargo` among them.
    pub bare_cargo: f64,
}

/// One reading of the machine.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct VitalsReading {
    /// Milliseconds since the epoch.
    pub at_ms: i64,
    pub load1: Option<f64>,
    pub load5: Option<f64>,
    pub load15: Option<f64>,
    /// Cores busy, off the process table.
    pub busy_cores: Option<f64>,
    /// The kernel's memory pressure level: 1 normal, 2 warn, 4 critical.
    pub pressure: Option<u32>,
    /// Memory in use, in GB, as Activity Monitor counts it.
    pub memory_used_gb: Option<f64>,
    /// What the compressor occupies, in GB.
    pub compressed_gb: Option<f64>,
    pub swap_used_gb: Option<f64>,
    pub swap_total_gb: Option<f64>,
    /// GiB free on the volume the slots are on.
    pub disk_free_gib: Option<f64>,
    /// Fleet's own process, in percent of one core, since the reading before.
    pub fleet_cpu_percent: Option<f64>,
    /// The machine's Check slots some process holds, of `check_slots`: every `armada check` and Fleet's own.
    pub check_slots_in_use: u32,
    pub check_slots: u32,
    /// Checks waiting for a slot or for one of Fleet's places, and how long the one waiting longest has, in seconds.
    pub checks_waiting: u32,
    pub longest_wait_seconds: Option<u64>,
    /// The compiler pool's tokens builds hold, of `compiler_pool`. `null` where Fleet runs no pool.
    pub compiler_tokens_in_use: Option<u32>,
    pub compiler_pool: Option<u32>,
    /// Agents with a turn running.
    pub drones_working: u32,
    /// `null` until two readings are taken.
    pub compile_cores: Option<CompileCores>,
}

/// Why the Check gate holds Checks back, as `checks_runner::GateLimits::short` reads the newest reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "short", rename_all = "snake_case")]
pub enum VitalsShort {
    /// The kernel's pressure `level`, at or over `at`.
    Memory { level: u32, at: u32 },
    /// The load in the window read, rounded, at or over `limit`.
    Load { load: u32, limit: u32, window_minutes: u32 },
}

/// What the gate is doing now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VitalsGate {
    /// `null` while the machine is not short and Checks start as slots free.
    pub short: Option<VitalsShort>,
    /// While short, another Check starts only while fewer slots than this are in use.
    pub while_short: u32,
}

/// Who changed a limit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum LimitChangedBy {
    /// From Bridge, or any call through no agent's door.
    Owner,
    /// A Job, through its door: its id and its title as it stood.
    Job { session_id: String, title: String },
    /// An agent's door Fleet could not place against a Job.
    Agent,
}

/// One change to a limit, as the log keeps it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LimitChange {
    pub id: u64,
    /// Milliseconds since the epoch.
    pub at_ms: i64,
    pub key: String,
    /// What was in force before, and after.
    pub from: SettingValue,
    pub to: SettingValue,
    pub by: LimitChangedBy,
    /// The change this one undid, where it was an Undo.
    pub undoes: Option<u64>,
    /// The change that undid this one, once one has.
    pub undone_by: Option<u64>,
}

/// `get_vitals`: the readings over the span, oldest first, the machine's size, the limits as `get_settings` lists
/// them, the gate, and the change log, newest first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vitals {
    pub span: VitalsSpan,
    pub readings: Vec<VitalsReading>,
    pub cores: u32,
    pub memory_gb: Option<f64>,
    /// Each setting the page draws, with its value in force, what the file holds and what ships.
    pub limits: Vec<Setting>,
    pub gate: VitalsGate,
    pub changes: Vec<LimitChange>,
}

/// `vitals.changed`: a new reading, or a change to a limit, with the gate after it and the newest changes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VitalsChanged {
    /// `null` where a limit changed and nothing was read.
    pub reading: Option<VitalsReading>,
    pub gate: VitalsGate,
    /// The log, newest first, where a limit changed; empty after a reading alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<LimitChange>,
}

/// `change_limit`: set `key` to `value`, or undo the logged change `undo`, putting back what it changed from. One
/// of the two.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeLimit {
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub value: Option<SettingValue>,
    #[serde(default)]
    pub undo: Option<u64>,
}

/// `change_limit`'s answer: the change logged and the limits after it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LimitChanged {
    pub change: LimitChange,
    pub limits: Vec<Setting>,
}
