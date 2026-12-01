//! The docs and tickets a Job read, filed under the features it then changed: **a read becomes a link only when a write
//! of the same Job to a file the feature owns comes after it.** Run through the facts a Job's mod tells and the page a
//! feature serves.

use api::{Features, Sessions};
use ipc::{FeaturePage, SessionFact, SessionId, SessionReport};

use crate::agent_starts::{rig, Rig};
use crate::feature_library::{a_project, an_agent_for, seeded, VOTING};
use crate::slot_leases::{lease_record, By};

pub const FILE: &str = "crates/pages/voting/ranks.rs";

/// The Job's mod tells Fleet a read: the call, what it named, and the cut of its result.
pub async fn read(rig: &Rig, id: &SessionId, tool: &str, target: &str, title: &str, gist: &str) {
    told(rig, id, SessionFact::Consulted { tool: tool.into(), target: target.into(), title: title.into(), gist: gist.into() }).await;
}

/// The Job holds slot `slot` of the rig's repository, as the pool's lease record says.
pub fn held(rig: &Rig, id: &SessionId, slot: u32) {
    let root = rig.fleet.repositories().first().expect("served").root().to_string();
    std::fs::create_dir_all(adapter_traits::slot_path(&root, slot)).expect("the slot");
    lease_record(&root, slot, &format!("branch-{slot}"), By::Job(id.as_str()));
}

/// The Job writes a file of the voting feature, from the slot it holds.
pub async fn edit(rig: &Rig, id: &SessionId, slot: u32) {
    let root = rig.fleet.repositories().first().expect("served").root().to_string();
    told(rig, id, SessionFact::Touched { paths: vec![format!("{}/{FILE}", adapter_traits::slot_path(&root, slot))], by: None, act: None }).await;
}

pub async fn told(rig: &Rig, id: &SessionId, fact: SessionFact) {
    let report = SessionReport { harness: adapters::HOSTED_HARNESS.into(), session_id: id.clone(), fact };
    rig.fleet.report_session(report).await.expect("reported");
}

/// A project that holds the voting feature, and a Job on it that holds slot 4.
pub async fn a_job(rig: &Rig) -> (String, SessionId) {
    let project = a_project(rig).await;
    rig.fleet.upsert_features(None, seeded(&project)).await.expect("seeded");
    let id = an_agent_for(rig, &project).await;
    held(rig, &id, 4);
    (project, id)
}

pub async fn page(rig: &Rig, project: &str, slug: &str) -> FeaturePage {
    rig.fleet.get_feature_page(None, Some(project.to_string()), slug.to_string(), None, false).await.expect("the page")
}
