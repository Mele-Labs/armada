//! The mods Fleet lists, as a mod's panel and Settings' mod rows read them.

use gpui::{App, Entity};
use ipc::ModSummary;

use crate::fleet::FleetConnection;

/// Every mod Fleet lists. With no Fleet, the walk's mods.
pub(crate) fn list_of(fleet: Option<&Entity<FleetConnection>>, cx: &App) -> Vec<ModSummary> {
    match fleet {
        Some(fleet) => fleet.read(cx).held().mods.clone().unwrap_or_default(),
        None => crate::data_source::get().mods(),
    }
}

/// Whether Fleet lists a mod by that name, so a host never opens a panel on nothing.
pub(crate) fn listed(name: &str, fleet: Option<&Entity<FleetConnection>>, cx: &App) -> bool {
    list_of(fleet, cx).iter().any(|one| one.name == name)
}
