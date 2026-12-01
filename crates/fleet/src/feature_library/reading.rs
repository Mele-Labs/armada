//! A project's library read into the shapes the wire carries: the list with who is on each feature, one page whole, and
//! the page condensed. **Fleet's half**: `fleet_feature_library::reading` has the library as the store keeps it and the
//! pieces a page is made of; what stays here is asked for a Job's place (which project a call is about), the librarian,
//! the files filed first, and the floor plan, which need Fleet.

use api::Refusal;
use ipc::{FeatureAreaRow, FeatureBrief, FeatureFile, FeatureJob, FeatureLibrary, FeaturePage, FeatureSectionKind};
use store::{feature_link_kind, KeptFeature, Store};

use super::health::Health;
use crate::daemon::Fleet;
use crate::my_pulls::Mine;
use fleet_feature_library::staleness::owned;

pub use fleet_feature_library::reading::*;

impl Fleet {
    /// The project ids a call is about: the one named, else the project the calling Job was started for, else those that
    /// hold its repository.
    pub(super) fn projects_asked(&self, store: &Store, caller: Option<api::Caller>, named: Option<&str>) -> Result<Vec<String>, Refusal> {
        self.feature_library().projects_asked(store, named, &self.projects_held(), || caller.and_then(|caller| self.session_holding(&caller)))
    }

    /// The projects a Job's work is filed in: the one it was started for, else those that hold its repository.
    pub fn projects_of_job_in(&self, store: &Store, job: &str) -> Vec<String> {
        self.feature_library().projects_of_job_in(store, job, &self.projects_held())
    }

    /// The repositories the project's members name, which a feature that names none is read in. **A copy of another
    /// Mac's names its own**, read in this Mac's catalog.
    pub(super) fn repositories_of(&self, store: &Store, project: &str) -> Vec<String> {
        self.feature_library().repositories_of(project, &self.projects_held(), || self.copy_read_in(store, project))
    }

    fn feature_fault(&self, why: store::WriteError) -> Refusal {
        self.feature_library().feature_fault(why)
    }

    pub fn feature_unknown(&self, slug: &str) -> Refusal {
        self.feature_library().feature_unknown(slug)
    }

    pub(super) fn jobs_on_features(&self, store: &Store, project: &str) -> Result<std::collections::BTreeMap<String, Vec<FeatureJob>>, Refusal> {
        self.feature_library().jobs_on_features(store, project)
    }

    fn feature_in(&self, store: &Store, projects: &[String], slug: &str) -> Result<(Loaded, KeptFeature), Refusal> {
        self.feature_library().feature_in(store, projects, slug)
    }

    pub(super) fn feature_brief_of(&self, store: &Store, loaded: &Loaded, feature: &KeptFeature, mine: &Mine) -> Result<FeatureBrief, Refusal> {
        self.feature_library().feature_brief_of(store, loaded, feature, mine)
    }

    /// `list_features`.
    pub(super) async fn features_listed(&self, caller: Option<api::Caller>, project: Option<String>) -> Result<FeatureLibrary, Refusal> {
        self.feature_writes_filed().await;
        let tonight = self.librarian_night().await;
        let store = self.store().lock().await;
        let projects = self.projects_asked(&store, caller, project.as_deref())?;
        // A Job in several projects reads the first that has a library.
        let mut chosen = projects[0].clone();
        for one in &projects {
            if store.project_has_features(one).map_err(|why| self.feature_fault(why))? {
                chosen = one.clone();
                break;
            }
        }
        let loaded = Loaded::read(&store, &chosen).map_err(|why| self.feature_fault(why))?;
        let on = self.jobs_on_features(&store, &chosen)?;
        let mut areas: Vec<FeatureAreaRow> = loaded.areas.iter().map(|area| FeatureAreaRow { slug: area.slug.clone(), title: area.title.clone(), features: Vec::new() }).collect();
        let mut health = Health::new(&store, &loaded, self.repositories_of(&store, &loaded.project));
        let upkeep = store.upkeep_in(&chosen).map_err(|why| self.feature_fault(why))?;
        let covers = store.feature_covers(&chosen).map_err(|why| self.feature_fault(why))?;
        // Every feature's sections are read against one read of the merges after the oldest of them.
        let sections = loaded.map.features().iter().map(|feature| store.feature_sections(&feature.id)).collect::<Result<Vec<_>, _>>().map_err(|why| self.feature_fault(why))?;
        let merges = match sections.iter().flatten().map(|one| one.written_at.as_str()).min() {
            Some(oldest) => owned(&loaded.map, store.feature_merges_after("", oldest).map_err(|why| self.feature_fault(why))?),
            None => Vec::new(),
        };
        for (feature, sections) in loaded.map.features().iter().zip(sections) {
            let marked = marked(feature, sections, &merges);
            let stale = marked.iter().filter_map(|(_, since)| *since).min();
            let jobs = on.get(&feature.id).cloned().unwrap_or_default();
            let row = row_of(feature, health.of(feature, &marked, &jobs), jobs, stale, upkeep.iter().find(|mark| mark.slug == feature.slug), covers.get(&feature.id).cloned());
            match areas.iter_mut().find(|area| area.slug == feature.area) {
                Some(area) => area.features.push(row),
                // A feature whose area was never kept is listed under its own slug rather than dropped.
                None => areas.push(FeatureAreaRow { slug: feature.area.clone(), title: feature.area.clone(), features: vec![row] }),
            }
        }
        let mut librarian = super::librarian::state_of(&store, &chosen).map_err(|why| self.feature_fault(why))?;
        librarian.steps = self.librarian_steps(&store, &chosen, &librarian, &tonight)?;
        librarian.running = self.librarian_running().now(&chosen);
        Ok(FeatureLibrary { project: chosen, areas, librarian })
    }


