//! Whose code a feature is. **A project's features are code in the repositories it holds**, so Fleet refuses to keep a
//! feature whose paths are only in a repository the project does not hold, through `upsert_features` and through a seed
//! alike. `docs/concepts/feature-catalog.md`, *Whose features they are*.
//!
//! A feature carries no repository unless the call names one, so its repository is read from its paths: the repository
//! on this Mac whose checkout holds one of them. A path no checkout holds yet decides nothing, and nor does a project
//! with a repository this Mac does not have, since its checkout cannot be looked in.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use api::Refusal;
use ipc::UpsertFeatures;

use super::seeding::path_of;
use crate::daemon::Fleet;

pub const NOT_A_MEMBER: &str = "fleet.feature_not_a_member";

/// A repository on this Mac, Manifest or none: its id and its checkout.
#[derive(Clone, Debug)]
pub struct Holder {
    pub manifest: String,
    pub root: PathBuf,
}

/// A project he sees, as the catalog's checks need it.
#[derive(Clone, Debug)]
pub struct Listed {
    pub id: String,
    pub name: String,
    pub members: BTreeSet<String>,
}

/// The paths a feature names, its prefixes and its entry points' files, as they can be looked for under a checkout. One
/// that could reach outside a checkout is left out.
pub fn looked_for(paths: &[String], entry_points: &[String]) -> Vec<String> {
    paths
        .iter()
        .map(String::as_str)
        .chain(entry_points.iter().map(|one| path_of(one)))
        .filter(|one| !one.is_empty() && *one != "." && Path::new(one).is_relative() && !one.split('/').any(|part| part == ".."))
        .map(str::to_string)
        .collect()
}

/// Whether every repository of `members` has a checkout on this Mac, so where a path is can be told.
pub fn all_here(members: &BTreeSet<String>, holders: &[Holder]) -> bool {
    members.iter().all(|member| holders.iter().any(|one| &one.manifest == member))
}

/// The repository a feature's code is in, where that is none of `members`. `None` where a member holds any of its
/// paths, where no repository here holds one, or where a member has no checkout here.
pub fn held_elsewhere(paths: &[String], members: &BTreeSet<String>, holders: &[Holder]) -> Option<String> {
    if paths.is_empty() || !all_here(members, holders) {
        return None;
    }
    let holds = |one: &Holder| paths.iter().any(|path| one.root.join(path).exists());
    if holders.iter().filter(|one| members.contains(&one.manifest)).any(|one| holds(one)) {
        return None;
    }
    holders.iter().filter(|one| !members.contains(&one.manifest)).find(|one| holds(one)).map(|one| one.manifest.clone())
}

/// The folders a project picks in each repository it holds, by Manifest id: none for a repository it holds whole.
pub type Picked = BTreeMap<String, Vec<String>>;

/// Whether a feature's code lies outside the folders its project picks: none of its paths is inside a picked folder or
/// holds one. A feature with no paths, or in a repository held whole, is inside. One that names no repository is judged
/// by the folders of every repository, and is inside while any of them is held whole.
pub fn outside_picked(manifest: &str, paths: &[String], picked: &Picked) -> bool {
    let folders: Vec<String> = match picked.get(manifest.trim()) {
        Some(folders) => folders.clone(),
        None if manifest.trim().is_empty() && !picked.values().any(Vec::is_empty) => picked.values().flatten().cloned().collect(),
        None => return false,
    };
    !folders.is_empty() && !paths.is_empty() && fleet_system_map::model::within(&folders, paths).is_empty()
}

/// What he calls a repository: its checkout's folder on this Mac, or its id where it has none here.
fn called(repository: &str, holders: &[Holder]) -> String {
    holders
        .iter()
        .find(|one| one.manifest == repository)
        .and_then(|one| one.root.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| repository.to_string())
}

/// Whether every path of a feature is in one repository that is none of `members`, and no member here holds any. Unlike
/// [`held_elsewhere`] it judges a project with a repository this Mac does not have, so it is the repair's, where a copy
/// of another repository's catalog is told by all of its paths, never by one.
pub fn wholly_elsewhere(paths: &[String], members: &BTreeSet<String>, holders: &[Holder]) -> bool {
    if paths.is_empty() {
        return false;
    }
    let (own, others): (Vec<&Holder>, Vec<&Holder>) = holders.iter().partition(|one| members.contains(&one.manifest));
    let holds = |one: &Holder, path: &String| one.root.join(path).exists();
    !own.iter().any(|one| paths.iter().any(|path| holds(*one, path))) && others.iter().any(|one| paths.iter().all(|path| holds(*one, path)))
}

