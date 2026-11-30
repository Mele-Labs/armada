//! The Bridge's own waits and counts that Fleet's settings set: how long arrivals are batched into a banner, how
//! long builds differ before a toast says so, how old another Mac's merge claim is before it reads as stale, how
//! long the merge line rests on a repository, how many commits behind a bay is wrong, and how many toasts are drawn
//! and kept. Set from the settings as they
//! arrive, as `ui_sounds::set_on` is, and the ships value until Fleet has answered. The sound level is
//! `ui_sounds::set_volume`.

use std::cell::Cell;
use std::time::Duration;

use ipc::{SettingValue, SettingsList};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Dials {
    banner_batch: Duration,
    builds_differ: Duration,
    claim_stale_minutes: i64,
    merge_rotate: Duration,
    toasts_shown: usize,
    toasts_kept: usize,
    slot_behind_commits: u32,
}

/// What ships, which the settings' own defaults repeat.
const SHIPS: Dials = Dials {
    banner_batch: Duration::from_millis(2000),
    builds_differ: Duration::from_secs(45),
    claim_stale_minutes: 60,
    merge_rotate: Duration::from_secs(15),
    toasts_shown: 3,
    toasts_kept: 200,
    slot_behind_commits: 20,
};

thread_local! {
    static HELD: Cell<Dials> = const { Cell::new(SHIPS) };
}

/// Take the dials from the list: a key the list lacks or holds as another kind keeps what ships.
pub fn set(list: &SettingsList) {
    let number = |key: &str| {
        list.settings.iter().find(|one| one.key == key).and_then(|one| match one.value {
            SettingValue::Integer(n) if n >= 0 => Some(n as u64),
            _ => None,
        })
    };
    let mut dials = SHIPS;
    if let Some(ms) = number("timeouts.bannerBatchMs") {
        dials.banner_batch = Duration::from_millis(ms);
    }
    if let Some(seconds) = number("timeouts.buildsDifferSeconds") {
        dials.builds_differ = Duration::from_secs(seconds);
    }
    if let Some(minutes) = number("timeouts.mergeClaimStaleMinutes") {
        dials.claim_stale_minutes = i64::try_from(minutes).unwrap_or(i64::MAX);
    }
    if let Some(seconds) = number("timeouts.mergeLineRotateSeconds").filter(|seconds| *seconds > 0) {
        dials.merge_rotate = Duration::from_secs(seconds);
    }
    if let Some(shown) = number("limits.toastsShown") {
        dials.toasts_shown = shown as usize;
    }
    if let Some(kept) = number("limits.toastsKept") {
        dials.toasts_kept = kept as usize;
    }
    if let Some(commits) = number("limits.slotBehindCommits") {
        dials.slot_behind_commits = u32::try_from(commits).unwrap_or(u32::MAX);
    }
    HELD.set(dials);
}

/// How long arrivals are collected before one banner goes out, counted from the first.
pub fn banner_batch() -> Duration {
    HELD.get().banner_batch
}

/// How long the Macs must have run different builds before the toast says so.
pub fn builds_differ() -> Duration {
    HELD.get().builds_differ
}

/// How many minutes another Mac's merge claim stands before it reads as stale.
pub fn claim_stale_minutes() -> i64 {
    HELD.get().claim_stale_minutes
}

/// How long the stacked merge line rests on one repository before it moves to the next.
pub fn merge_rotate() -> Duration {
    HELD.get().merge_rotate
}

/// The most toasts drawn at once.
pub fn toasts_shown() -> usize {
    HELD.get().toasts_shown
}

/// How many commits behind its base a bay is before it reads as wrong.
pub fn slot_behind_commits() -> u32 {
    HELD.get().slot_behind_commits
}

/// The most toasts the history file keeps.
pub fn toasts_kept() -> usize {
    HELD.get().toasts_kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use ipc::{Setting, SettingApplies, SettingKind};

    fn setting(key: &str, value: SettingValue) -> Setting {
        Setting {
            key: key.into(),
            group: "Fleet".into(),
            section: "Timeouts".into(),
            title: key.into(),
            description: String::new(),
            tip: None,
            kind: SettingKind::Integer { min: 0, max: 100000, unit: None },
            default: SettingValue::Integer(1),
            value,
            saved: None,
            applies: SettingApplies::Live,
            pending_restart: false,
            overridden_by_env: None,
        }
    }

    #[test]
    fn the_list_sets_each_dial_and_a_missing_key_keeps_what_ships() {
        assert_eq!(banner_batch(), Duration::from_millis(2000), "ships before Fleet has answered");
        let list = SettingsList {
            path: String::new(),
            refused: None,
            settings: vec![setting("timeouts.bannerBatchMs", SettingValue::Integer(500)), setting("limits.toastsShown", SettingValue::Integer(5)), setting("limits.toastsKept", SettingValue::Text("x".into()))],
        };
        set(&list);
        assert_eq!(banner_batch(), Duration::from_millis(500));
        assert_eq!(toasts_shown(), 5);
        assert_eq!(toasts_kept(), 200, "another kind keeps what ships");
        assert_eq!(builds_differ(), Duration::from_secs(45));
        set(&SettingsList { path: String::new(), refused: None, settings: Vec::new() });
        assert_eq!(banner_batch(), Duration::from_millis(2000), "a list without the key puts back what ships");
    }
}
