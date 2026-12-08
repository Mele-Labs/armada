//! What Codex's plan and the proxy's budget have used, for the title bar's rings. **Read, never
//! asked of a process**: Codex writes its account's windows and the turn's context into the thread's
//! rollout under `~/.codex/sessions`, so a turn's end reads the file it already wrote. The proxy is
//! asked over HTTP, on a slow cadence the caller keeps.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Duration;

use adapter_traits::Secret;
use serde::Deserialize;

use crate::codex_setup::{CodexProxy, CODEX_PROXY_NAME};

/// The context window Codex's models run in, where its rollout names none.
pub const CODEX_CONTEXT_WINDOW: u64 = 272_000;

/// Where Codex keeps its threads' rollouts, under the person's home: `YYYY/MM/DD/rollout-*.jsonl`.
const SESSIONS: &str = ".codex/sessions";

/// How much of a rollout's end is read. A turn writes its counts after every model call, so the
/// last of them is near the end; a rollout grows to tens of megabytes.
const TAIL: u64 = 1 << 20;

/// What a Codex turn left in its rollout.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CodexReading {
    /// The account's windows, `five_hour` and `seven_day`, unbanded. Empty where the turn ran
    /// through a proxy, whose rollout carries none.
    pub windows: Vec<ipc::PlanWindow>,
    /// The context the thread holds and the window it runs in.
    pub context: Option<(u64, u64)>,
}

/// The newest reading in thread `thread`'s rollout under `home`, else in the newest rollout.
/// **Blocking.** `None` where there is no rollout, or none of its lines says anything.
pub fn codex_reading(home: &Path, thread: Option<&str>) -> Option<CodexReading> {
    let file = rollout_of(&home.join(SESSIONS), thread)?;
    let reading = reading_in(&tail_of(&file)?);
    (!reading.windows.is_empty() || reading.context.is_some()).then_some(reading)
}

/// The rollout of `thread`, looked for newest day first, or the newest written of the newest day's.
fn rollout_of(sessions: &Path, thread: Option<&str>) -> Option<PathBuf> {
    let named = |name: &str| !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let thread = thread.map(str::trim).filter(|thread| named(thread));
    for year in newest_first(sessions) {
        for month in newest_first(&year) {
            for day in newest_first(&month) {
                let Ok(listed) = fs::read_dir(&day) else { continue };
                let rollouts = listed.flatten().map(|entry| entry.path()).filter(|path| {
                    path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.starts_with("rollout-") && name.ends_with(".jsonl"))
                });
                let found = match thread {
                    Some(thread) => {
                        let tail = format!("{thread}.jsonl");
                        rollouts.into_iter().find(|path| path.to_string_lossy().ends_with(&tail))
                    }
                    None => rollouts.max_by_key(|path| fs::metadata(path).and_then(|meta| meta.modified()).ok()),
                };
                if found.is_some() {
                    return found;
                }
            }
        }
    }
    None
}

fn newest_first(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(dir)
        .map(|read| read.flatten().map(|entry| entry.path()).filter(|path| path.is_dir()).collect())
        .unwrap_or_default();
    found.sort();
    found.reverse();
    found
}

fn tail_of(file: &Path) -> Option<String> {
    let mut opened = File::open(file).ok()?;
    let length = opened.metadata().ok()?.len();
    let from = length.saturating_sub(TAIL);
    opened.seek(SeekFrom::Start(from)).ok()?;
    let mut bytes = Vec::new();
    opened.read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    // A tail cut mid-line starts on the next whole one.
    Some(match from {
        0 => text,
        _ => text.split_once('\n').map(|(_, rest)| rest.to_string()).unwrap_or_default(),
    })
}

#[derive(Deserialize)]
struct Line {
    #[serde(default)]
    payload: Option<Payload>,
}

#[derive(Deserialize)]
struct Payload {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    info: Option<Info>,
    #[serde(default)]
    rate_limits: Option<Limits>,
}

#[derive(Deserialize)]
struct Info {
    #[serde(default)]
    last_token_usage: Option<Tokens>,
    #[serde(default)]
    model_context_window: Option<u64>,
}

#[derive(Deserialize)]
struct Tokens {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
}

#[derive(Deserialize)]
struct Limits {
    #[serde(default)]
    primary: Option<Limit>,
    #[serde(default)]
    secondary: Option<Limit>,
}

#[derive(Deserialize)]
struct Limit {
    #[serde(default)]
    used_percent: f64,
    #[serde(default)]
    window_minutes: Option<u64>,
    /// Seconds since the epoch.
    #[serde(default)]
    resets_at: Option<i64>,
}

/// The last windows and the last context in `text`'s `token_count` lines, read from the end.
fn reading_in(text: &str) -> CodexReading {
    let mut reading = CodexReading::default();
    for line in text.lines().rev().filter(|line| line.contains("\"token_count\"")) {
        let Some(payload) = ipc::decode::<Line>("a Codex rollout line", line.as_bytes()).ok().and_then(|line| line.payload) else {
            continue;
        };
        if payload.kind != "token_count" {
            continue;
        }
        if reading.windows.is_empty() {
            if let Some(limits) = payload.rate_limits {
                reading.windows = [("five_hour", 300, limits.primary), ("seven_day", 10_080, limits.secondary)]
                    .into_iter()
                    .filter_map(|(kind, minutes, limit)| window_of(kind, minutes, limit?))
                    .collect();
            }
        }
        if reading.context.is_none() {
            if let Some(info) = payload.info {
                if let Some(tokens) = info.last_token_usage {
                    let window = info.model_context_window.filter(|window| *window > 0).unwrap_or(CODEX_CONTEXT_WINDOW);
                    reading.context = Some((tokens.input_tokens + tokens.output_tokens, window));
                }
            }
        }
        if !reading.windows.is_empty() && reading.context.is_some() {
            break;
        }
    }
    reading
}

