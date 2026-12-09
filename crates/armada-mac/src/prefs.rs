//! The app's own settings: `settings.toml` beside `Cargo.toml`, compiled in, with the person's
//! [`OVERRIDES_FILE`] laid over it key for key at start. Fleet's settings stay in settings.json.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

use serde::Deserialize;

/// The person's own settings, in the support folder.
pub const OVERRIDES_FILE: &str = "app-settings.toml";

const DEFAULTS: &str = include_str!("../settings.toml");

static PREFS: OnceLock<Prefs> = OnceLock::new();

#[derive(Clone, Debug, Deserialize)]
pub struct Prefs {
    pub language: LanguagePrefs,
    pub theme: ThemePrefs,
    pub agents: AgentPrefs,
    pub keys: Keys,
    pub recovery: Recovery,
    pub history: History,
    pub customise: CustomisePrefs,
    pub density: Density,
    pub button_row: ButtonRowPrefs,
    pub pick: PickPrefs,
    pub colour: ColourPrefs,
    pub ask: AskPrefs,
    pub ready: ReadyPrefs,
    pub feed: FeedPrefs,
    pub fields: FieldPrefs,
    /// The type roles by name: `body`, `heading`, `code`, `label`.
    #[serde(rename = "type")]
    pub roles: BTreeMap<String, Role>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct LanguagePrefs {
    pub locale: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ThemePrefs {
    pub rows_shown: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct AgentPrefs {
    pub account_harness: String,
    pub request_timeout_seconds: u64,
    pub status_refresh_seconds: u64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Keys {
    pub customise: String,
    pub undo: String,
    pub next_layout: String,
    pub export: String,
    pub quit: String,
    pub close: String,
    pub more: String,
    pub menu_up: String,
    pub menu_down: String,
    pub menu_pick: String,
    pub pick: String,
    pub rename: String,
    pub colour: String,
    pub hide: String,
    pub fields: String,
    pub ask: String,
    pub done: String,
    pub send: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Recovery {
    pub launch_key: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct History {
    pub keep: usize,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CustomisePrefs {
    pub min_contrast: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Density {
    pub scales: Vec<String>,
}

/// How a button on a row with a More menu looks under the pointer and while carried.
#[derive(Clone, Debug, Deserialize)]
pub struct ButtonRowPrefs {
    pub hover_opacity: f32,
    pub lifted_opacity: f32,
    pub left_opacity: f32,
}

/// How a part is picked to change, and how the pick is drawn.
#[derive(Clone, Debug, Deserialize)]
pub struct PickPrefs {
    pub hold_ms: u64,
    pub still_px: f32,
    pub ring_width: f32,
    pub ring_offset: f32,
    pub hold_ring: f32,
    pub gap: f32,
    pub hidden_opacity: f32,
    pub ring_after_ms: u64,
}

/// The Colour popover's sizes and the theme colours it offers.
#[derive(Clone, Debug, Deserialize)]
pub struct ColourPrefs {
    pub swatch: f32,
    pub sv_width: f32,
    pub sv_height: f32,
    pub hue_height: f32,
    pub knob: f32,
    pub roles: Vec<ColourRole>,
}

/// One row of the popover: a role's name, its word under `colour.role.<name>`, and its tokens by name.
#[derive(Clone, Debug, Deserialize)]
pub struct ColourRole {
    pub name: String,
    pub tokens: Vec<String>,
}

/// How a note asking for a change is sent to Fleet.
#[derive(Clone, Debug, Deserialize)]
pub struct AskPrefs {
    pub connect_ms: u64,
    pub answer_ms: u64,
    pub sent_ms: u64,
    pub features: Vec<String>,
}

/// How strongly the Ready to try card's state colour tints its parts, as Classic draws them.
#[derive(Clone, Debug, Deserialize)]
pub struct ReadyPrefs {
    pub band_tint: f32,
    pub band_edge: f32,
    pub chip_tint: f32,
    /// The card's corner, as a share of the large radius.
    pub corner_scale: f32,
}

/// How fast the playground's fake live data is pushed.
#[derive(Clone, Debug, Deserialize)]
pub struct FeedPrefs {
    pub every_ms: u64,
    pub burst_after: u64,
    pub burst: u32,
    pub burst_ms: u64,
    pub per_step: u64,
}

/// What a block's field panel offers.
#[derive(Clone, Debug, Deserialize)]
pub struct FieldPrefs {
    /// The colours a colour field takes, by token name.
    pub hues: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Role {
    pub font: String,
    pub size: String,
}

/// Lay the person's file over the defaults, once, before the window opens. A file that is not there is no
/// change; one that does not read, or would make the settings unreadable, is logged and left out whole.
pub fn load(overrides: Option<&Path>) {
    let mut table: toml::Table = DEFAULTS.parse().expect("settings.toml is TOML");
    if let Some(path) = overrides {
        match std::fs::read_to_string(path) {
            Ok(text) => match text.parse::<toml::Table>() {
                Ok(own) => {
                    let mut laid = table.clone();
                    merge(&mut laid, own);
                    match toml::Value::Table(laid.clone()).try_into::<Prefs>() {
                        Ok(_) => table = laid,
                        Err(why) => crate::log::warn("the app settings file was left out", [("why", why.to_string().into())]),
                    }
                }
                Err(why) => crate::log::warn("the app settings file was not read", [("why", why.to_string().into())]),
            },
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => {}
            Err(why) => crate::log::warn("the app settings file was not read", [("why", why.to_string().into())]),
        }
    }
    let prefs = toml::Value::Table(table).try_into::<Prefs>().expect("settings.toml is the shape Prefs reads");
    let _ = PREFS.set(prefs);
}

/// The settings in force: the defaults where nothing was loaded.
pub fn get() -> &'static Prefs {
    PREFS.get_or_init(|| toml::from_str(DEFAULTS).expect("settings.toml is the shape Prefs reads"))
}

/// `over` laid on `base`: a table goes in key by key, anything else replaces what was there.
fn merge(base: &mut toml::Table, over: toml::Table) {
    for (key, value) in over {
        match (base.get_mut(&key), value) {
            (Some(toml::Value::Table(inner)), toml::Value::Table(own)) => merge(inner, own),
            (_, value) => {
                base.insert(key, value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_read_and_a_setting_laid_over_keeps_the_rest() {
        let prefs: Prefs = toml::from_str(DEFAULTS).expect("settings.toml reads");
        assert_eq!(prefs.history.keep, 50);
        assert!(["body", "heading", "code", "label"].iter().all(|role| prefs.roles.contains_key(*role)));
        let mut table: toml::Table = DEFAULTS.parse().expect("settings.toml is TOML");
        merge(&mut table, "[history]\nkeep = 10\n".parse().expect("TOML"));
        let laid: Prefs = toml::Value::Table(table).try_into().expect("still settings");
        assert_eq!(laid.history.keep, 10);
        assert_eq!(laid.keys.undo, prefs.keys.undo);
        assert!(prefs.pick.hold_ms > 0);
    }
}
