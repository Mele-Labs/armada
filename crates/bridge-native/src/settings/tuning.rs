//! Settings › Tuning: the values no other page shows, drawn as the tiles Limits draws. Whatever Fleet lists in a
//! section a number page covers, that no page names (`placed.rs`), is here, so a value promoted to a setting later
//! shows up with no Bridge edit. Grouped by what it tunes; a key the table does not name goes under Other.

use gpui::{AnyElement, App, Context, FocusHandle, Window};
use ipc::{Setting, SettingKind, SettingsList};

use super::entries::Entry;
use super::overlay::SettingsOverlay;
use super::tiles::{Tiled, Tiles};
use crate::look::Look;

/// An area: its head and the glyph on each of its tiles, with the keys it holds in the order they are drawn.
struct Area {
    name: &'static str,
    glyph: &'static str,
    keys: &'static [&'static str],
}

/// The areas, in the order they are drawn. Other holds what none names, and comes last.
const AREAS: &[Area] = &[
    Area {
        name: "Agents",
        glyph: "bot",
        keys: &[
            "timeouts.turnStuckMinutes",
            "timeouts.workHungMinutes",
            "timeouts.stepQuietMinutes",
            "timeouts.stopNoticeSeconds",
            "timeouts.repairMinutes",
            "timeouts.compactAfterMinutes",
            "tokens.compactFromKtokens",
            "limits.redStreak",
            "limits.slotBehindCommits",
        ],
    },
    Area {
        name: "GitHub",
        glyph: "github",
        keys: &[
            "timeouts.forgeConnectSeconds",
            "timeouts.forgeRequestSeconds",
            "timeouts.forgeDownloadSeconds",
            "timeouts.forgeBackoffSeconds",
            "timeouts.forgeBackoffMaxMinutes",
            "timeouts.prePrCheckSeconds",
            "limits.prePrTailLines",
            "timeouts.pullSafetyReadMinutes",
        ],
    },
    Area { name: "Autopilot", glyph: "plane", keys: &["timeouts.autopilotGraceSeconds", "limits.autopilotCallsPerPass"] },
    Area {
        name: "Disk",
        glyph: "hard-drive",
        keys: &["limits.diskReclaimMarginGib", "limits.walkBuildsKept", "timeouts.walkBuildMinutes", "retention.freeSlotCacheHours", "retention.freeSlotFolderHours", "retention.heldSlotIdleHours"],
    },
    Area {
        name: "History",
        glyph: "scroll-text",
        keys: &[
            "retention.timelineDays",
            "retention.featureUnusedDays",
            "retention.logbookFadeDays",
            "retention.logbookFadeSessions",
            "limits.logbookStandsAt",
            "retention.macActRunDays",
            "retention.requestRuns",
            "retention.vitalsHours",
        ],
    },
    Area {
        name: "Bridge",
        glyph: "monitor",
        keys: &[
            "timeouts.bannerBatchMs",
            "limits.uiSoundVolume",
            "timeouts.buildsDifferSeconds",
            "timeouts.mergeClaimStaleMinutes",
            "timeouts.mergeLineRotateSeconds",
            "limits.toastsShown",
            "limits.toastsKept",
        ],
    },
];

/// The head of what no area names.
const OTHER: (&str, &str) = ("Other", "ellipsis");

/// Time and size units: a figure in one is typed, never stepped.
const MEASURES: &[&str] = &["percent", "GiB", "KiB", "MiB", "ms", "seconds", "minutes", "hours", "days", "thousand tokens", "port"];

/// The most a stepped count spans; a wider one is typed.
const STEPPED_SPAN: i64 = 50;

/// Whether a count is stepped: a few of something, not a time or a size.
pub(super) fn steps(one: &Setting) -> bool {
    match &one.kind {
        SettingKind::Integer { min, max, unit } => super::placed::tuning_holds(one) && max - min <= STEPPED_SPAN && !unit.as_deref().is_some_and(|unit| MEASURES.contains(&unit)),
        _ => false,
    }
}

/// The area a setting is drawn under: the one that names its key, else History for what Retention keeps and Bridge for
/// the Bridge section, else Other.
fn area_of(one: &Setting) -> Option<&'static Area> {
    AREAS.iter().find(|area| area.keys.contains(&one.key.as_str())).or_else(|| {
        let by = if one.key.starts_with("retention.") {
            "History"
        } else if super::entries::section_id(&one.section) == "bridge" {
            "Bridge"
        } else {
            return None;
        };
        AREAS.iter().find(|area| area.name == by)
    })
}

