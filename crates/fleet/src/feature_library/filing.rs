//! What Fleet sees tie work to features, and files without asking anyone. **Nothing here is a Job's word**: a file is
//! filed under a feature because the write gate or the forge saw it written, a pull request because Fleet attached it
//! to a Job, a merge because the forge says it merged, and an artifact because its act named the feature.
//!
//! The files a Job wrote are kept in memory by the write table, and filed from there every few seconds and before any
//! read of the library, so a restart loses at most a few seconds of writes.
//!
//! **Fleet's half.** `fleet_feature_library::filing` has what needs only the store; what stays here reaches a hosted Session, a model, the forge,
//! a repository or a project's session.

use ipc::ManifestId;
use store::{feature_link_kind, KeptFeatureLink, KeptFeatureMerge};
use super::reading::Loaded;
use crate::clashing::{base_of, Who};
use crate::daemon::Fleet;
use crate::repositories::Served;

pub use fleet_feature_library::filing::*;

impl Fleet {
    /// The files each Job wrote since the last time, filed under the features that own them. Cheap where nothing was
    /// written or nothing grew.
    pub async fn feature_writes_filed(&self) {
        if !self.feature_catalog_on() {
            return;
        }
        let holders = self.writes().holders();
        if holders.is_empty() {
            return;
        }
        let me = std::ptr::from_ref(self) as usize;
        let grown: Vec<_> = {
            let mut before = filed_before().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            holders
                .into_iter()
                .filter(|(who, _, paths)| {
                    let Who::Session(job) = who;
                    before.insert(format!("{me}:{job}"), paths.len()) != Some(paths.len())
                })
                .collect()
        };
        if grown.is_empty() {
            return;
        }
        let now = self.now().as_str().to_string();
        let mut store = self.store().lock().await;
        let mut moved: Vec<String> = Vec::new();
        for (who, manifest, paths) in grown {
            let Who::Session(job) = who;
            let paths: Vec<String> = paths.into_iter().collect();
            let was = store.features_of_job(&job).ok();
            for project in self.projects_of_job_in(&store, &job) {
                if !store.project_has_features(&project).unwrap_or(false) {
                    continue;
                }
                if let Ok(loaded) = Loaded::read(&store, &project) {
                    let _ = filed_under(&mut store, &loaded, &job, &manifest, &paths, "write", &now);
                }
            }
            if store.features_of_job(&job).ok() != was && !moved.contains(&job) {
                moved.push(job);
            }
        }
        // A Job's row carries the features it writes to: one that took on a feature goes out again.
        let rows: Vec<ipc::SessionRecord> =
            moved.iter().filter_map(|job| store.session(job).ok().flatten()).filter_map(|kept| self.ledger_row(&store, &kept).ok()).collect();
        drop(store);
        for row in rows {
            self.publish(ipc::Event::SessionChanged(row));
        }
    }

    /// Every Job's writes filed again against the library as it stands now, after the catalog was rewritten: a file a
    /// feature took on since is filed under it.
    pub async fn feature_writes_refiled(&self) {
        let me = format!("{}:", std::ptr::from_ref(self) as usize);
        filed_before().lock().unwrap_or_else(std::sync::PoisonError::into_inner).retain(|key, _| !key.starts_with(&me));
        self.feature_writes_filed().await;
    }

    /// A pull request Fleet attached to a Job, or one that merged: its files filed under the features that own them,
    /// the Job linked to those features, and the pull request linked beside it. A merge is kept with its files, which is
    /// what makes a section stale. **One forge call, and none where the project has no library.**
    pub async fn feature_pull_filed(&self, served: &Served, number: u64, merged: Option<(&str, Option<&str>, &str)>) {
        let manifest = served.manifest().id().as_str().to_string();
        let (job, projects) = {
            let store = self.store().lock().await;
            if merged.is_some() && store.feature_merge_kept(&manifest, number).unwrap_or(true) {
                return;
            }
            let holder = store
                .attachments_at(crate::pull_requesting::PR, &number.to_string(), Some(&manifest))
                .unwrap_or_default()
                .into_iter()
                .find(|row| row.holder.kind == store::HolderKind::Session)
                .map(|row| row.holder.id);
            let mut projects = holder.as_deref().map(|job| self.projects_of_job_in(&store, job)).unwrap_or_default();
            if projects.is_empty() {
                projects = self.projects_held().holding(&ManifestId::carried(&manifest).to_domain()).into_iter().map(|one| one.id().as_str().to_string()).collect();
            }
            projects.retain(|project| store.project_has_features(project).unwrap_or(false));
            (holder, projects)
        };
        if projects.is_empty() {
            return;
        }
        let ask = number.to_string();
        let Some(files) = self.forge_asked(served.root(), move |vcs: &dyn crate::VersionControl, root: &str| vcs.pull_request_patches(root, &ask)).await else {
            return;
        };
        let paths: Vec<String> = files.into_iter().map(|file| file.path).collect();
        let now = self.now().as_str().to_string();
        let mut store = self.store().lock().await;
        if let Some((at, commit, _)) = merged {
            let _ = store.keep_feature_merge(&KeptFeatureMerge {
                manifest_id: manifest.clone(),
                number,
                merged_at: at.to_string(),
                at_commit: commit.unwrap_or_default().to_string(),
                job: job.clone().unwrap_or_default(),
                files: paths.clone(),
            });
        }
        let (kind, at) = match merged {
            Some((at, _, _)) => (feature_link_kind::MERGE, at),
            None => (feature_link_kind::PULL_REQUEST, now.as_str()),
        };
        let title = merged.map(|(_, _, title)| title).unwrap_or_default();
        for project in projects {
            let Ok(loaded) = Loaded::read(&store, &project) else {
                continue;
            };
            if let Some(job) = &job {
                let _ = filed_under(&mut store, &loaded, job, &manifest, &paths, "detector", &now);
            }
            for feature in features_of_files(&loaded.map, &manifest, &paths) {
                let _ = store.put_feature_link(&KeptFeatureLink {
                    feature_id: feature,
                    kind: kind.to_string(),
                    target: number.to_string(),
                    job: job.clone().unwrap_or_default(),
                    title: title.to_string(),
                    state: String::new(),
                    via: "detector".to_string(),
                    at: at.to_string(),
                    gist: String::new(),
                    gist_by: String::new(),
                });
            }
        }
    }

    /// The commits of a Job's checkout that name features, their files filed under what they name and each commit linked.
    /// **Read from git, never from the Job's account of itself.** A checkout already gone files nothing.
    pub async fn feature_commits_filed(&self, served: &Served, job: &str) {
        let Some(standing) = self.writing_in(&Who::Session(job.to_string())).await else {
            return;
        };
        let base = base_of(served);
        let mut named = Vec::new();
        for worktree in standing.worktrees {
            let base = base.clone();
            if let Ok(Ok(found)) = tokio::task::spawn_blocking(move || adapters::feature_commits::commits_naming(&worktree, &base)).await {
                named.extend(found);
            }
        }
        if named.is_empty() {
            return;
        }
        let now = self.now().as_str().to_string();
        let mut store = self.store().lock().await;
        let named: Vec<NamingCommit> = named.into_iter().map(|one| NamingCommit { sha: one.sha, features: one.features, files: one.files }).collect();
        self.feature_library().commits_filed_in(&mut store, job, &named, &now, &self.projects_held());
    }

}