/// A window named by its length: 300 minutes is the five-hour one, 10,080 the week. One that says
/// no length is taken as the slot it came in.
fn window_of(kind: &'static str, minutes: u64, limit: Limit) -> Option<ipc::PlanWindow> {
    let named = match limit.window_minutes {
        Some(300) => "five_hour",
        Some(10_080) => "seven_day",
        Some(_) => return None,
        None if minutes > 0 => kind,
        None => return None,
    };
    Some(ipc::PlanWindow {
        kind: named.into(),
        percent_used: limit.used_percent.max(0.).round() as u32,
        resets_at: limit.resets_at.map(|at| ipc::Instant::carried(rfc3339_of(at))),
        band: ipc::RingBand::default(),
    })
}

/// `2026-12-05T14:00:00Z` for seconds since the epoch.
fn rfc3339_of(epoch_seconds: i64) -> String {
    let (year, month, day) = crate::bucket_signing::civil(epoch_seconds.div_euclid(86_400));
    let in_day = epoch_seconds.rem_euclid(86_400);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", in_day / 3_600, in_day % 3_600 / 60, in_day % 60)
}

#[derive(Deserialize)]
struct KeyInfo {
    #[serde(default)]
    info: Option<KeySpend>,
}

#[derive(Deserialize)]
struct KeySpend {
    #[serde(default)]
    spend: f64,
    #[serde(default)]
    max_budget: Option<f64>,
    #[serde(default)]
    budget_reset_at: Option<String>,
}

/// What the proxy's key has spent, and its `spend_limit` window where the key has a budget, asked of
/// its `/key/info` with `key` as a bearer token. **Blocking.** What it says on a refusal names the
/// status and never the key.
pub fn ask_proxy_spend(
    proxy: &CodexProxy,
    key: &Secret<String>,
    within: Duration,
) -> Result<(ipc::PlanSpend, Option<ipc::PlanWindow>), String> {
    let client = reqwest::blocking::Client::builder().timeout(within).build().map_err(|why| why.to_string())?;
    let answer = client
        .get(format!("{}/key/info", proxy.url()))
        .bearer_auth(key.expose())
        .send()
        .map_err(|_| format!("{CODEX_PROXY_NAME} at {} did not answer.", proxy.url()))?;
    let status = answer.status();
    if !status.is_success() {
        return Err(format!("{CODEX_PROXY_NAME} at {} refused the key's ask for its spend ({status}).", proxy.url()));
    }
    let bytes = answer.bytes().map_err(|_| format!("{CODEX_PROXY_NAME}'s spend was cut short."))?;
    let read: KeyInfo = ipc::decode("a proxy's key spend", &bytes).map_err(|why| why.to_string())?;
    let info = read.info.ok_or_else(|| format!("{CODEX_PROXY_NAME} said nothing of the key's spend."))?;
    Ok(spend_of(info))
}

fn spend_of(info: KeySpend) -> (ipc::PlanSpend, Option<ipc::PlanWindow>) {
    let cents = |dollars: f64| (dollars.max(0.) * 100.).round() as u64;
    let budget = info.max_budget.filter(|budget| *budget > 0.);
    let spend = ipc::PlanSpend { spent_cents: cents(info.spend), budget_cents: budget.map(cents) };
    let window = budget.map(|budget| ipc::PlanWindow {
        kind: "spend_limit".into(),
        percent_used: (info.spend.max(0.) / budget * 100.).round() as u32,
        resets_at: info.budget_reset_at.as_deref().and_then(instant_of).map(ipc::Instant::carried),
        band: ipc::RingBand::default(),
    });
    (spend, window)
}

/// The proxy's reset stamp with an offset, where it wrote one without: its stamps are UTC.
fn instant_of(stamp: &str) -> Option<String> {
    let stamp = stamp.trim();
    let (_, time) = stamp.split_once('T')?;
    let offset = time.ends_with('Z') || time.contains('+') || time.contains('-');
    Some(if offset { stamp.to_string() } else { format!("{stamp}Z") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stamp_without_an_offset_is_taken_as_utc() {
        assert_eq!(instant_of("2026-12-08T00:00:00").as_deref(), Some("2026-12-08T00:00:00Z"));
        assert_eq!(instant_of("2026-12-08T00:00:00+00:00").as_deref(), Some("2026-12-08T00:00:00+00:00"));
        assert_eq!(instant_of("never"), None);
    }

    #[test]
    fn seconds_since_the_epoch_read_as_a_stamp() {
        assert_eq!(rfc3339_of(1_764_943_200), "2025-12-05T14:00:00Z");
    }

    #[test]
    fn a_spend_past_its_budget_runs_past_a_hundred() {
        let (spend, window) = spend_of(KeySpend { spend: 55.004, max_budget: Some(50.), budget_reset_at: None });
        assert_eq!(spend, ipc::PlanSpend { spent_cents: 5_500, budget_cents: Some(5_000) });
        assert_eq!(window.map(|window| window.percent_used), Some(110));
        let (spend, window) = spend_of(KeySpend { spend: 3.2, max_budget: None, budget_reset_at: None });
        assert_eq!(spend.budget_cents, None);
        assert_eq!(window, None);
    }
}
