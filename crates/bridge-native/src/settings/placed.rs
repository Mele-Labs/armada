//! Which settings a page places, so Tuning draws the rest. A page places a setting where it names its key; this is
//! the one place those lists meet. A key Fleet promotes to a setting later is on no list, so it is in Tuning with no
//! Bridge edit, and moves to a page of its own where that page adds it to a list here.
//!
//! Only the four sections whose pages draw numbers are open to Tuning: Limits, Timeouts, Retention and Token use.
//! A page that draws a whole section of its own (Features, Plan, Editor, Spacing and the rest), or a value in its own
//! way (a model, a prompt, a list, a word), already shows what a section gains.

use ipc::{Setting, SettingKind};

use super::entries::section_id;

/// The sections whose settings are Tuning's where no page names them.
const OPEN: &[&str] = &["limits", "timeouts", "retention", "token-use"];

/// What the Timeouts, Retention and Token use pages drew before Tuning, which they draw by section: their keys at the
/// time Tuning came, so a key promoted since is Tuning's and these stay where they were.
const FORM_PAGES: &[&str] = &[
    "timeouts.checkSeconds",
    "timeouts.judgeSeconds",
    "timeouts.commandSeconds",
    "timeouts.proposerSeconds",
    "timeouts.askHoldSeconds",
    "timeouts.sessionQuietSeconds",
    "timeouts.mergeNoticeSeconds",
    "timeouts.resourcePollSeconds",
    "timeouts.buildSweepSeconds",
    "timeouts.watchRunSeconds",
    "timeouts.watchEverySeconds",
    "timeouts.watchGiveUpMinutes",
    "timeouts.noticeBatchSeconds",
    "timeouts.turnIntervalMs",
    "timeouts.bridgeReconnectMs",
    "retention.runLogDays",
    "tokens.compactionWindow",
    "tokens.subagentCacheTtl",
    "tokens.summaryShortCache",
    "tokens.summaryThinking",
    "tokens.compactWhileWaiting",
    "tokens.skillsOff",
    "tokens.connectorsOff",
];

/// Whether a page places the key: Limits in its groups, Vitals on its tiles, and the section pages in their lists.
pub fn is_placed(key: &str) -> bool {
    super::limits::GROUPS.iter().any(|group| group.keys.contains(&key))
        || crate::vitals::model::Tile::ALL.iter().any(|tile| tile.keys().contains(&key))
        || FORM_PAGES.contains(&key)
}

/// Whether Tuning draws the setting: a count, a figure or a flag, in a section open to it, that no page places.
pub fn tuning_holds(one: &Setting) -> bool {
    let tunable = matches!(one.kind, SettingKind::Integer { .. } | SettingKind::Seconds { .. } | SettingKind::Boolean);
    tunable && OPEN.contains(&section_id(&one.section).as_str()) && !is_placed(&one.key)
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

    #[test]
    fn a_key_a_page_names_is_placed_and_a_new_one_is_not() {
        assert!(is_placed("limits.dronesAtOnce"), "Limits' groups");
        assert!(is_placed("limits.loadLimit"), "Vitals' tiles");
        assert!(is_placed("timeouts.checkSeconds"), "the Timeouts page");
        assert!(!is_placed("timeouts.turnStuckMinutes"));
    }

    #[test]
    fn tuning_holds_a_new_number_or_flag_in_an_open_section_and_nothing_else() {
        let integer = SettingKind::Integer { min: 1, max: 9, unit: None };
        assert!(tuning_holds(&setting("timeouts.turnStuckMinutes", "Timeouts", integer.clone())));
        assert!(tuning_holds(&setting("tokens.compactFromKtokens", "Token use", integer.clone())));
        assert!(tuning_holds(&setting("limits.redStreak", "Limits", SettingKind::Boolean)));
        assert!(!tuning_holds(&setting("limits.dronesAtOnce", "Limits", integer.clone())), "Limits places it");
        assert!(!tuning_holds(&setting("features.workflows", "Features", SettingKind::Boolean)), "Features draws its own section");
        assert!(!tuning_holds(&setting("timeouts.someWord", "Timeouts", SettingKind::Text)), "a word has a page");
        assert!(!tuning_holds(&setting("limits.something", "Limits", SettingKind::Json)), "a value Bridge owns");
    }
}