impl Fleet {
    /// Every repository on this Mac, Manifest or none, by the id a project's member names it by.
    pub fn catalog_holders(&self) -> Vec<Holder> {
        self.repositories()
            .hosted()
            .iter()
            .map(|one| Holder { manifest: one.manifest().id().as_str().to_string(), root: PathBuf::from(one.root()) })
            .collect()
    }

    /// The folders `project` picks in each of its repositories, none for one it holds whole. Empty for a project this Mac
    /// does not hold, so a copy of another Mac's is read whole.
    pub fn picked_folders(&self, project: &str) -> Picked {
        let held = self.projects_held();
        let Some(one) = held.running().find(|one| one.id().as_str() == project) else { return Picked::new() };
        one.repositories()
            .into_iter()
            .map(|id| {
                let picked: Vec<Option<&core_model::Folder>> = one.members().iter().filter(|member| member.repository() == id).map(core_model::Member::folder_of).collect();
                let mut folders: Vec<String> = if picked.contains(&None) { Vec::new() } else { picked.into_iter().flatten().map(|folder| folder.as_str().to_string()).collect() };
                folders.sort();
                folders.dedup();
                (id.as_str().to_string(), folders)
            })
            .collect()
    }

    /// Whether `feature` is code outside the folders its project picks, so the library neither lists nor reads it.
    pub fn outside_its_folders(&self, feature: &store::KeptFeature) -> bool {
        outside_picked(&feature.manifest_id, &looked_for(&feature.paths, &feature.entry_points), &self.picked_folders(&feature.project))
    }

    /// Every project he sees: this Mac's own whose files read, then the copies his other Macs hold.
    pub async fn projects_listed(&self) -> Vec<Listed> {
        let held = self.projects_held_read().await;
        let mut listed: Vec<Listed> = held
            .running()
            .map(|one| Listed {
                id: one.id().as_str().to_string(),
                name: one.name().as_str().to_string(),
                members: one.repositories().into_iter().map(|id| id.as_str().to_string()).collect(),
            })
            .collect();
        for copy in self.project_copies().await.unwrap_or_default() {
            if listed.iter().any(|one| one.id == copy.id) {
                continue;
            }
            let members = copy.members.iter().map(|one| one.manifest_id.as_str().to_string()).collect();
            listed.push(Listed { id: copy.id, name: copy.name, members });
        }
        listed
    }

    /// `upsert` refused, with nothing kept, where a feature names a repository the project does not hold or is code only
    /// in one. A project Fleet lists nowhere is left to the keeping to answer.
    pub(super) async fn features_belong(&self, upsert: &UpsertFeatures) -> Result<(), Refusal> {
        let project = upsert.project.trim();
        let Some(listed) = self.projects_listed().await.into_iter().find(|one| one.id == project) else {
            return Ok(());
        };
        let foreign = |named: &&str| !named.is_empty() && !listed.members.contains(*named);
        for feature in &upsert.features {
            if let Some(named) = feature.manifest_id.as_deref().map(str::trim).filter(foreign) {
                return Err(self.not_a_member(&feature.slug, &called(named, &self.catalog_holders()), &listed.name));
            }
        }
        let picked = self.picked_folders(project);
        if let Some(feature) = upsert.features.iter().find(|one| outside_picked(one.manifest_id.as_deref().unwrap_or(""), &looked_for(&one.paths, &one.entry_points), &picked)) {
            return Err(self.hosted_refusal(
                NOT_A_MEMBER,
                &format!("`{}` is code outside the folders {} picks. Add its folder to {}, or keep the feature in the project that holds it.", feature.slug, listed.name, listed.name),
            ));
        }
        let holders = self.catalog_holders();
        let by_name = holders.clone();
        let members = listed.members.clone();
        let features: Vec<(String, Vec<String>)> =
            upsert.features.iter().map(|one| (one.slug.clone(), looked_for(&one.paths, &one.entry_points))).collect();
        let stray = tokio::task::spawn_blocking(move || {
            features.into_iter().find_map(|(slug, paths)| held_elsewhere(&paths, &members, &holders).map(|repository| (slug, repository)))
        })
        .await
        .ok()
        .flatten();
        match stray {
            Some((slug, repository)) => Err(self.not_a_member(&slug, &called(&repository, &by_name), &listed.name)),
            None => Ok(()),
        }
    }

    fn not_a_member(&self, slug: &str, repository: &str, project: &str) -> Refusal {
        self.hosted_refusal(
            NOT_A_MEMBER,
            &format!("`{slug}` is code in {repository}, which {project} does not hold. Add {repository} to {project}, or keep the feature in the project that holds it."),
        )
    }
}
