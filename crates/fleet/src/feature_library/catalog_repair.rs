//! A catalog kept under the wrong project, put right. **Fleet's own repair, once per store**, at the first tick after it
//! starts and before any seed: a catalog left under a project that is gone moves to the one project that holds its
//! repository and holds no feature, and a feature that is code only in a repository its project does not hold is taken
//! out, with its area where that is left empty and the glossary a seed gave a project none of whose repositories is
//! Armada's. A merge carries the gone project's catalog to the kept one, so a merge leaves none behind.
//! `docs/concepts/feature-catalog.md`, *Whose features they are*.
//!
//! **A repair at start rather than a store migration**, because what decides it is outside the store: the project files,
//! the copies of his other Macs' projects and the checkouts on this Mac.

use std::collections::{BTreeMap, BTreeSet};

use store::KeptFeature;

use super::belonging::{all_here, looked_for, wholly_elsewhere, Holder, Listed};
use super::seeding::Seed;
use crate::daemon::Fleet;
use core_model::{Component, Envelope, FieldValue, Level};

type Read = (BTreeSet<String>, BTreeMap<String, Vec<KeptFeature>>, BTreeSet<String>);

/// What the repair does, decided before anything is written.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Repair {
    /// A gone project's catalog, and the project it moves to.
    pub moves: Vec<(String, String)>,
    /// A project, and the ids of its features that are another repository's code.
    pub strays: Vec<(String, Vec<String>)>,
    /// The projects whose seeded glossary goes.
    pub glossaries: Vec<String>,
}

/// The repository most of a catalog's features are code in: one a feature names, or one whose checkout holds a feature's
/// paths. `None` where none does, or where two are level.
pub fn repository_of(features: &[KeptFeature], holders: &[Holder]) -> Option<String> {
    let mut votes: BTreeMap<&str, usize> = BTreeMap::new();
    for feature in features {
        if !feature.manifest_id.is_empty() {
            *votes.entry(feature.manifest_id.as_str()).or_default() += 1;
            continue;
        }
        let paths = looked_for(&feature.paths, &feature.entry_points);
        for one in holders.iter().filter(|one| paths.iter().any(|path| one.root.join(path).exists())) {
            *votes.entry(one.manifest.as_str()).or_default() += 1;
        }
    }
    let most = votes.values().copied().max()?;
    let top: Vec<&str> = votes.iter().filter(|(_, count)| **count == most).map(|(id, _)| *id).collect();
    match top.as_slice() {
        [one] => Some(one.to_string()),
        _ => None,
    }
}

/// The repair `catalogs` need. `listed` are the projects he sees, `own` this Mac's projects whose files may not read,
/// `glossed` the projects a glossary seed was kept for and `marker` the paths that tell Armada's repository. **Looks at
/// checkouts**, so it is run off the async threads.
pub fn repair_of(
    listed: &[Listed],
    own: &BTreeSet<String>,
    catalogs: &BTreeMap<String, Vec<KeptFeature>>,
    holders: &[Holder],
    glossed: &BTreeSet<String>,
    marker: &[String],
) -> Repair {
    let mut repair = Repair::default();
    let mut filled: BTreeSet<&str> = catalogs.iter().filter(|(_, features)| !features.is_empty()).map(|(id, _)| id.as_str()).collect();
    for (id, features) in catalogs {
        // A project that reads, a file of this Mac's that does not, and a repository's own catalog are none of them gone.
        let gone = !listed.iter().any(|one| &one.id == id) && !own.contains(id) && !holders.iter().any(|one| &one.manifest == id);
        if !gone || features.is_empty() {
            continue;
        }
        let Some(repository) = repository_of(features, holders) else { continue };
        let open: Vec<&Listed> = listed.iter().filter(|one| one.members.contains(&repository) && !filled.contains(one.id.as_str())).collect();
        let alone: Vec<&Listed> = open.iter().copied().filter(|one| one.members.len() == 1).collect();
        let to = match (open.as_slice(), alone.as_slice()) {
            ([one], _) | (_, [one]) => *one,
            _ => continue,
        };
        filled.insert(to.id.as_str());
        repair.moves.push((id.clone(), to.id.clone()));
    }
    for project in listed {
        let features = catalogs.get(&project.id).map(Vec::as_slice).unwrap_or_default();
        let strays: Vec<String> = features
            .iter()
            .filter(|one| match one.manifest_id.as_str() {
                // Only a feature all of whose paths are one other repository's: one with a path gone stale is the project's own.
                "" => wholly_elsewhere(&looked_for(&one.paths, &one.entry_points), &project.members, holders),
                named => !project.members.contains(named),
            })
            .map(|one| one.id.clone())
            .collect();
        let astray = !strays.is_empty();
        if astray {
            repair.strays.push((project.id.clone(), strays));
        }
        let armadas = holders
            .iter()
            .filter(|one| project.members.contains(&one.manifest))
            .any(|one| marker.iter().all(|path| one.root.join(path).exists()));
        // Where a member is not here, Armada's features found astray beside the glossary say the seed was a mistake.
        if glossed.contains(&project.id) && !armadas && (all_here(&project.members, holders) || astray) {
            repair.glossaries.push(project.id.clone());
        }
    }
    repair
}

