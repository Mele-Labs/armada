//! The Vitals page's readings, kept a day, and the log of changes to limits. `docs/concepts/vitals.md`.

use rusqlite::{params, OptionalExtension};

use crate::error::{fault, WriteError};
use crate::open::Store;

/// How long a reading is kept unless Fleet says otherwise: the page's longest span.
pub const READINGS_KEPT_MS: i64 = 24 * 60 * 60 * 1000;

/// One reading of the machine, as `ipc::VitalsReading` carries it. `None` is a figure the machine would not give.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeptVitals {
    pub at_ms: i64,
    pub load: [Option<f64>; 3],
    pub busy_cores: Option<f64>,
    pub pressure: Option<u32>,
    pub memory_used_gb: Option<f64>,
    pub compressed_gb: Option<f64>,
    pub swap_used_gb: Option<f64>,
    pub swap_total_gb: Option<f64>,
    pub disk_free_gib: Option<f64>,
    pub fleet_cpu_percent: Option<f64>,
    pub check_slots_in_use: u32,
    pub check_slots: u32,
    pub checks_waiting: u32,
    pub longest_wait_seconds: Option<u64>,
    pub compiler_tokens_in_use: Option<u32>,
    pub compiler_pool: Option<u32>,
    pub drones_working: u32,
    /// Cores compiling under an `armada check`, Fleet, rust-analyzer and anything else, in that order.
    pub compile_cores: Option<[f64; 4]>,
    /// The machine by whom it is used, as `ipc::VitalsReading::by_job` carries it.
    pub by_job: Vec<KeptShare>,
    /// Whole milliseconds the pass that made `by_job` took. `None` where the process table would not read.
    pub by_job_ms: Option<u32>,
    /// The pass took longer than its budget, so `by_job` was left empty.
    pub by_job_skipped: bool,
}

/// Whom a share is put to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeptWho {
    Job { id: String, title: String },
    Fleet,
    OtherApps,
}

/// One share of the machine at a reading. `doing` is the wire's spelling: `cargo_check`, `agent` and the rest.
#[derive(Clone, Debug, PartialEq)]
pub struct KeptShare {
    pub who: KeptWho,
    pub cores: f64,
    pub memory_gb: f64,
    pub doing: Option<String>,
}

/// The shares as the `by_job` column holds them: a JSON list, written and read here by hand.
fn shares_written(shares: &[KeptShare]) -> String {
    let list: Vec<serde_json::Value> = shares
        .iter()
        .map(|share| {
            let mut one = serde_json::Map::new();
            let who = match &share.who {
                KeptWho::Job { id, title } => {
                    one.insert("id".into(), id.clone().into());
                    one.insert("title".into(), title.clone().into());
                    "job"
                }
                KeptWho::Fleet => "fleet",
                KeptWho::OtherApps => "other_apps",
            };
            one.insert("who".into(), who.into());
            one.insert("cores".into(), share.cores.into());
            one.insert("memory_gb".into(), share.memory_gb.into());
            if let Some(doing) = &share.doing {
                one.insert("doing".into(), doing.clone().into());
            }
            serde_json::Value::Object(one)
        })
        .collect();
    serde_json::Value::Array(list).to_string()
}

/// A share a later build wrote in a shape this one does not read is left out, never the reading.
fn shares_read(text: &str) -> Vec<KeptShare> {
    let Ok(serde_json::Value::Array(list)) = serde_json::from_str::<serde_json::Value>(text) else { return Vec::new() };
    list.iter()
        .filter_map(|one| {
            let said = |key: &str| one.get(key).and_then(serde_json::Value::as_str).map(str::to_string);
            let who = match one.get("who")?.as_str()? {
                "job" => KeptWho::Job { id: said("id")?, title: said("title").unwrap_or_default() },
                "fleet" => KeptWho::Fleet,
                "other_apps" => KeptWho::OtherApps,
                _ => return None,
            };
            Some(KeptShare { who, cores: one.get("cores")?.as_f64()?, memory_gb: one.get("memory_gb")?.as_f64()?, doing: said("doing") })
        })
        .collect()
}

/// Who made a change, as the log names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeptChanger {
    Owner,
    Job { id: String, title: String },
    Agent,
}

