//! Settings › Limits: "tiles fill the page", the owner's take B. A head band in the page's hue, then each group's
//! small head over a grid of tiles, one setting to a tile: its title, what it does, and its control at the foot.
//! A count is stepped, a size or a figure typed with its unit inside, a flag switched. A value changed from what
//! ships is drawn in the accent, with what ships and a Reset beside it. The tiles are drawn in `tiles.rs`, which
//! Tuning draws its own the same way.

use gpui::{AnyElement, App, Context, FocusHandle, Hsla, Window};
use ipc::{Setting, SettingKind, SettingValue, SettingsList};

use super::entries::{self, Entry};
use super::overlay::SettingsOverlay;
use super::tiles::{Tiled, Tiles};
use crate::look::{token, Look};

/// A group of tiles: its head, the glyph on each tile, and the keys it holds in the order they are drawn.
pub struct Group {
    pub name: &'static str,
    pub glyph: &'static str,
    pub keys: &'static [&'static str],
}

pub const GROUPS: &[Group] = &[
    Group { name: "At once", glyph: "layers", keys: &["limits.dronesAtOnce", "limits.checksAtOnce", "limits.watchesAtOnce", "limits.watchesPerJob"] },
    Group {
        name: "Memory and disk",
        glyph: "hard-drive",
        keys: &["limits.memorySparePercent", "limits.diskFloorGib", "limits.diskReclaimFloorGib", "limits.slotBuildTrimAfterDays", "limits.slotBuildCeilingGib"],
    },
    Group {
        name: "Agents",
        glyph: "bot",
        keys: &["limits.standingRulesKib", "limits.contextWatch", "limits.contextWatchKtokens", "limits.disputeReadMinutes"],
    },
    Group { name: "Merge queue", glyph: "git-merge", keys: &["limits.queueRequeuesPerCommit"] },
    Group { name: "Ports", glyph: "network", keys: &["limits.portRangeBase", "limits.portBlockGranule"] },
];

/// The counts, stepped by one a press.
pub(super) const COUNTS: &[&str] = &["limits.dronesAtOnce", "limits.checksAtOnce", "limits.watchesAtOnce", "limits.watchesPerJob", "limits.queueRequeuesPerCommit", "limits.portBlockGranule"];

/// A setting this page draws: any in the Limits section but a value Bridge owns, and one Tuning draws. The
/// Operator's pause is drawn here, though the generic form leaves the Operator's settings to their own page.
pub fn holds(one: &Setting) -> bool {
    entries::section_id(&one.section) == "limits" && !matches!(one.kind, SettingKind::Json) && !super::placed::tuning_holds(one)
}

/// The groups the list fills, each with its settings. A Limits key the map does not name goes at the end of the
/// last group, so nothing Fleet sends is dropped.
/// The groups as the shared tiles draw them.
pub(super) fn tiled(list: &SettingsList) -> Vec<Tiled<'_>> {
    grouped(list).into_iter().map(|(group, rows)| Tiled { name: group.name, glyph: group.glyph, rows }).collect()
}