/// The groups the list fills, each with its settings: those the table names in its order, then the rest as Fleet lists
/// them. A group with nothing in it is not drawn.
fn grouped(list: &SettingsList) -> Vec<Tiled<'_>> {
    let held: Vec<&Setting> = list.settings.iter().filter(|one| super::placed::tuning_holds(one)).collect();
    let mut groups: Vec<Tiled> = AREAS.iter().map(|area| Tiled { name: area.name, glyph: area.glyph, rows: Vec::new() }).collect();
    groups.push(Tiled { name: OTHER.0, glyph: OTHER.1, rows: Vec::new() });
    for area in AREAS {
        let at = groups.iter().position(|group| group.name == area.name).unwrap_or(0);
        groups[at].rows.extend(area.keys.iter().filter_map(|key| held.iter().copied().find(|one| one.key == *key)));
    }
    for one in held.iter().copied().filter(|one| !AREAS.iter().any(|area| area.keys.contains(&one.key.as_str()))) {
        let name = area_of(one).map_or(OTHER.0, |area| area.name);
        if let Some(group) = groups.iter_mut().find(|group| group.name == name) {
            group.rows.push(one);
        }
    }
    groups.retain(|group| !group.rows.is_empty());
    groups
}

/// Whether the list holds anything Tuning draws.
pub fn any(list: &SettingsList) -> bool {
    list.settings.iter().any(super::placed::tuning_holds)
}

/// The settings Tuning draws, for search and the palette.
pub fn held(list: &SettingsList) -> Vec<&Setting> {
    list.settings.iter().filter(|one| super::placed::tuning_holds(one)).collect()
}

/// The stops of the page: Open, then each tile's controls.
pub fn stops(this: &SettingsOverlay, list: &SettingsList, cx: &App) -> Vec<FocusHandle> {
    super::tiles::stops(this, &grouped(list), cx)
}

impl SettingsOverlay {
    /// The page: its band, then each group of tiles, or bones while Fleet has not answered.
    pub(super) fn render_tuning(&self, entry: &Entry, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let groups = self.list.as_ref().map(grouped);
        self.tiles_page(entry, Tiles { ids: "tuning", groups }, look, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ipc::{SettingApplies, SettingValue};

    fn setting(key: &str, section: &str, kind: SettingKind) -> Setting {
        Setting {
            key: key.into(),
            group: "Fleet".into(),
            section: section.into(),
            title: key.into(),
            description: String::new(),
            tip: None,
            kind,
            default: SettingValue::Integer(1),
            value: SettingValue::Integer(1),
            saved: None,
            applies: SettingApplies::Live,
            pending_restart: false,
            overridden_by_env: None,
        }
    }

    fn integer(unit: Option<&str>, max: i64) -> SettingKind {
        SettingKind::Integer { min: 1, max, unit: unit.map(str::to_string) }
    }

    #[test]
    fn a_key_the_table_does_not_name_goes_under_other_and_empty_groups_are_not_drawn() {
        let list = SettingsList {
            path: String::new(),
            refused: None,
            settings: vec![
                setting("limits.autopilotCallsPerPass", "Limits", integer(Some("calls"), 20)),
                setting("timeouts.zebraSeconds", "Timeouts", SettingKind::Seconds { min: 1, max: 9 }),
                setting("retention.zebraDays", "Retention", integer(Some("days"), 90)),
            ],
        };
        let names: Vec<(&str, Vec<&str>)> = grouped(&list).iter().map(|group| (group.name, group.rows.iter().map(|one| one.key.as_str()).collect())).collect();
        assert_eq!(names, [("Autopilot", vec!["limits.autopilotCallsPerPass"]), ("History", vec!["retention.zebraDays"]), ("Other", vec!["timeouts.zebraSeconds"])]);
    }

    #[test]
    fn a_few_of_something_is_stepped_and_a_time_or_a_size_is_typed() {
        let held = |unit: Option<&str>, max| setting("limits.redStreak", "Limits", integer(unit, max));
        assert!(steps(&held(Some("runs"), 20)));
        assert!(!steps(&held(Some("runs"), 200)), "too wide to step");
        assert!(!steps(&held(Some("minutes"), 20)));
        assert!(!steps(&held(Some("GiB"), 20)));
        assert!(!steps(&setting("limits.dronesAtOnce", "Limits", integer(Some("Drones"), 8))), "Limits' own counts are Limits'");
    }
}
