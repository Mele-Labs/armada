//! Stand-in for Classic's `FleetConnection`: what the theme part reads of Fleet, read from settings.json instead.
//!
//! Classic asks Fleet for the `theme` preference and saves it with `POST /preferences/save`, and Fleet keeps it as
//! `bridge.theme` in settings.json. This app holds no connection, so it reads and writes that same key in that same
//! file, through `store`'s own reader and writer; Fleet takes a hand edit to the file as it takes one from Settings.
//! There are no mods here: Fleet is what lists them and checks their sheets.

pub mod agents;

use std::path::{Path, PathBuf};

use config::settings::{Key as _, THEME};
use gpui::{Context, Task};
use store::settings_file::{self, SettingValue, SettingsDocument};

use crate::look::ModSheets;

/// The settings file's name, beside Fleet's store in the support folder.
pub const SETTINGS_FILE: &str = "settings.json";

/// `~/Library/Application Support/Armada`, where Fleet keeps settings.json. `None` without a home.
pub fn support_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join("Library").join("Application Support").join("Armada"))
}

/// What the theme part reads: the theme word, once the file has been read.
#[derive(Default)]
pub struct Held {
    pub theme: Option<String>,
}

impl Held {
    /// The theme mods' sheets, by name. None: no Fleet has checked any.
    pub fn theme_sheets(&self) -> ModSheets {
        ModSheets::new()
    }
}

pub struct FleetConnection {
    held: Held,
    settings: Option<PathBuf>,
    _read: Option<Task<()>>,
}

impl FleetConnection {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self::at(support_dir().map(|dir| dir.join(SETTINGS_FILE)), cx)
    }

    /// Read the theme from the settings file at `settings`, off the main thread.
    pub fn at(settings: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        let read = settings.clone().map(|path| {
            cx.spawn(async move |this, cx| {
                let theme = cx.background_executor().spawn(async move { read_theme(&path) }).await;
                let _ = this.update(cx, |this, cx| {
                    this.held.theme = theme;
                    cx.notify();
                });
            })
        });
        FleetConnection { held: Held::default(), settings, _read: read }
    }

    pub fn held(&self) -> &Held {
        &self.held
    }

    /// The settings file the theme is kept in. `None` without a home folder.
    pub fn settings_file(&self) -> Option<PathBuf> {
        self.settings.clone()
    }

    /// The theme was kept: it is the word in force from now on.
    pub fn saved(&mut self, word: String, cx: &mut Context<Self>) {
        self.held.theme = Some(word);
        cx.notify();
    }
}

/// The theme word settings.json holds, if it holds one.
pub fn read_theme(path: &Path) -> Option<String> {
    match settings_file::read(path) {
        Ok(Some(document)) => match document.get(THEME.name()) {
            Some(SettingValue::Text(word)) => Some(word.clone()),
            _ => None,
        },
        Ok(None) => None,
        Err(why) => {
            crate::log::warn("settings.json was not read", [("why", why.to_string().into())]);
            None
        }
    }
}

/// Put `word` in settings.json as the theme, keeping every other key. A file that is not settings is left alone.
pub fn write_theme(path: &Path, word: &str) -> Result<(), String> {
    let mut document: SettingsDocument = settings_file::read(path).map_err(|why| why.to_string())?.unwrap_or_default();
    document.insert(THEME.name().to_string(), SettingValue::Text(word.to_string()));
    settings_file::write(path, &document).map_err(|why| why.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("armada-mac-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the scratch folder is made");
        dir.join(SETTINGS_FILE)
    }

    #[test]
    fn a_theme_written_is_read_back_and_the_other_keys_stay() {
        let path = scratch("kept");
        let mut first = SettingsDocument::new();
        first.insert("limits.dronesAtOnce".to_string(), SettingValue::Integer(3));
        settings_file::write(&path, &first).expect("the file is written");
        write_theme(&path, "light").expect("the theme is kept");
        assert_eq!(read_theme(&path).as_deref(), Some("light"));
        let after = settings_file::read(&path).expect("the file reads").expect("the file is there");
        assert_eq!(after.get("limits.dronesAtOnce"), Some(&SettingValue::Integer(3)));
    }

    #[test]
    fn no_file_holds_no_theme_and_a_first_pick_makes_the_file() {
        let path = scratch("fresh");
        assert_eq!(read_theme(&path), None);
        write_theme(&path, "catalogue:paper").expect("the theme is kept");
        assert_eq!(read_theme(&path).as_deref(), Some("catalogue:paper"));
    }

    #[test]
    fn a_file_that_is_not_settings_is_not_overwritten() {
        let path = scratch("broken");
        std::fs::write(&path, "not json").expect("the file is written");
        assert!(write_theme(&path, "light").is_err());
        assert_eq!(std::fs::read_to_string(&path).expect("the file reads"), "not json");
    }
}
