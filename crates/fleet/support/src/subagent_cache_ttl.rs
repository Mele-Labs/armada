//! A hosted Job is started with `tokens.subagentCacheTtl` as it stands at that moment: five minutes
//! where nothing is saved, and what a save changed it to for the Jobs started after the save.
//! `docs/concepts/session/where-the-tokens-went.md`, *Settings that change it*.

use crate::session_host::{eventually, rig_fitted, Rig};
use fleet::test_support::tmp::TempDir;

/// A rig whose settings.json holds `contents`.
pub fn rig_with(contents: &str) -> (Rig, TempDir) {
    let home = TempDir::new();
    let file = crate::settings_json::settings_file_in(&home);
    std::fs::write(&file, contents).unwrap();
    let rig = rig_fitted(move |fittings| {
        fittings.settings =
            fleet::settings::MachineSettings::at(file, crate::settings_json::supplied(), config::settings::Env::none());
    });
    (rig, home)
}

/// A rig whose settings.json holds `contents`, and the first process a Job started on it got.
pub async fn started_with(contents: &str) -> (Rig, fleet::session_host::Start, TempDir) {
    let (rig, home) = rig_with(contents);
    let id = rig.start().await;
    rig.send(&id, "go").await;
    eventually(|| async { !rig.stand_in.starts().is_empty() }).await;
    let start = rig.stand_in.starts().into_iter().next().expect("a process started");
    (rig, start, home)
}
