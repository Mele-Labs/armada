//! Starting a library from what the repositories hold: Fleet's half. `fleet_feature_library::starting` reads the modules and the docs
//! and keeps the drafts; what stays here is which repositories of a project are served, which only Fleet knows.

use std::path::PathBuf;

use api::Refusal;
use ipc::{DraftModules, LibraryStart, ModulesDrafted};

use crate::daemon::Fleet;

pub use fleet_feature_library::starting::*;

impl Fleet {
    /// The served repositories of `project`, refused where Fleet holds no such project or serves none of them.
    fn start_repositories(&self, project: &str) -> Result<Vec<(String, PathBuf)>, Refusal> {
        let Some(repositories) = self.served_members(project) else {
            return Err(self.hosted_refusal(super::seeding::PROJECT, &format!("no project is named `{project}`")));
        };
        if repositories.is_empty() {
            return Err(self.hosted_refusal(NO_REPOSITORY, &format!("No repository of project `{project}` is served here, so there are no files to read.")));
        }
        Ok(repositories)
    }

    /// `get_library_start`.
    pub(super) async fn library_start_read(&self, caller: Option<api::Caller>, project: Option<String>) -> Result<LibraryStart, Refusal> {
        let project = {
            let store = self.store().lock().await;
            self.feature_library().projects_asked(&store, project.as_deref(), &self.projects_held(), || caller.and_then(|caller| self.session_holding(&caller)))?.remove(0)
        };
        let repositories = self.start_repositories(&project)?;
        self.feature_library().library_start_read(project, repositories).await
    }

    /// `draft_module_features`. **Nothing is kept on a refusal**, and a slug the library holds is passed over.
    pub(super) async fn modules_drafted(&self, caller: Option<api::Caller>, draft: DraftModules) -> Result<ModulesDrafted, Refusal> {
        self.owner_or_operator_called(caller)?;
        let project = draft.project.trim().to_string();
        let repositories = self.start_repositories(&project)?;
        self.feature_library().modules_drafted(project, repositories).await
    }
}
