//! The parts of Armada he switched off in Settings: quizzes, the Job story, the feature catalog, and the Fleet notices
//! no Job is sent. Set from the settings as they arrive, as `dials::set` is, and on until Fleet has said otherwise.

use std::cell::RefCell;

use ipc::{SettingValue, SettingsList};

pub const QUIZZES: &str = "features.quizzes";
pub const JOB_STORY: &str = "features.jobStory";
pub const FEATURE_CATALOG: &str = "features.featureCatalog";
pub const NOTICES_OFF: &str = "features.noticesOff";

/// Each switch, its name as Settings › Features says it, and the registry glyph of what it draws.
pub const FEATURES: [(&str, &str, &str); 3] = [(QUIZZES, "Quizzes", "list-checks"), (JOB_STORY, "Job story", "book-open"), (FEATURE_CATALOG, "Feature catalog", "layout-dashboard")];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Held {
    /// The switches that are off, by key.
    off: Vec<String>,
    /// The notice words held back from every Job.
    notices: Vec<String>,
}

thread_local! {
    static HELD: RefCell<Held> = RefCell::new(Held::default());
}

fn value<'a>(list: &'a SettingsList, key: &str) -> Option<&'a SettingValue> {
    list.settings.iter().find(|one| one.key == key).map(|one| &one.value)
}

/// The words a list of text holds; anything else holds none.
fn words(value: Option<&SettingValue>) -> Vec<String> {
    match value {
        Some(SettingValue::List(items)) => items
            .iter()
            .filter_map(|one| match one {
                SettingValue::Text(word) => Some(word.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Take every switch from the list, as Fleet sent it. A switch is off only where the list says false.
pub fn set(list: &SettingsList) {
    set_features(list);
    let notices = words(value(list, NOTICES_OFF));
    HELD.with(|held| held.borrow_mut().notices = notices);
}

/// Take the three feature switches alone: Settings' own list in a walk, which never holds a notice switched off
/// from a Job's menu.
pub fn set_features(list: &SettingsList) {
    let off = FEATURES.iter().filter(|(key, _, _)| value(list, key) == Some(&SettingValue::Bool(false))).map(|(key, _, _)| key.to_string()).collect();
    HELD.with(|held| held.borrow_mut().off = off);
}

/// Whether a feature switch is on.
pub fn on(key: &str) -> bool {
    HELD.with(|held| !held.borrow().off.iter().any(|one| one == key))
}

pub fn quizzes() -> bool {
    on(QUIZZES)
}

pub fn job_story() -> bool {
    on(JOB_STORY)
}

pub fn feature_catalog() -> bool {
    on(FEATURE_CATALOG)
}

/// The notice words no Job is sent, in the order he switched them off.
pub fn notices_off() -> Vec<String> {
    HELD.with(|held| held.borrow().notices.clone())
}

/// A switch held as if Fleet had said it, for a test.
#[cfg(test)]
pub fn hold_feature(key: &str, on: bool) {
    HELD.with(|held| {
        let mut held = held.borrow_mut();
        held.off.retain(|one| one != key);
        if !on {
            held.off.push(key.to_string());
        }
    });
}

/// The notice words, before Fleet has answered.
pub fn hold_notices(words: Vec<String>) {
    HELD.with(|held| held.borrow_mut().notices = words);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ipc::{Setting, SettingApplies, SettingKind};

    fn setting(key: &str, kind: SettingKind, value: SettingValue) -> Setting {
        Setting {
            key: key.into(),
            group: "Features".into(),
            section: "Features".into(),
            title: key.into(),
            description: String::new(),
            tip: None,
            kind,
            default: SettingValue::Bool(true),
            value,
            saved: None,
            applies: SettingApplies::Live,
            pending_restart: false,
            overridden_by_env: None,
        }
    }

    fn list(settings: Vec<Setting>) -> SettingsList {
        SettingsList { path: String::new(), refused: None, settings }
    }

    #[test]
    fn a_switch_is_off_only_where_the_list_says_false() {
        set(&list(Vec::new()));
        assert!(quizzes() && job_story() && feature_catalog(), "on before Fleet has said");
        set(&list(vec![
            setting(QUIZZES, SettingKind::Boolean, SettingValue::Bool(false)),
            setting(JOB_STORY, SettingKind::Boolean, SettingValue::Text("no".into())),
            setting(NOTICES_OFF, SettingKind::Json, SettingValue::List(vec![SettingValue::Text("pr_merged".into()), SettingValue::Integer(3)])),
        ]));
        assert!(!quizzes());
        assert!(job_story(), "another kind of value leaves it on");
        assert!(feature_catalog());
        assert_eq!(notices_off(), ["pr_merged"], "only words are read");
    }

    #[test]
    fn a_held_switch_goes_at_once_and_the_features_alone_leave_the_notices() {
        set(&list(Vec::new()));
        hold_feature(FEATURE_CATALOG, false);
        assert!(!feature_catalog());
        hold_feature(FEATURE_CATALOG, true);
        assert!(feature_catalog());
        hold_notices(vec!["pr_queued".into()]);
        set_features(&list(vec![setting(QUIZZES, SettingKind::Boolean, SettingValue::Bool(false))]));
        assert!(!quizzes());
        assert_eq!(notices_off(), ["pr_queued"], "Settings' own list in a walk keeps what a Job's menu switched off");
    }
}
