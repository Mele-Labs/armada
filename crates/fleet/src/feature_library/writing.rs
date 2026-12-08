//! What a Job writes into the library, and what a project's session seeds: Fleet's half. `fleet_feature_library::writing` keeps the sections and the
//! features; what stays here is placing the call in a Job, the commit its checkout stands at, and filing its writes first.

use api::Refusal;
use ipc::{FeatureSectionsWritten, FeaturesUpserted, UpsertFeatures, WriteFeatureSections};

use crate::clashing::Who;
use crate::daemon::Fleet;


impl Fleet {
    /// The commit the Job's checkout stands at, empty where it has none or git would not say.
    pub(super) async fn commit_of_job(&self, job: &str) -> String {
        let Some(standing) = self.writing_in(&Who::Session(job.to_string())).await else {
            return String::new();
        };
        let Some(worktree) = standing.worktrees.first().cloned() else {
            return String::new();
        };
        tokio::task::spawn_blocking(move || adapters::feature_commits::head(&worktree)).await.ok().flatten().unwrap_or_default()
    }

    /// `write_feature_sections`.
    pub(super) async fn feature_sections_written(&self, caller: Option<api::Caller>, write: WriteFeatureSections) -> Result<FeatureSectionsWritten, Refusal> {
        let job = self.waiting_session(caller.clone(), write.session_id.as_ref())?;
        self.feature_library().sections_checked(&write)?;
        self.feature_writes_filed().await;
        let commit = self.commit_of_job(&job).await;
        self.feature_library().feature_sections_written(&job, write, commit, &self.projects_held(), |job| self.closed(job)).await
    }

    /// `upsert_features`, and a seed through it. **Nothing is kept unless every feature names an area**, one of the call's
    /// or one already kept, **and is code in a repository the project holds**.
    pub(super) async fn features_upserted(&self, upsert: UpsertFeatures) -> Result<FeaturesUpserted, Refusal> {
        self.features_belong(&upsert).await?;
        self.feature_library().features_upserted(upsert, async || self.feature_writes_refiled().await).await
    }
}
