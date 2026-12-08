//! Armada's own catalog, kept by Fleet itself. **The seed is a data file Fleet carries**, `seed/armada.toml`: the
//! areas and features the owner approved on 16 Nov 2026 with their path prefixes and entry points. Fleet applies it through
//! `features_upserted`, so each feature's `added_at` is the moment it was kept and is never rewritten; the earliest across a
//! project is when its library was seeded. `docs/concepts/feature-catalog.md`, *How the catalog grows*.
//!
//! **Once per project, and only for Armada's repository.** Fleet keeps it on its own tick, for a project every repository
//! of which is Armada's; a project's session's `seed_features` is the same act on his word, for a project any repository of
//! which is. A project that holds any feature is refused, and so is one none of whose repositories holds the seed's marker
//! paths. A path the repositories do not hold is left out and named.
//!
//! **Fleet's half.** `fleet_feature_library::seeding` has what needs only the store; what stays here reaches a hosted Session, a model, the forge,
//! a repository or a project's session.

use std::collections::BTreeSet;
use std::path::PathBuf;
use api::Refusal;
use ipc::{FeatureSeed, FeaturesSeeded, SeedFeatures, UpsertFeatures, WireError};
use super::belonging::{all_here, Holder};
use crate::daemon::Fleet;

pub use fleet_feature_library::seeding::*;

impl Fleet {
    /// The roots of the repositories `project` holds that Fleet serves, or `None` for a project Fleet does not hold.
    pub(super) fn seed_roots(&self, project: &str) -> Option<Vec<PathBuf>> {
        let held = self.projects_held();
        let one = held.running().find(|one| one.id().as_str() == project)?;
        Some(self.project_roots(one).into_iter().map(PathBuf::from).collect())
    }

    /// Whether a repository of the project holds the seed's marker paths, so the seed describes it.
    pub async fn seed_fits(&self, project: &str, seed: &Seed) -> bool {
        let Some(roots) = self.seed_roots(project) else { return false };
        let marker = seed.marker.clone();
        tokio::task::spawn_blocking(move || roots.iter().any(|root| marker.iter().all(|path| root.join(path).exists()))).await.unwrap_or(false)
    }

    /// Whether the project is Armada's alone: it holds at least one repository, every one has a checkout on this Mac, and
    /// each holds the seed's marker paths. **Fleet seeds only such a project by itself**, because a project that holds
    /// Armada's repository beside its own, as one a Job's repository was joined to does, is not Armada's.
    pub async fn seed_is_whole(&self, project: &str, seed: &Seed) -> bool {
        let members: BTreeSet<String> = {
            let held = self.projects_held();
            let Some(one) = held.running().find(|one| one.id().as_str() == project) else { return false };
            one.repositories().into_iter().map(|id| id.as_str().to_string()).collect()
        };
        let holders: Vec<Holder> = self.catalog_holders().into_iter().filter(|one| members.contains(&one.manifest)).collect();
        if members.is_empty() || !all_here(&members, &holders) {
            return false;
        }
        let marker = seed.marker.clone();
        tokio::task::spawn_blocking(move || holders.iter().all(|one| marker.iter().all(|path| one.root.join(path).exists()))).await.unwrap_or(false)
    }

    /// `seed_features`. **Nothing is kept on a refusal.**
    pub(super) async fn features_seeded(&self, caller: Option<api::Caller>, seed: SeedFeatures) -> Result<FeaturesSeeded, Refusal> {
        self.operator_called(caller)?;
        self.seed_project(seed.project.trim()).await
    }

    /// The projects the seed does not fit, as this Fleet run found them.
    fn unseedable(&self) -> std::sync::MutexGuard<'_, std::collections::BTreeSet<String>> {
        self.unseedable_projects().lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Each running project that holds no feature and is Armada's alone, seeded by Fleet itself. **A project that is not is remembered, so a tick does not look at its repositories again**; one that is
    /// seeded holds features and is passed over. What was left out is logged.
    pub async fn projects_seeded(&self) {
        if !self.feature_catalog_on() {
            return;
        }
        let Ok(carried) = Seed::armada() else { return };
        let projects: Vec<String> = self.projects_held().running().map(|one| one.id().as_str().to_string()).collect();
        for id in projects {
            if self.unseedable().contains(&id) {
                continue;
            }
            if self.store().lock().await.project_has_features(&id).unwrap_or(true) {
                continue;
            }
            if !self.seed_is_whole(&id, &carried).await {
                self.unseedable().insert(id);
                continue;
            }
            match self.seed_project(&id).await {
                Ok(kept) => eprintln!(
                    "fleet: seeded project {id} with {} areas and {} features; left out {} paths the repository does not hold{}",
                    kept.areas,
                    kept.created.len(),
                    kept.dropped.len(),
                    if kept.dropped.is_empty() { String::new() } else { format!(": {}", kept.dropped.join(", ")) },
                ),
                Err(refused) => eprintln!("fleet: project {id} was not seeded: {}", refused.error().message),
            }
        }
    }

