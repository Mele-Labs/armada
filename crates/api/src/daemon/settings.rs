//! The Machine's settings: settings.json read and saved, and the older limits
//! and preferences that are four and five of its keys. Its own surface, for
//! [`Mods`](super::Mods)' reason: whole on its own, and a handler taking only
//! this cannot reach for a Job. `docs/concepts/machine.md`, *settings.json*.

use std::future::Future;
use std::sync::Arc;

use ipc::{
    FleetLimits, HomeLayout, MacSetup, PhoneGateway, Preferences, SaveHomeLayout, SaveLimits, SavePreference, SaveSettings, SetPhoneGateway,
    SettingsList,
};

use crate::daemon::Refusal;

#[api_twin::twin]
pub trait Settings: Send + Sync + 'static {
    /// `get_settings` — every setting: its kind, default, what the file holds
    /// and what is in force, and the last hand edit refused, if one stands.
    fn get_settings(&self) -> impl Future<Output = Result<SettingsList, Refusal>> + Send;

    /// `save_settings` — change keys, `null` removing one. Checked whole
    /// against the file it would write: [`Refusal::Unacceptable`] names the
    /// key and nothing is written.
    fn save_settings(
        &self,
        save: SaveSettings,
    ) -> impl Future<Output = Result<SettingsList, Refusal>> + Send;

    /// `get_limits` — the four limits in force, and what ships. **What
    /// `get_capacity` is measured against.** The only `Refusal` is a fault.
    fn get_limits(&self) -> impl Future<Output = Result<FleetLimits, Refusal>> + Send;

    /// `save_limits` — any of the four, an omitted one keeping its value.
    /// Nothing out of range reaches this: `ipc::SaveLimits` cannot hold one.
    fn save_limits(&self, save: SaveLimits) -> impl Future<Output = Result<FleetLimits, Refusal>> + Send;

    /// `get_vitals` — the machine's readings over `span` (`15m`, `1h`, `6h` or `24h`, `1h` where absent), the limits the
    /// Vitals page draws, the gate and the change log. [`Refusal::Unacceptable`] for any other span.
    fn get_vitals(&self, span: Option<String>) -> impl Future<Output = Result<ipc::Vitals, Refusal>> + Send;

    /// `change_limit` — one limit the Vitals page draws, or an undo of a logged change, written as `save_settings`
    /// writes and logged with who called: `caller` is the door's connection, `None` for a call through no door.
    fn change_limit(
        &self,
        caller: Option<crate::Caller>,
        change: ipc::ChangeLimit,
    ) -> impl Future<Output = Result<ipc::LimitChanged, Refusal>> + Send;

    /// `clean_disk` — the Vitals page's Cleanup: dead object files removed from every served repository's build
    /// folders, then build output dropped in the order of a pass under pressure down to the reclaim floor plus its
    /// margin, **whether or not free space is under the floor**. The only `Refusal` is a fault.
    fn clean_disk(&self) -> impl Future<Output = Result<ipc::DiskCleanup, Refusal>> + Send;

    /// `get_preferences` — every Bridge preference in force. The only
    /// `Refusal` is a fault.
    fn get_preferences(&self) -> impl Future<Output = Result<Preferences, Refusal>> + Send;

    /// `save_preferences` — one preference by name. [`Refusal::Unacceptable`]
    /// for a name outside the closed set, or a value it will not take.
    fn save_preferences(
        &self,
        save: SavePreference,
    ) -> impl Future<Output = Result<Preferences, Refusal>> + Send;

    /// A `save_preferences` was answered: `before` and `now` are every preference either side of it. **Takes
    /// the `Arc`** because a change to how he works with Jobs is told to the Jobs running, which starts
    /// turns on tasks of their own. Nothing to do by default.
    fn preferences_saved(
        self: Arc<Self>,
        _before: Preferences,
        _now: Preferences,
    ) -> impl Future<Output = ()> + Send {
        async {}
    }

    /// `get_home_layout` — the Cockpit home's layout he keeps, **none where he saved none**.
    fn get_home_layout(&self) -> impl Future<Output = Result<HomeLayout, Refusal>> + Send;

    /// `save_home_layout` — the layout kept whole, or forgotten where absent. [`Refusal::Unacceptable`] for a
    /// block with a blank kind or view, and nothing is written.
    fn save_home_layout(&self, save: SaveHomeLayout) -> impl Future<Output = Result<HomeLayout, Refusal>> + Send;

    /// `get_phone` — whether this Mac serves the phone app, and whether it is listening.
    fn get_phone(&self) -> impl Future<Output = Result<PhoneGateway, Refusal>> + Send;

    /// `set_phone` — opt this Mac in or out, and start or stop the Gateway now. Answers what
    /// `get_phone` would after. A Gateway that cannot start is `listening: false` with `why`,
    /// not a refusal: the opt-in is kept and tried again at the next start.
    fn set_phone(
        &self,
        set: SetPhoneGateway,
    ) -> impl Future<Output = Result<PhoneGateway, Refusal>> + Send;

    /// `get_mac_setup` — how far this Mac's one-press setup for his other Macs has come.
    fn get_mac_setup(&self) -> impl Future<Output = Result<MacSetup, Refusal>> + Send;

    /// `set_up_mac` — run that setup from where it stands: Gateway on, then the Cloudflare tunnel in
    /// the background. Answers what `get_mac_setup` would after. A stuck step is `why`, not a refusal.
    fn set_up_mac(&self) -> impl Future<Output = Result<MacSetup, Refusal>> + Send;

    /// `get_harness_setup` — every harness Fleet installs and signs in, and where each stands.
    fn get_harness_setup(&self) -> impl Future<Output = Result<ipc::HarnessSetups, Refusal>> + Send;

    /// `install_harness` — the first installer this Mac has, run in the background. Answers the
    /// harness's row as it left it. [`Refusal::Unacceptable`] for a harness Fleet does not install,
    /// or a Mac with no installer.
    fn install_harness(
        self: Arc<Self>,
        install: ipc::InstallHarness,
    ) -> impl Future<Output = Result<ipc::HarnessSetup, Refusal>> + Send;

    /// `sign_in_harness` — the account in the browser, or a proxy with its key, in the background.
    /// Answers the row as it left it. [`Refusal::Unacceptable`] for a harness Fleet does not sign
    /// in, one not installed, or a proxy that is not a URL and a key.
    fn sign_in_harness(
        self: Arc<Self>,
        sign_in: ipc::SignInHarness,
    ) -> impl Future<Output = Result<ipc::HarnessSetup, Refusal>> + Send;
}
