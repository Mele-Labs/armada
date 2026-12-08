//! Which features own a path, and the slugs of those that own a set of them.

use config::Projects;
use api::Refusal;
use ipc::{FeatureOfPath, FeaturesOfPath, PathHow};
use store::Store;

use super::mapping::How;
use super::reading::Loaded;
use crate::Library;

impl Library {
    /// `get_features_of_path` in the first of `projects`, from the library as `store` holds it.
    pub fn features_of_path(&self, store: &Store, projects: Vec<String>, manifest_id: Option<&str>, path: String) -> Result<FeaturesOfPath, Refusal> {
        let path = path.trim().trim_start_matches("./").to_string();
        let mut features = Vec::new();
        for one in projects {
            let loaded = Loaded::read(store, &one).map_err(|why| self.ctx.unwritten(why))?;
            let on = self.jobs_on_features(store, &loaded.project)?;
            for owner in loaded.map.owners(manifest_id, &path) {
                let area = loaded.areas.iter().find(|area| area.slug == owner.feature.area).map(|area| area.title.clone()).unwrap_or_else(|| owner.feature.area.clone());
                features.push(FeatureOfPath {
                    project: loaded.project.clone(),
                    slug: owner.feature.slug.clone(),
                    title: owner.feature.title.clone(),
                    area,
                    how: match owner.how {
                        How::Prefix => PathHow::Prefix,
                        How::Filed => PathHow::Filed,
                    },
                    prefix: owner.prefix.map(str::to_string),
                    jobs: on.get(&owner.feature.id).cloned().unwrap_or_default(),
                });
            }
        }
        Ok(FeaturesOfPath { path, features })
    }

    /// The slugs of the features `paths` belong to, in the projects the Job works in, each once. A rule's review
    /// tool narrowed by feature asks this of the paths its pull request changed.
    pub async fn feature_slugs_of_paths(&self, job: &str, manifest: &str, paths: &[String], held: &Projects) -> Vec<String> {
        let store = self.ctx.store().lock().await;
        let mut slugs = Vec::new();
        for project in self.projects_of_job_in(&store, job, held) {
            let Ok(loaded) = Loaded::read(&store, &project) else { continue };
            for path in paths {
                for owner in loaded.map.owners(Some(manifest), path.trim_start_matches("./")) {
                    if !slugs.contains(&owner.feature.slug) {
                        slugs.push(owner.feature.slug.clone());
                    }
                }
            }
        }
        slugs
    }
}
