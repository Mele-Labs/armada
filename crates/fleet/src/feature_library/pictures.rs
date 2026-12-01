//! The pictures of what a feature looks like in the running app: a Job's `add_feature_picture`, his Not this feature, and
//! the bytes the gallery draws. `docs/concepts/feature-catalog.md`, *Pictures*. The librarian's takes are `picture_taking`.
//!
//! **The file is Fleet's**, copied under the support folder by project and feature, so a Job's scratch folder may go.
//!
//! **Fleet's half.** `fleet_feature_library::pictures` has what needs only the store; what stays here reaches a hosted Session, a model, the forge,
//! a repository or a project's session.

use std::path::{Path, PathBuf};
use api::Refusal;
use ipc::{AddFeaturePicture, CatalogRuleAct, FeaturePictureAdded, FeaturePictureRemoved, RemoveFeaturePicture};
use store::{picture_by, KeptPicture, SessionState};
use super::reading::Loaded;
use crate::daemon::Fleet;

pub use fleet_feature_library::pictures::*;

impl Fleet {
    /// `add_feature_picture`. **Nothing is kept on a refusal.**
    pub(super) async fn feature_picture_added(&self, caller: Option<api::Caller>, add: AddFeaturePicture) -> Result<FeaturePictureAdded, Refusal> {
        let job = self.waiting_session(caller, add.session_id.as_ref())?;
        let given = |text: &Option<String>| text.as_deref().map(str::trim).filter(|text| !text.is_empty()).map(str::to_string);
        let (url, screen) = (given(&add.url), given(&add.screen));
        if url.is_none() && screen.is_none() {
            return Err(self.hosted_refusal(SOURCE, "give `url`, the page's address, or `screen`, the native walk's name where it has none"));
        }
        let (bytes, (width, height)) = read_png(Path::new(add.path.trim())).await.map_err(|why| self.hosted_refusal(UNREADABLE, &why))?;
        let feature = {
            let store = self.store().lock().await;
            let session = store.session(&job).map_err(|why| self.ledger_fault(why))?.ok_or_else(|| self.hosted_refusal(SOURCE, "a job Fleet knows"))?;
            if session.state == SessionState::Ended {
                return Err(self.closed(&job));
            }
            let mut projects = self.projects_of_job_in(&store, &job);
            if let Some(named) = given(&add.project) {
                projects.insert(0, named);
            }
            let mut found = None;
            for project in &projects {
                let loaded = Loaded::read(&store, project).map_err(|why| self.ledger_fault(why))?;
                if let Some(feature) = loaded.feature_named(add.feature.trim()) {
                    found = Some(feature.clone());
                    break;
                }
            }
            found.ok_or_else(|| self.hosted_refusal(super::reading::UNKNOWN, &format!("no feature `{}` in this job's project", add.feature.trim())))?
        };
        let commit = self.commit_of_job(&job).await;
        let id = self.mint().ulid().as_str().to_lowercase();
        let kept = KeptPicture {
            file: file_of(&feature.project, &feature.id, &id),
            id,
            feature_id: feature.id.clone(),
            project: feature.project.clone(),
            url: url.unwrap_or_default(),
            screen: screen.unwrap_or_default(),
            at_commit: commit,
            taken_at: self.now().as_str().to_string(),
            width,
            height,
            bytes: bytes.len() as u64,
            job: job.clone(),
            taken_by: picture_by::JOB.to_string(),
            removed_at: None,
            removed_why: String::new(),
        };
        let (home, file) = (self.host().home.clone(), kept.file.clone());
        tokio::task::spawn_blocking(move || write_file(&folder(&home), &file, &bytes))
            .await
            .map_err(|why| self.hosted_fault(UNREADABLE, &why.to_string()))?
            .map_err(|why| self.hosted_fault(UNREADABLE, &format!("the picture could not be kept: {why}")))?;
        self.store().lock().await.keep_feature_picture(&kept).map_err(|why| self.ledger_fault(why))?;
        Ok(FeaturePictureAdded { feature: feature.slug, picture: on_the_wire(kept) })
    }

    /// `remove_feature_picture`. **The row and its file stay**, marked removed with when and why, and his words for why are
    /// kept as a Not this feature rule of the catalog, about the feature, as `reject_in_catalog` keeps one.
    pub(super) async fn feature_picture_removed(&self, caller: Option<api::Caller>, remove: RemoveFeaturePicture) -> Result<FeaturePictureRemoved, Refusal> {
        self.owner_or_operator_called(caller)?;
        let id = remove.picture.trim();
        let why = remove.why.as_deref().map(str::trim).unwrap_or_default();
        let now = self.now().as_str().to_string();
        let mut store = self.store().lock().await;
        let picture = store.feature_picture(id).map_err(|why| self.ledger_fault(why))?.ok_or_else(|| self.feature_library().picture_unknown(id))?;
        let removed = store.remove_feature_picture(id, &now, why).map_err(|why| self.ledger_fault(why))?;
        let slug = store.features_in(&picture.project).map_err(|why| self.ledger_fault(why))?.into_iter().find(|one| one.id == picture.feature_id).map(|one| one.slug).unwrap_or_default();
        let rule = match removed && !slug.is_empty() {
            true => {
                let about = super::catalog_rules::About { features: vec![slug.clone()], ..Default::default() };
                self.feature_library().rule_kept(&mut store, &picture.project, Some(why), CatalogRuleAct::NotThisFeature, about).map_err(|why| self.ledger_fault(why))?
            }
            false => None,
        };
        let cover = standing(&store, &picture.feature_id).map_err(|why| self.ledger_fault(why))?.into_iter().next().map(|one| one.id);
        Ok(FeaturePictureRemoved { feature: slug, picture: picture.id, cover, rule })
    }

    /// `get_feature_picture`.
    pub(super) async fn feature_picture_bytes(&self, id: String) -> Result<Vec<u8>, Refusal> {
        let picture = self.store().lock().await.feature_picture(id.trim()).map_err(|why| self.ledger_fault(why))?.ok_or_else(|| self.feature_library().picture_unknown(&id))?;
        let path = folder(&self.host().home).join(&picture.file);
        tokio::fs::read(path).await.map_err(|_| self.feature_library().picture_unknown(&id))
    }
}

/// The pictures folder under the support folder of `home`.
pub fn folder(home: &str) -> PathBuf {
    crate::runtime::support_dir(home).join(DIR)
}
