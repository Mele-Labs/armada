//! What Fleet sees tie work to features, and files without asking anyone. **Nothing here is a Job's word**: a file is
//! filed under a feature because the write gate or the forge saw it written, a pull request because Fleet attached it
//! to a Job, a merge because the forge says it merged, and an artifact because its act named the feature.
//!
//! The files a Job wrote are kept in memory by the write table, and filed from there every few seconds and before any
//! read of the library, so a restart loses at most a few seconds of writes.

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

use store::{feature_link_kind, KeptFeatureLink, KeptFeature, Store, WriteError};

use super::mapping::FeatureMap;
use super::reading::Loaded;
use crate::Library;

/// How many paths of each writer were filed last, so a tick that finds nothing new files nothing.
pub fn filed_before() -> &'static Mutex<BTreeMap<String, usize>> {
    static FILED: OnceLock<Mutex<BTreeMap<String, usize>>> = OnceLock::new();
    FILED.get_or_init(Mutex::default)
}

/// Keep that `job` wrote `paths` in `manifest` under each feature of `loaded` that owns one, and that the Job is on it.
pub fn filed_under(store: &mut Store, loaded: &Loaded, job: &str, manifest: &str, paths: &[String], via: &str, now: &str) -> Result<(), WriteError> {
    let title = store.session(job)?.and_then(|session| session.title).unwrap_or_default();
    for path in paths {
        for owner in loaded.map.owners(Some(manifest), path) {
            store.keep_feature_write(&owner.feature.id, job, path, now)?;
            store.put_feature_link(&KeptFeatureLink {
                feature_id: owner.feature.id.clone(),
                kind: feature_link_kind::JOB.to_string(),
                target: job.to_string(),
                job: job.to_string(),
                title: title.clone(),
                state: String::new(),
                via: via.to_string(),
                at: now.to_string(),
                gist: String::new(),
                gist_by: String::new(),
            })?;
        }
    }
    Ok(())
}


/// The ids of the features that own any of `paths` in `manifest`, each once.
pub fn features_of_files(map: &FeatureMap, manifest: &str, paths: &[String]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for path in paths {
        for owner in map.owners(Some(manifest), path) {
            if !found.contains(&owner.feature.id) {
                found.push(owner.feature.id.clone());
            }
        }
    }
    found
}

impl Library {
    /// One artifact linked to one feature it named.
    #[allow(clippy::too_many_arguments)]
    pub fn artifact_linked(&self, store: &mut Store, feature: &KeptFeature, kind: &str, job: &str, target: &str, title: &str, now: &str) {
        let _ = store.put_feature_link(&KeptFeatureLink {
            feature_id: feature.id.clone(),
            kind: kind.to_string(),
            target: target.to_string(),
            job: job.to_string(),
            title: title.to_string(),
            state: String::new(),
            via: "artifact".to_string(),
            at: now.to_string(),
            gist: String::new(),
            gist_by: String::new(),
        });
    }
}

/// One commit that names features, with the files it changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamingCommit {
    pub sha: String,
    /// The slugs its trailers name, once each, in the order written.
    pub features: Vec<String>,
    /// Repository-relative.
    pub files: Vec<String>,
}

impl Library {
    /// `named`, the commits of `job` that name features, filed. **A slug the library lacks files under a pending feature**,
    /// made now for the Operator to bring to the owner.
    pub fn commits_filed_in(&self, store: &mut Store, job: &str, named: &[NamingCommit], now: &str, held: &config::Projects) {
        for project in self.projects_of_job_in(store, job, held) {
            let Ok(loaded) = Loaded::read(store, &project) else {
                continue;
            };
            for commit in named {
                for slug in &commit.features {
                    let Some(feature) = self.feature_or_pending(store, &loaded, slug, now) else {
                        continue;
                    };
                    for path in &commit.files {
                        let _ = store.keep_feature_write(&feature.id, job, path, now);
                    }
                    for (kind, target) in [(feature_link_kind::COMMIT, commit.sha.as_str()), (feature_link_kind::JOB, job)] {
                        let _ = store.put_feature_link(&KeptFeatureLink {
                            feature_id: feature.id.clone(),
                            kind: kind.to_string(),
                            target: target.to_string(),
                            job: job.to_string(),
                            title: String::new(),
                            state: String::new(),
                            via: "trailer".to_string(),
                            at: now.to_string(),
                            gist: String::new(),
                            gist_by: String::new(),
                        });
                    }
                }
            }
        }
    }
}

impl Library {
    /// An artifact a Job made, linked to the features its act named. **Only an act that names a feature links**: the
    /// attachment's `feature` detail is slugs, comma separated, and `form` says whether it is a sketch, a page, a draft or a
    /// walk. **A slug the project does not hold is kept for the Operator to confirm**, never refused and never linked.
    pub fn artifact_filed(&self, store: &mut Store, job: &str, target: &str, detail: &BTreeMap<String, String>, now: &str, held: &config::Projects) {
        let Some(named) = detail.get(ipc::ARTIFACT_FEATURE) else {
            return;
        };
        let slugs = ipc::FeatureNames::One(named.clone()).slugs();
        let kind = match detail.get("form").map(String::as_str) {
            Some("sketch") => feature_link_kind::SKETCH,
            Some("document") => feature_link_kind::PAGE,
            Some("draft") => feature_link_kind::DRAFT,
            // A walk is kept as a `window` and a page of a walk's takes is still one walk.
            Some("walk" | "window") => feature_link_kind::WALK,
            _ => return,
        };
        let title = detail.get("title").cloned().unwrap_or_default();
        let projects = self.projects_of_job_in(store, job, held);
        for slug in slugs {
            let mut held = false;
            for project in &projects {
                let Ok(loaded) = Loaded::read(store, project) else {
                    continue;
                };
                let Some(feature) = loaded.feature_named(&slug).cloned() else {
                    continue;
                };
                held = true;
                self.artifact_linked(store, &feature, kind, job, target, &title, now);
            }
            if held {
                continue;
            }
            // Named where no project holds it: a pending feature in the first project that keeps a library, for the
            // Operator to bring the owner on a card, as a trailer's unknown slug is.
            for project in &projects {
                let Ok(loaded) = Loaded::read(store, project) else {
                    continue;
                };
                if let Some(feature) = self.feature_or_pending(store, &loaded, &slug, now) {
                    self.artifact_linked(store, &feature, kind, job, target, &title, now);
                    break;
                }
            }
        }
    }
}