/// This Mac's own projects, every catalog the store keeps or a listed project could hold, and the listed projects a
/// glossary seed was kept for.
fn catalogs_read(store: &store::Store, listed: &[Listed]) -> Result<Read, store::WriteError> {
    let own: BTreeSet<String> = store.projects()?.projects.into_iter().map(|one| one.id).collect();
    let mut ids: BTreeSet<String> = store.catalog_projects()?.into_iter().collect();
    ids.extend(listed.iter().map(|one| one.id.clone()));
    let mut catalogs = BTreeMap::new();
    for id in ids {
        let features = store.features_in(&id)?;
        catalogs.insert(id, features);
    }
    let mut glossed = BTreeSet::new();
    for one in listed {
        if store.glossary_seeded(&one.id)? {
            glossed.insert(one.id.clone());
        }
    }
    Ok((own, catalogs, glossed))
}

/// `repair` written, then marked done, answering what it changed in words for the one log line.
fn repair_written(store: &mut store::Store, repair: &Repair, at: &str) -> Result<Vec<String>, store::WriteError> {
    let mut said = Vec::new();
    for (from, to) in &repair.moves {
        if store.catalog_moved(from, to)? {
            said.push(format!("moved the catalog of {from} to {to}"));
        }
    }
    for (project, ids) in &repair.strays {
        let (features, areas) = store.features_removed(project, ids)?;
        said.push(format!("took {features} features and {areas} areas that are another repository's code out of {project}"));
    }
    for project in &repair.glossaries {
        let terms = store.glossary_seed_removed(project)?;
        said.push(format!("took the {terms} seeded glossary terms out of {project}"));
    }
    store.keep_catalog_repaired(at)?;
    Ok(said)
}

impl Fleet {
    /// The one repair of the catalog, run where this store has not had it. Answers whether it is settled for this run:
    /// `false` only where nothing could be judged yet, no checkout or no project read, so the next tick tries again.
    /// **Logs one line**, and only where it changed something.
    pub async fn catalog_repaired(&self) -> bool {
        match self.store().lock().await.catalog_repaired() {
            Ok(false) => {}
            Ok(true) => return true,
            Err(why) => {
                self.catalog_noted(Level::Warn, "the catalog repair could not read whether it ran", &[("why", why.to_string())]);
                return true;
            }
        }
        let holders = self.catalog_holders();
        let listed = self.projects_listed().await;
        if holders.is_empty() || listed.is_empty() {
            return false;
        }
        let read = catalogs_read(&*self.store().lock().await, &listed);
        let (own, catalogs, glossed) = match read {
            Ok(read) => read,
            Err(why) => {
                self.catalog_noted(Level::Warn, "the catalog repair could not read the catalogs", &[("why", why.to_string())]);
                return false;
            }
        };
        let marker = Seed::armada().map(|seed| seed.marker).unwrap_or_default();
        let Ok(repair) = tokio::task::spawn_blocking(move || repair_of(&listed, &own, &catalogs, &holders, &glossed, &marker)).await else {
            return false;
        };
        let at = self.now().as_str().to_string();
        let written = repair_written(&mut *self.store().lock().await, &repair, &at);
        match written {
            Ok(said) if said.is_empty() => {}
            Ok(said) => self.catalog_noted(Level::Info, "repaired the catalog", &[("moved", said.join("; "))]),
            Err(why) => self.catalog_noted(Level::Warn, "the catalog repair stopped part way, and runs again at the next start", &[("why", why.to_string())]),
        }
        true
    }

    /// A merge's gone project's catalog carried to the kept one, where the kept one holds no feature. **Never refuses**: a
    /// catalog that cannot move is logged and left, and the merge goes on.
    pub async fn catalog_carried(&self, gone: &str, kept: &str) {
        let mut store = self.store().lock().await;
        match store.catalog_moved(gone, kept) {
            Ok(true) => self.catalog_noted(Level::Info, "a merged project's catalog moved to the kept one", &[("gone", gone.to_string()), ("kept", kept.to_string())]),
            Ok(false) if store.project_has_features(gone).unwrap_or(false) => {
                self.catalog_noted(Level::Warn, "the kept project holds features already, so the gone one's stay under its id", &[("gone", gone.to_string()), ("kept", kept.to_string())])
            }
            Ok(false) => {}
            Err(why) => self.catalog_noted(Level::Warn, "a merged project's catalog did not move to the kept one", &[("gone", gone.to_string()), ("kept", kept.to_string()), ("why", why.to_string())]),
        }
    }
}

impl Fleet {
    /// One line of the catalog's repair or carry, through the envelope.
    fn catalog_noted(&self, level: Level, msg: &str, fields: &[(&str, String)]) {
        let mut said = Envelope::new(self.now(), level, Component::Fleet, self.run().clone(), msg);
        for (key, value) in fields {
            said = said.with_field(*key, FieldValue::Str(value.clone()));
        }
        crate::transcript::note_aloud(&said);
    }
}