/// One change to a limit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptLimitChange {
    pub id: u64,
    pub at_ms: i64,
    pub key: String,
    pub from: i64,
    /// Whether settings.json held a value for the key before the change. Where it held none, `from` is what shipped.
    pub from_saved: bool,
    pub to: i64,
    pub by: KeptChanger,
    pub undoes: Option<u64>,
    pub undone_by: Option<u64>,
}

fn failed(doing: &'static str) -> impl Fn(rusqlite::Error) -> WriteError {
    move |why| WriteError::Database(fault(doing)(why))
}

const READING_COLUMNS: &str = "at_ms, load1, load5, load15, busy_cores, pressure, memory_used_gb, compressed_gb, swap_used_gb, swap_total_gb, \
     disk_free_gib, fleet_cpu_percent, check_slots_in_use, check_slots, checks_waiting, longest_wait_seconds, compiler_tokens_in_use, \
     compiler_pool, drones_working, compile_armada_check, compile_fleet_build, compile_rust_analyzer, compile_bare_cargo, by_job, by_job_ms, by_job_skipped";

fn reading_of(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptVitals> {
    let whole = |n: Option<i64>| n.and_then(|n| u32::try_from(n).ok());
    let compile: [Option<f64>; 4] = [row.get(19)?, row.get(20)?, row.get(21)?, row.get(22)?];
    Ok(KeptVitals {
        at_ms: row.get(0)?,
        load: [row.get(1)?, row.get(2)?, row.get(3)?],
        busy_cores: row.get(4)?,
        pressure: whole(row.get(5)?),
        memory_used_gb: row.get(6)?,
        compressed_gb: row.get(7)?,
        swap_used_gb: row.get(8)?,
        swap_total_gb: row.get(9)?,
        disk_free_gib: row.get(10)?,
        fleet_cpu_percent: row.get(11)?,
        check_slots_in_use: whole(row.get(12)?).unwrap_or(0),
        check_slots: whole(row.get(13)?).unwrap_or(0),
        checks_waiting: whole(row.get(14)?).unwrap_or(0),
        longest_wait_seconds: row.get::<_, Option<i64>>(15)?.and_then(|n| u64::try_from(n).ok()),
        compiler_tokens_in_use: whole(row.get(16)?),
        compiler_pool: whole(row.get(17)?),
        drones_working: whole(row.get(18)?).unwrap_or(0),
        compile_cores: match compile {
            [Some(a), Some(b), Some(c), Some(d)] => Some([a, b, c, d]),
            _ => None,
        },
        by_job: shares_read(&row.get::<_, String>(23)?),
        by_job_ms: whole(row.get(24)?),
        by_job_skipped: row.get::<_, i64>(25)? != 0,
    })
}

const CHANGE_COLUMNS: &str = "id, at_ms, key, from_value, to_value, by_kind, by_job, by_title, undoes, undone_by, from_saved";

fn change_of(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptLimitChange> {
    let id = |n: Option<i64>| n.and_then(|n| u64::try_from(n).ok());
    let kind: String = row.get(5)?;
    let by = match kind.as_str() {
        "owner" => KeptChanger::Owner,
        "job" => KeptChanger::Job { id: row.get::<_, Option<String>>(6)?.unwrap_or_default(), title: row.get::<_, Option<String>>(7)?.unwrap_or_default() },
        _ => KeptChanger::Agent,
    };
    Ok(KeptLimitChange {
        id: id(row.get(0)?).unwrap_or(0),
        at_ms: row.get(1)?,
        key: row.get(2)?,
        from: row.get(3)?,
        to: row.get(4)?,
        by,
        undoes: id(row.get(8)?),
        undone_by: id(row.get(9)?),
        from_saved: row.get::<_, i64>(10)? != 0,
    })
}

impl Store {
    /// Keep `reading`, and drop every reading a day older than it. A second reading at the same instant replaces the first.
    pub fn keep_vitals_reading(&mut self, reading: &KeptVitals) -> Result<(), WriteError> {
        let doing = "keeping a reading of the machine";
        let tx = self.conn.transaction().map_err(failed(doing))?;
        let compile = reading.compile_cores.map_or([None; 4], |cores| cores.map(Some));
        tx.execute(
            &format!("INSERT OR REPLACE INTO vitals_readings ({READING_COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26)"),
            params![
                reading.at_ms,
                reading.load[0],
                reading.load[1],
                reading.load[2],
                reading.busy_cores,
                reading.pressure,
                reading.memory_used_gb,
                reading.compressed_gb,
                reading.swap_used_gb,
                reading.swap_total_gb,
                reading.disk_free_gib,
                reading.fleet_cpu_percent,
                reading.check_slots_in_use,
                reading.check_slots,
                reading.checks_waiting,
                reading.longest_wait_seconds.map(|n| i64::try_from(n).unwrap_or(i64::MAX)),
                reading.compiler_tokens_in_use,
                reading.compiler_pool,
                reading.drones_working,
                compile[0],
                compile[1],
                compile[2],
                compile[3],
                shares_written(&reading.by_job),
                reading.by_job_ms,
                i64::from(reading.by_job_skipped),
            ],
        )
        .map_err(failed(doing))?;
        tx.execute("DELETE FROM vitals_readings WHERE at_ms < ?1", [reading.at_ms - i64::from(self.retention.vitals_hours) * 60 * 60 * 1000]).map_err(failed(doing))?;
        tx.commit().map_err(failed(doing))
    }

    /// Every reading at or after `since_ms`, oldest first.
    pub fn vitals_readings(&self, since_ms: i64) -> Result<Vec<KeptVitals>, WriteError> {
        let doing = "reading the machine's readings";
        let mut statement =
            self.conn.prepare(&format!("SELECT {READING_COLUMNS} FROM vitals_readings WHERE at_ms >= ?1 ORDER BY at_ms")).map_err(failed(doing))?;
        let rows = statement.query_map([since_ms], reading_of).map_err(failed(doing))?;
        rows.collect::<Result<Vec<_>, _>>().map_err(failed(doing))
    }

    /// Log a change to `key` and answer it with its id. Where it `undoes` another, that one is marked undone by it.
    #[allow(clippy::too_many_arguments)]
    pub fn log_limit_change(
        &mut self,
        at_ms: i64,
        key: &str,
        from: i64,
        from_saved: bool,
        to: i64,
        by: &KeptChanger,
        undoes: Option<u64>,
    ) -> Result<KeptLimitChange, WriteError> {
        let doing = "logging a change to a limit";
        let (kind, job, title) = match by {
            KeptChanger::Owner => ("owner", None, None),
            KeptChanger::Job { id, title } => ("job", Some(id.as_str()), Some(title.as_str())),
            KeptChanger::Agent => ("agent", None, None),
        };
        let undoes_row = undoes.map(|n| i64::try_from(n).unwrap_or(i64::MAX));
        let tx = self.conn.transaction().map_err(failed(doing))?;
        tx.execute(
            "INSERT INTO limit_changes (at_ms, key, from_value, from_saved, to_value, by_kind, by_job, by_title, undoes) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![at_ms, key, from, i64::from(from_saved), to, kind, job, title, undoes_row],
        )
        .map_err(failed(doing))?;
        let id = tx.last_insert_rowid();
        if let Some(undone) = undoes_row {
            tx.execute("UPDATE limit_changes SET undone_by = ?1 WHERE id = ?2", params![id, undone]).map_err(failed(doing))?;
        }
        tx.commit().map_err(failed(doing))?;
        Ok(KeptLimitChange { id: u64::try_from(id).unwrap_or(0), at_ms, key: key.to_string(), from, from_saved, to, by: by.clone(), undoes, undone_by: None })
    }

    /// The change logged as `id`, where the log holds one.
    pub fn limit_change(&self, id: u64) -> Result<Option<KeptLimitChange>, WriteError> {
        let doing = "reading a change to a limit";
        let id = i64::try_from(id).unwrap_or(i64::MAX);
        self.conn.query_row(&format!("SELECT {CHANGE_COLUMNS} FROM limit_changes WHERE id = ?1"), [id], change_of).optional().map_err(failed(doing))
    }

    /// The newest `most` changes, newest first.
    pub fn limit_changes(&self, most: usize) -> Result<Vec<KeptLimitChange>, WriteError> {
        let doing = "reading the changes to limits";
        let most = i64::try_from(most).unwrap_or(i64::MAX);
        let mut statement = self.conn.prepare(&format!("SELECT {CHANGE_COLUMNS} FROM limit_changes ORDER BY id DESC LIMIT ?1")).map_err(failed(doing))?;
        let rows = statement.query_map([most], change_of).map_err(failed(doing))?;
        rows.collect::<Result<Vec<_>, _>>().map_err(failed(doing))
    }
}
