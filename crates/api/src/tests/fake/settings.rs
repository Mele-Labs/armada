//! The Machine's settings, as the fake answers them: one setting, kept in
//! memory, and an unknown key refused by name. What is checked, written and
//! watched is `fleet::settings`', against a real file.

use ipc::{
    FleetLimits, HomeLayout, Preferences, SaveHomeLayout, SaveLimits, SavePreference, SaveSettings, SettingApplies, SettingKind,
    SettingValue, SettingsList,
};

use super::FakeDaemon;
use std::sync::Arc;

use crate::{Refusal, Settings};

/// The fake's one setting, at what it ships.
pub(crate) fn settings() -> SettingsList {
    SettingsList {
        path: "/machine/settings.json".to_string(),
        refused: None,
        settings: vec![ipc::Setting {
            key: "limits.dronesAtOnce".to_string(),
            group: "Fleet".to_string(),
            section: "Limits".to_string(),
            title: "Drones at once".to_string(),
            description: "How many Jobs have a Drone working at the same time.".to_string(),
            kind: SettingKind::Integer { min: 1, max: 8, unit: Some("Drones".to_string()) },
            default: SettingValue::Integer(2),
            value: SettingValue::Integer(2),
            saved: None,
            applies: SettingApplies::Live,
            pending_restart: false,
            overridden_by_env: None,
            tip: None,
        }],
    }
}

impl Settings for FakeDaemon {
    async fn get_vitals(&self, span: Option<String>) -> Result<ipc::Vitals, Refusal> {
        let span = match span.as_deref() {
            None => ipc::VitalsSpan::Hour,
            Some(said) => ipc::VitalsSpan::named(said).ok_or_else(|| {
                Refusal::Unacceptable(ipc::WireError::raised("fleet.vitals_span", format!("`{said}` is not a span"), crate::tests::shapes::run_id()))
            })?,
        };
        Ok(ipc::Vitals {
            span,
            readings: vec![ipc::VitalsReading { at_ms: 1, ..Default::default() }, ipc::VitalsReading { at_ms: 2, load1: Some(3.5), ..Default::default() }],
            cores: 18,
            memory_gb: None,
            limits: settings().settings,
            gate: ipc::VitalsGate { short: None, while_short: 1 },
            changes: Vec::new(),
        })
    }

    async fn change_limit(&self, _caller: Option<crate::Caller>, _change: ipc::ChangeLimit) -> Result<ipc::LimitChanged, Refusal> {
        Err(Refusal::Unacceptable(ipc::WireError::raised("fleet.not_a_limit", "the fake logs no change".to_string(), crate::tests::shapes::run_id())))
    }

    async fn clean_disk(&self) -> Result<ipc::DiskCleanup, Refusal> {
        Ok(ipc::DiskCleanup { freed_bytes: 0, free_after_bytes: None, dead_files: 0, folders_removed: 0, at: "2026-11-30T00:00:00Z".to_string() })
    }

    async fn get_phone(&self) -> Result<ipc::PhoneGateway, Refusal> {
        Ok(ipc::PhoneGateway { on: false, port: 8443, listening: false, why: None })
    }

    async fn set_phone(&self, set: ipc::SetPhoneGateway) -> Result<ipc::PhoneGateway, Refusal> {
        Ok(ipc::PhoneGateway { on: set.on, port: 8443, listening: set.on, why: None })
    }

    async fn get_mac_setup(&self) -> Result<ipc::MacSetup, Refusal> {
        Ok(ipc::MacSetup { step: ipc::MacSetupStep::Gateway, working: false, login: None, why: None, address: None })
    }

    async fn set_up_mac(&self) -> Result<ipc::MacSetup, Refusal> {
        Ok(ipc::MacSetup { step: ipc::MacSetupStep::Gateway, working: true, login: None, why: None, address: None })
    }

    async fn get_harness_setup(&self) -> Result<ipc::HarnessSetups, Refusal> {
        Ok(ipc::HarnessSetups::default())
    }

    async fn install_harness(self: Arc<Self>, install: ipc::InstallHarness) -> Result<ipc::HarnessSetup, Refusal> {
        Ok(ipc::HarnessSetup { harness: install.harness, installing: true, ..Default::default() })
    }

    async fn sign_in_harness(self: Arc<Self>, sign_in: ipc::SignInHarness) -> Result<ipc::HarnessSetup, Refusal> {
        Ok(ipc::HarnessSetup { harness: sign_in.harness, installed: true, signing_in: true, ..Default::default() })
    }

    async fn get_settings(&self) -> Result<SettingsList, Refusal> {
        Ok(self.settings.lock().expect("not poisoned").clone())
    }

    async fn save_settings(&self, save: SaveSettings) -> Result<SettingsList, Refusal> {
        let mut list = self.settings.lock().expect("not poisoned");
        for (key, value) in save.changes {
            let Some(setting) = list.settings.iter_mut().find(|one| one.key == key) else {
                return Err(Refusal::Unacceptable(ipc::WireError::raised(
                    "fleet.unacceptable_settings",
                    format!("settings.json names `{key}`, which is not a setting Armada has"),
                    crate::tests::shapes::run_id(),
                )));
            };
            setting.value = value.clone().unwrap_or_else(|| setting.default.clone());
            setting.saved = value;
        }
        Ok(list.clone())
    }

    /// Whatever the fake's own saves have left, so a route test can read back
    /// what it saved.
    async fn get_limits(&self) -> Result<FleetLimits, Refusal> {
        Ok(*self.limits.lock().expect("not poisoned"))
    }

    /// Each field the save names replaces the fake's value. What a save does to
    /// admission is `fleet::limits`' and tested there.
    async fn save_limits(&self, save: SaveLimits) -> Result<FleetLimits, Refusal> {
        let mut limits = self.limits.lock().expect("not poisoned");
        if let Some(v) = save.concurrency {
            limits.values.concurrency = v.get();
        }
        if let Some(v) = save.memory_spare_percent {
            limits.values.memory_spare_percent = v.get();
        }
        if let Some(v) = save.disk_floor_gib {
            limits.values.disk_floor_gib = v.get();
        }
        if let Some(v) = save.checks_at_once {
            limits.values.checks_at_once = v.get();
        }
        Ok(*limits)
    }

    /// Whatever the fake's own saves have left, `get_limits`' reason.
    async fn get_preferences(&self) -> Result<Preferences, Refusal> {
        Ok(self.preferences.lock().expect("not poisoned").clone())
    }

    /// The one preference name this fake knows; anything else is the 422 a
    /// route test tells apart from a missing route by its code.
    async fn save_preferences(&self, save: SavePreference) -> Result<Preferences, Refusal> {
        let mut preferences = self.preferences.lock().expect("not poisoned");
        match save.name.as_str() {
            "where_things_are_open" => {
                preferences.where_things_are_open = save.value;
                Ok(preferences.clone())
            }
            other => Err(Refusal::Unacceptable(ipc::WireError::raised(
                "fleet.unknown_preference",
                format!("`{other}` is not a preference this build reads"),
                crate::tests::shapes::run_id(),
            ))),
        }
    }

    async fn get_home_layout(&self) -> Result<HomeLayout, Refusal> {
        Ok(self.home_layout.lock().expect("not poisoned").clone())
    }

    async fn save_home_layout(&self, save: SaveHomeLayout) -> Result<HomeLayout, Refusal> {
        let mut kept = self.home_layout.lock().expect("not poisoned");
        *kept = HomeLayout { layout: save.layout, saved_at: None };
        Ok(kept.clone())
    }
}