    /// `get_feature_page`. With `section` the page holds that section alone, and no links or files. Without `with_files` the
    /// floor plan's rooms are empty of files and git is not asked.
    pub(super) async fn feature_paged(&self, caller: Option<api::Caller>, project: Option<String>, slug: String, section: Option<String>, with_files: bool) -> Result<FeaturePage, Refusal> {
        let only = match section.as_deref().map(str::trim).filter(|name| !name.is_empty()) {
            None => None,
            Some(name) => Some(FeatureSectionKind::from_name(&name.to_ascii_lowercase()).ok_or_else(|| {
                Refusal::Unacceptable(ipc::WireError::raised(SECTION_UNKNOWN, format!("no section `{name}`: it is one of test, runs, observe or debt"), self.run_id()))
            })?),
        };
        self.feature_writes_filed().await;
        let store = self.store().lock().await;
        let projects = self.projects_asked(&store, caller, project.as_deref())?;
        let (loaded, feature) = self.feature_in(&store, &projects, &slug)?;
        let on = self.jobs_on_features(&store, &loaded.project)?;
        let marked = sections_marked(&store, &loaded, &feature).map_err(|why| self.feature_fault(why))?;
        let stale = marked.iter().filter_map(|(_, since)| *since).min();
        let jobs = on.get(&feature.id).cloned().unwrap_or_default();
        let health = Health::new(&store, &loaded, self.repositories_of(&store, &loaded.project)).of(&feature, &marked, &jobs);
        let (links, files, decisions) = if only.is_some() {
            (Vec::new(), Vec::new(), Vec::new())
        } else {
            (
                store.feature_links(&feature.id).map_err(|why| self.feature_fault(why))?,
                store.feature_top_files(&feature.id, 20).map_err(|why| self.feature_fault(why))?,
                store.feature_decisions(&feature.id).map_err(|why| self.feature_fault(why))?,
            )
        };
        let mut docs = reads_of(&links, feature_link_kind::DOC);
        if !docs.is_empty() {
            for kept in store.doc_drift_in(&loaded.project).map_err(|why| self.feature_fault(why))? {
                if let Some(doc) = docs.iter_mut().find(|doc| doc.target == kept.target) {
                    doc.drifted = kept.names;
                }
            }
            // A doc the upkeep check found no longer a file of the repository keeps its gist and says `gone`.
            let gone = store.docs_gone_in(&loaded.project).map_err(|why| self.feature_fault(why))?;
            for doc in docs.iter_mut().filter(|doc| gone.contains(&doc.target)) {
                doc.state = "gone".to_string();
            }
            super::doc_checking::checks_onto(&store, &feature.id, &mut docs).map_err(|why| self.feature_fault(why))?;
        }
        let upkeep = store.upkeep_in(&loaded.project).map_err(|why| self.feature_fault(why))?;
        let tickets = reads_of(&links, feature_link_kind::TICKET);
        let pictures = super::pictures::standing(&store, &feature.id).map_err(|why| self.feature_fault(why))?;
        let cover = pictures.first().map(|one| one.id.clone());
        let mut page = FeaturePage {
            project: loaded.project.clone(),
            feature: row_of(&feature, health, jobs, stale, upkeep.iter().find(|mark| mark.slug == feature.slug), cover),
            manifest_id: Some(feature.manifest_id.clone()).filter(|one| !one.is_empty()),
            paths: feature.paths.clone(),
            entry_points: feature.entry_points.clone(),
            sections: marked
                .into_iter()
                .filter_map(|(section, since)| section_on_the_wire(section, since))
                .filter(|section| only.is_none_or(|kind| section.section == kind))
                .collect(),
            links: links.into_iter().filter_map(link_on_the_wire).collect(),
            decisions: decisions.into_iter().map(decision_on_the_wire).collect(),
            files: files.into_iter().map(|(path, jobs)| FeatureFile { path, jobs }).collect(),
            docs,
            tickets,
            floor_plan: None,
            pictures: if only.is_none() { pictures.into_iter().map(super::pictures::on_the_wire).collect() } else { Vec::new() },
        };
        drop(store);
        if only.is_none() {
            page.floor_plan = self.floor_plan_of(&loaded, &feature, with_files).await;
        }
        Ok(page)
    }

    /// `get_feature_brief`.
    pub(super) async fn feature_briefed(&self, caller: Option<api::Caller>, project: Option<String>, slug: String) -> Result<FeatureBrief, Refusal> {
        self.feature_writes_filed().await;
        let mine = self.owner_logins().await;
        let store = self.store().lock().await;
        let projects = self.projects_asked(&store, caller, project.as_deref())?;
        let (loaded, feature) = self.feature_in(&store, &projects, &slug)?;
        self.feature_brief_of(&store, &loaded, &feature, &mine)
    }

}
