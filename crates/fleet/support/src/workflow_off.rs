//! The claim, written before the code: **one workflow can be switched off, for the machine or for one
//! repository, beside the switch for all of them. An off workflow is not offered to the proposer or
//! to Autopilot's picker, cannot be given to a Job, and a Job already on it runs as it does with the
//! main switch off; switching it back on picks the rail up where the facts put it.**
//! `crates/config/settings.toml`, *Workflows switched off*.
//!
//! Beside `session_rail`, which sits near the line count the gate reports, and whose tests of the
//! main switch these follow. What a held Job takes as its default is in `start_card`.

use std::collections::BTreeMap;
use std::sync::Arc;

use api::{Autopilots, HostedSessions, Refusal, Sessions};
use ipc::{
    AutopilotSettings, BeginSession, DeliveryChoice, SaveSettings, SessionFact, SessionReport, SetSessionWorkflow,
    SettingValue, SettingsList,
};
use testkit::{FakeBeads, FakeBeadsRemote, FakeJudge, FakeTrackers};

use crate::session_host::{eventually, rig_fitted, Rig};
use crate::session_rail::{approved_plan, edit, on_the_rail, record, told, workflow, REQUEST};

/// The `workflows.off` setting as Bridge saves it: the machine's list, and one list per repository.
pub fn off(machine: &[&str], repositories: &[(&str, &[&str])]) -> SaveSettings {
    let list = |names: &[&str]| SettingValue::List(names.iter().map(|one| SettingValue::Text((*one).into())).collect());
    let value = SettingValue::Map(BTreeMap::from([
        ("machine".to_string(), list(machine)),
        ("repositories".to_string(), SettingValue::Map(repositories.iter().map(|(manifest, names)| (manifest.to_string(), list(names))).collect())),
    ]));
    SaveSettings { changes: BTreeMap::from([("workflows.off".to_string(), Some(value))]) }
}

/// What `workflows.off` held, taken back out.
pub fn back_on() -> SaveSettings {
    SaveSettings { changes: BTreeMap::from([("workflows.off".to_string(), None)]) }
}

/// The main switch, `features.workflows`.
pub fn main_switch(on: bool) -> SaveSettings {
    SaveSettings { changes: BTreeMap::from([("features.workflows".to_string(), Some(SettingValue::Bool(on)))]) }
}

pub async fn saved(rig: &Rig, save: SaveSettings) -> SettingsList {
    api::Settings::save_settings(rig.fleet.as_ref(), save).await.expect("saved")
}

/// The repository the rig serves.
pub fn here(rig: &Rig) -> String {
    rig.manifest.as_str().to_string()
}

pub fn two_workflows(fittings: &mut fleet::daemon::Fittings) {
    fittings.starting().workflows =
        ["bug", "feature"].into_iter().map(crate::daemon::workflow_named).map(|one| (one.id().clone(), one)).collect();
}