pub fn grouped(list: &SettingsList) -> Vec<(&'static Group, Vec<&Setting>)> {
    let held: Vec<&Setting> = list.settings.iter().filter(|one| holds(one)).collect();
    let mut groups: Vec<(&'static Group, Vec<&Setting>)> =
        GROUPS.iter().map(|group| (group, group.keys.iter().filter_map(|key| held.iter().copied().find(|one| one.key == *key)).collect())).collect();
    let extra = held.iter().copied().filter(|one| !GROUPS.iter().any(|group| group.keys.contains(&one.key.as_str())));
    if let Some((_, last)) = groups.last_mut() {
        last.extend(extra);
    }
    groups.retain(|(_, rows)| !rows.is_empty());
    groups
}

/// Whether the count is drawn as a stepper, whose presses are its only controls.
pub fn is_stepped(one: &Setting) -> bool {
    super::tiles::is_stepped(one)
}

/// What settings.json holds for it, else what is in force: the value a press steps from, and the one a row shows, so
/// a setting waiting on a restart reads what he chose.
pub(crate) fn current(one: &Setting) -> &SettingValue {
    one.saved.as_ref().unwrap_or(&one.value)
}

/// Saved, and not what ships.
pub(crate) fn changed(one: &Setting) -> bool {
    one.saved.as_ref().is_some_and(|saved| *saved != one.default)
}

/// A value one press on More or Fewer reaches: a step off `at`, kept inside `min..=max`.
pub fn stepped(at: i64, by: i64, min: i64, max: i64) -> i64 {
    at.saturating_add(by).clamp(min, max)
}

/// A unit as a person reads it beside a figure: `%` for percent, `k tokens`, `min`; a port has none.
pub fn unit_shown(unit: &str) -> &str {
    match unit {
        "percent" => "%",
        "thousand tokens" => "k tokens",
        "minutes" => "min",
        "port" => "",
        other => other,
    }
}

/// The stops the page's controls take, in the order they are drawn: Open, then each tile's controls.
pub fn stops(this: &SettingsOverlay, list: &SettingsList, cx: &App) -> Vec<FocusHandle> {
    super::tiles::stops(this, &tiled(list), cx)
}

/// The figure's ink, and the edge of its stepper or field: the accent where the value is not what ships.
pub(super) fn frame_ink(look: &Look, lit: bool) -> (Hsla, Hsla) {
    let edge = look.color(token::BORDER_DEFAULT);
    if lit {
        let accent = look.color(token::ACCENT);
        (accent, edge.blend(accent.opacity(0.6)))
    } else {
        (look.color(token::FG_DEFAULT), edge)
    }
}

impl SettingsOverlay {
    /// The page: its band, then each group of tiles, or bones while Fleet has not answered.
    pub(super) fn render_limits(&self, entry: &Entry, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let groups = self.list.as_ref().map(tiled);
        self.tiles_page(entry, Tiles { ids: "limits", groups }, look, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setting(key: &str) -> Setting {
        Setting {
            key: key.into(),
            group: "Fleet".into(),
            section: "Limits".into(),
            title: key.into(),
            description: String::new(),
            tip: None,
            kind: SettingKind::Integer { min: 1, max: 8, unit: None },
            default: SettingValue::Integer(2),
            value: SettingValue::Integer(2),
            saved: None,
            applies: ipc::SettingApplies::Live,
            pending_restart: false,
            overridden_by_env: None,
        }
    }

    #[test]
    fn a_step_stays_inside_the_range() {
        assert_eq!(stepped(3, 1, 1, 8), 4);
        assert_eq!(stepped(8, 1, 1, 8), 8);
        assert_eq!(stepped(1, -1, 1, 8), 1);
        assert_eq!(stepped(i64::MAX, 1, 1, 8), 8);
    }

    #[test]
    fn every_key_of_the_map_is_in_one_group_and_the_counts_are_in_the_map() {
        let all: Vec<&str> = GROUPS.iter().flat_map(|group| group.keys.iter().copied()).collect();
        assert_eq!(all.len(), 16);
        let mut once = all.clone();
        once.sort_unstable();
        once.dedup();
        assert_eq!(once.len(), all.len());
        assert!(COUNTS.iter().all(|key| all.contains(key)));
    }

    #[test]
    fn a_limits_key_the_map_does_not_name_is_left_to_tuning() {
        let list = SettingsList { path: String::new(), refused: None, settings: vec![setting("limits.zebra"), setting("limits.dronesAtOnce"), setting("limits.portBlockGranule")] };
        let groups = grouped(&list);
        let names: Vec<&str> = groups.iter().map(|(group, _)| group.name).collect();
        assert_eq!(names, ["At once", "Ports"]);
        let ports: Vec<&str> = groups[1].1.iter().map(|one| one.key.as_str()).collect();
        assert_eq!(ports, ["limits.portBlockGranule"]);
        assert!(groups.iter().all(|(_, ones)| ones.iter().all(|one| one.key != "limits.zebra")), "Tuning draws it, not Limits");
    }

    #[test]
    fn units_read_as_the_page_writes_them() {
        assert_eq!(unit_shown("percent"), "%");
        assert_eq!(unit_shown("thousand tokens"), "k tokens");
        assert_eq!(unit_shown("minutes"), "min");
        assert_eq!(unit_shown("port"), "");
        assert_eq!(unit_shown("GiB"), "GiB");
        assert_eq!(unit_shown("KiB"), "KiB");
        assert_eq!(unit_shown("days"), "days");
    }

    #[test]
    fn a_value_is_changed_only_where_saved_and_not_what_ships() {
        let mut one = setting("limits.dronesAtOnce");
        assert!(!changed(&one));
        one.saved = Some(SettingValue::Integer(2));
        assert!(!changed(&one));
        one.saved = Some(SettingValue::Integer(3));
        assert!(changed(&one));
    }

    #[test]
    fn a_setting_waiting_on_a_restart_shows_what_he_saved_and_resets_to_what_ships() {
        let mut one = setting("timeouts.commandSeconds");
        one.kind = SettingKind::Seconds { min: 5, max: 300 };
        one.default = SettingValue::Integer(15);
        one.value = SettingValue::Integer(15);
        one.saved = Some(SettingValue::Integer(30));
        one.pending_restart = true;
        assert_eq!(*current(&one), SettingValue::Integer(30), "the field reads the saved value, not the one in force");
        assert!(changed(&one));
        assert_eq!(super::super::rows::default_words(&one), "15 seconds", "Reset goes back to what ships");
        one.saved = None;
        assert_eq!(*current(&one), SettingValue::Integer(15), "nothing saved: what is in force");
    }
}
