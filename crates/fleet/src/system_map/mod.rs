//! A project's system map, as Fleet serves it. The map itself is `fleet_system_map`'s; here is what reaches the rest of
//! Fleet: the project's repositories as served, the librarian's running state, and what `answers` reads of tracking and
//! the Jobs' writes. `docs/practices/protocol/projects.md`, *The system map*.

internal! {
mod answers;
}

use std::path::PathBuf;
use std::sync::Arc;

use api::Refusal;
use fleet_system_map::model::Mapped;
use fleet_system_map::repo::KitServer;
use fleet_system_map::Member;
use ipc::{AnswerSystemAddition, SystemFolder, SystemMap, WireError};

use crate::daemon::Fleet;

#[cfg(any(test, feature = "test-support"))]
pub use fleet_system_map::{read_for_test, read_in_for_test, read_lit_for_test, read_several_for_test};

const RUNNING: &str = "fleet.system_librarian_running";

impl Fleet {
    /// The repositories of `project` Fleet serves, each with the folders the project picked in it and the servers its
    /// Manifest declares. A repository listed whole anywhere in the project is read whole.
    pub async fn system_members(&self, project: &str) -> Result<Vec<Member>, Refusal> {
        let held = self.project_held(project).await?;
        let mut members = Vec::new();
        for id in held.repositories() {
            let Some(served) = self.repositories().serving(id.as_str()) else { continue };
            let picked: Vec<Option<&core_model::Folder>> = held.members().iter().filter(|member| member.repository() == id).map(core_model::Member::folder_of).collect();
            let mut folders: Vec<String> = if picked.contains(&None) { Vec::new() } else { picked.into_iter().flatten().map(|folder| folder.as_str().to_string()).collect() };
            folders.sort();
            folders.dedup();
            let manifest = served.manifest();
            let kit = manifest
                .server_names()
                .into_iter()
                .filter_map(|name| {
                    let server = manifest.server(&name)?;
                    Some(KitServer { serve: server.serve().to_string(), dir: server.dir().map(str::to_string), links: server.links().iter().map(|link| link.url().to_string()).collect(), name })
                })
                .collect();
            members.push(Member { manifest: id.as_str().to_string(), root: PathBuf::from(served.root()), folders, kit });
        }
        Ok(members)
    }

    /// The repositories of `project` mapped, off the main thread.
    async fn system_mapped(&self, project: &str) -> Result<Vec<Arc<Mapped>>, Refusal> {
        let members = self.system_members(project).await?;
        self.system_maps().read_maps(members).await
    }

    /// `get_system_map`.
    pub async fn system_map_read(&self, project: String, part: Option<String>, feature: Option<String>, lit: Option<String>) -> Result<SystemMap, Refusal> {
        let maps = self.system_mapped(&project).await?;
        self.system_maps().map_read(project, &maps, part, feature, lit).await
    }

    /// `map_system_with_librarian`.
    pub async fn system_librarian_pressed(&self, project: String) -> Result<SystemMap, Refusal> {
        if self.feature_library().running().now(&project).is_some() {
            return Err(Refusal::IllegalMove(WireError::raised(RUNNING, "the project's librarian is running; its map is added to when it ends", self.run_id())));
        }
        let maps = self.system_mapped(&project).await?;
        self.system_maps().librarian_pass(&project, &maps).await?;
        self.system_map_read(project, None, None, None).await
    }

    /// `answer_system_addition`.
    pub async fn system_addition_answered(&self, project: String, answer: AnswerSystemAddition) -> Result<SystemMap, Refusal> {
        self.project_held(&project).await?;
        self.system_maps().addition_answered(&project, &answer).await?;
        self.system_map_read(project, None, None, None).await
    }

    /// `list_system_folder`.
    pub async fn system_folder_read(&self, project: String, path: String) -> Result<SystemFolder, Refusal> {
        let members = self.system_members(&project).await?;
        self.system_maps().folder_read(project, path, members).await
    }
}