    /// Each running project whose glossary was never seeded and that is Armada's alone, given Armada's glossary, whether or not
    /// it holds features. **Once**: the project's seed is marked in the same write as its terms, and a term a Job already
    /// wrote is left as it is.
    pub async fn glossaries_seeded(&self) {
        if !self.feature_catalog_on() {
            return;
        }
        let Ok(carried) = Seed::armada() else { return };
        if carried.glossary.is_empty() {
            return;
        }
        let projects: Vec<String> = self.projects_held().running().map(|one| one.id().as_str().to_string()).collect();
        for id in projects {
            if self.store().lock().await.glossary_seeded(&id).unwrap_or(true) || self.unseedable().contains(&id) {
                continue;
            }
            if !self.seed_is_whole(&id, &carried).await {
                self.unseedable().insert(id);
                continue;
            }
            let at = self.now().as_str().to_string();
            let terms: Vec<store::KeptTerm> = carried
                .glossary
                .iter()
                .map(|one| store::KeptTerm {
                    project: id.clone(),
                    term: one.term.clone(),
                    meaning: one.meaning.clone(),
                    not: one.not.clone(),
                    job: store::GLOSSARY_SEED_JOB.to_string(),
                    at: at.clone(),
                })
                .collect();
            match self.store().lock().await.keep_glossary_seed(&id, &terms, &at) {
                Ok(true) => eprintln!("fleet: seeded project {id} with {} glossary terms", terms.len()),
                Ok(false) => {}
                Err(why) => eprintln!("fleet: project {id}'s glossary was not seeded: {why}"),
            }
        }
    }

    /// Armada's seed kept for `project`, with no caller to check. **Nothing is kept on a refusal.**
    async fn seed_project(&self, project: &str) -> Result<FeaturesSeeded, Refusal> {
        let project = project.to_string();
        let carried = Seed::armada().map_err(|why| self.hosted_fault("fleet.feature_seed_unread", &format!("the seed Fleet carries does not read: {why}")))?;
        let Some(roots) = self.seed_roots(&project) else {
            return Err(self.hosted_refusal(PROJECT, &format!("no project is named `{project}`")));
        };
        if !self.seed_fits(&project, &carried).await {
            return Err(self.hosted_refusal(NOT_FOR, "none of this project's repositories holds the paths the seed describes"));
        }
        if self.store().lock().await.project_has_features(&project).map_err(|why| self.ledger_fault(why))? {
            return Err(Refusal::IllegalMove(WireError::raised(SEEDED, "this project holds features already, and a seed is kept once", self.run_id())));
        }
        let (areas, features, dropped) = tokio::task::spawn_blocking(move || {
            let held = |path: &str| roots.iter().any(|root| root.join(path).exists());
            let mut dropped = Vec::new();
            let features: Vec<FeatureSeed> = carried
                .features
                .into_iter()
                .map(|mut feature| {
                    let slug = feature.slug.clone();
                    feature.paths.retain(|path| held(path) || {
                        dropped.push(format!("{slug}: {path}"));
                        false
                    });
                    feature.entry_points.retain(|point| held(path_of(point)) || {
                        dropped.push(format!("{slug}: {point}"));
                        false
                    });
                    feature
                })
                .collect();
            (carried.areas, features, dropped)
        })
        .await
        .map_err(|why| self.hosted_fault("fleet.feature_seed_unread", &format!("the seed could not be checked: {why}")))?;
        let kept = self.features_upserted(UpsertFeatures { project, areas, features }).await?;
        Ok(FeaturesSeeded { created: kept.created, areas: kept.areas, dropped })
    }
}
