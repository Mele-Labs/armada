//! A repository whose tracker Fleet writes to: `claim_issue` claims there as sync, claim, sync,
//! read back, two Fleets on one remote; and a look syncs a copy once something wrote to it, after
//! which the issue list is read again. A fake backlog stands in for `bd`.

use std::sync::Arc;

use adapter_traits::{Backlog, Tracker};
use api::{Issues, Sessions};
use ipc::{ClaimIssue, ManifestId, SessionId};
use testkit::{FakeBeads, FakeBeadsRemote, FakeTrackers};

use crate::session_host::{rig_fitted, Rig};

pub const BEADS: &str = "version: 1\nid: 01FIXTUREMANIFEST\ntracker:\n  provider: beads\n";

/// A Fleet named `name` whose repository's tracker is `copy`.
pub async fn machine(name: &str, copy: &Arc<FakeBeads>) -> Rig {
    machine_reading(name, copy, BEADS).await
}

/// [`machine`] with a Manifest of the test's own.
pub async fn machine_reading(name: &str, copy: &Arc<FakeBeads>, manifest: &'static str) -> Rig {
    let planted = Arc::clone(copy);
    let rig = rig_fitted(move |fittings| {
        fittings.trackers = Arc::new(FakeTrackers::empty().beads_named("beads", planted));
        fittings.starting().manifest = config::Manifest::parse(std::path::Path::new("armada.yml"), manifest).expect("loads");
    });
    let changes = [("machine.name".to_string(), Some(ipc::SettingValue::Text(name.to_string())))].into_iter().collect();
    api::Settings::save_settings(&*rig.fleet, ipc::SaveSettings { changes }).await.expect("saved");
    rig
}

pub fn manifest(rig: &Rig) -> ManifestId {
    ManifestId::carried(rig.fleet.repositories().first().expect("served").manifest().id().as_str())
}

pub async fn claims(rig: &Rig, id: &SessionId, issue: &str) -> Result<ipc::IssueClaimed, api::Refusal> {
    rig.fleet
        .claim_issue(None, ClaimIssue { issue: issue.into(), session_id: Some(id.clone()), pull_requests: Vec::new() })
        .await
}

pub fn actor(name: &str, id: &SessionId) -> String {
    format!("{name}/{}", id.as_str().chars().take(8).collect::<String>())
}
