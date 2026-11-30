//! rust-analyzer for a Job's slot, without a compile on save. The official plugin runs
//! `cargo check --workspace` at start and on every save the agent makes; `checkOnSave: false` in
//! the initialize request stops both, which a `rust-analyzer.toml` does not (it leaves the start-up one).

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::de::IgnoredAny;
use serde::Deserialize;

/// The plugin the person enabled, which a Job's process turns off in favour of the quiet one.
pub const OFFICIAL: &str = "rust-analyzer-lsp@claude-plugins-official";

const FOLDER: &str = "rust-analyzer-quiet";
const MANIFEST_PATH: &str = ".claude-plugin/plugin.json";
const MANIFEST: &str = r#"{"name":"rust-analyzer-quiet","version":"1.0.0","description":"rust-analyzer for a Job's slot, without a compile on save","lspServers":{"rust-analyzer":{"command":"rust-analyzer","extensionToLanguage":{".rs":"rust"},"initializationOptions":{"checkOnSave":false}}}}"#;

/// A value in `enabledPlugins` is a boolean, or in newer CLIs something else that is not an "on".
#[derive(Deserialize)]
#[serde(untagged)]
enum Switch {
    Flag(bool),
    Other(IgnoredAny),
}

#[derive(Deserialize)]
struct UserSettings {
    #[serde(rename = "enabledPlugins", default)]
    enabled_plugins: BTreeMap<String, Switch>,
}

/// Whether the person's own settings text has the official plugin on.
pub fn official_enabled_in(settings: &[u8]) -> bool {
    ipc::decode::<UserSettings>("the person's settings", settings)
        .is_ok_and(|read| matches!(read.enabled_plugins.get(OFFICIAL), Some(Switch::Flag(true))))
}

/// Whether `~/.claude/settings.json` under `home` has the official plugin on. A file that is
/// missing or unreadable is not.
pub fn official_enabled(home: &str) -> bool {
    std::fs::read(Path::new(home).join(".claude/settings.json")).is_ok_and(|bytes| official_enabled_in(&bytes))
}

/// The quiet plugin's folder under `support`, written if it is not already as it should be.
pub fn written_in(support: &Path) -> io::Result<PathBuf> {
    let folder = support.join(FOLDER);
    let manifest = folder.join(MANIFEST_PATH);
    if std::fs::read_to_string(&manifest).is_ok_and(|held| held == MANIFEST) {
        return Ok(folder);
    }
    std::fs::create_dir_all(folder.join(".claude-plugin"))?;
    std::fs::write(&manifest, MANIFEST)?;
    Ok(folder)
}
