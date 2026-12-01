//! A feature's floor plan: Fleet's half. `fleet_feature_library::floor_plan` reads and lays out the modules; what stays here is which
//! repositories of the project are served and what live Jobs are writing in them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use ipc::FloorPlan;
use store::KeptFeature;

use super::reading::Loaded;
use crate::daemon::Fleet;

pub use fleet_feature_library::floor_plan::*;

impl Fleet {
    /// The floor plan of `feature`, read off the main thread. **With `files` its rooms hold their files**, marked with what
    /// live Jobs wrote; without, git is not asked. `None` where Fleet does not hold the project or none of its repositories
    /// reads.
    pub(super) async fn floor_plan_of(&self, loaded: &Loaded, feature: &KeptFeature, files: bool) -> Option<FloorPlan> {
        let held = self.projects_held();
        let project = held.running().find(|one| one.id().as_str() == loaded.project)?;
        let repositories: Vec<(String, PathBuf)> = self
            .repositories()
            .served()
            .iter()
            .filter(|one| project.holds(one.manifest().id()))
            .map(|one| (one.manifest().id().as_str().to_string(), PathBuf::from(one.root())))
            .collect();
        let mut changing: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (_, manifest, paths) in self.writes().holders().into_iter().filter(|_| files) {
            changing.entry(manifest).or_default().extend(paths);
        }
        self.feature_library().floor_plan_of(loaded, feature, files, repositories, changing).await
    }
}
