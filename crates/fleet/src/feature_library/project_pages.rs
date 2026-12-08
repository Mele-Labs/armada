//! A project's overview and what moved since he looked: Fleet's half. `fleet_feature_library::project_pages` has the readers and the
//! shapes; what stays here is placing the call in a project, filing the Job's writes first, and which repositories are served.

use std::path::PathBuf;

use api::Refusal;
use ipc::{LookedFeature, ProjectOverview, SinceYouLooked};

use super::reading::Loaded;
use crate::daemon::Fleet;

pub use fleet_feature_library::project_pages::*;

impl Fleet {
    /// The library of the project a call is about, and its merges. A Job in several projects reads the first that has a library.
    pub(super) async fn project_library(&self, caller: Option<api::Caller>, project: Option<String>) -> Result<(Loaded, std::collections::BTreeMap<String, Vec<Merge>>), Refusal> {
        self.feature_writes_filed().await;
        let store = self.store().lock().await;
        let projects = self.feature_library().projects_asked(&store, project.as_deref(), &self.projects_held(), || caller.and_then(|caller| self.session_holding(&caller)))?;
        self.feature_library().project_library(&store, &projects)
    }

    /// The repositories of `project` in the order it lists them, `(manifest id, root)`, that are served.
    pub(crate) fn project_served(&self, project: &str) -> Option<Vec<(String, PathBuf)>> {
        let held = self.projects_held();
        let one = held.running().find(|one| one.id().as_str() == project)?;
        let served = self.repositories().served();
        Some(
            one.repositories()
                .into_iter()
                .filter_map(|id| served.iter().find(|repository| repository.manifest().id().as_str() == id.as_str()))
                .map(|repository| (repository.manifest().id().as_str().to_string(), PathBuf::from(repository.root())))
                .collect(),
        )
    }

    /// `get_project_overview`.
    pub(super) async fn project_overview_read(&self, caller: Option<api::Caller>, project: Option<String>) -> Result<ProjectOverview, Refusal> {
        let (loaded, merges) = self.project_library(caller, project).await?;
        let (reads, what_it_is) = match self.project_served(&loaded.project) {
            Some(repositories) => self.feature_library().repositories_read(repositories).await,
            None => (Vec::new(), None),
        };
        self.feature_library().project_overview_read(loaded, merges, reads, what_it_is).await
    }

    /// `get_since_you_looked`.
    pub(super) async fn since_looked_read(&self, caller: Option<api::Caller>, project: Option<String>, since: String) -> Result<SinceYouLooked, Refusal> {
        let since_ms = self.feature_library().since_millis(&since)?;
        let (loaded, merges) = self.project_library(caller, project).await?;
        self.feature_library().since_looked_read(loaded, merges, since_ms).await
    }

    /// What moved in `project`'s library after `since` (from the start where none), for the librarian's paragraph: the page's own list, with a feature
    /// waiting on him counted only where it arrived after `since`. Empty where the project holds no library.
    pub(super) async fn since_facts(&self, project: &str, since: Option<&str>) -> Result<Vec<LookedFeature>, Refusal> {
        let (loaded, merges) = self.project_library(None, Some(project.to_string())).await?;
        Ok(self.feature_library().since_facts(&loaded, &merges, since))
    }
}
