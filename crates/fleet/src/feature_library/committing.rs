//! A commit names the feature it serves: Fleet's half. `fleet_feature_library::committing` holds the rule and what a refusal says;
//! what stays here is reading the `Feature:` lines off the command, which `adapters` knows.

use api::Refusal;
use ipc::{CheckCommitFeature, CommitFeatureChecked};

use crate::daemon::Fleet;

pub use fleet_feature_library::committing::*;

impl Fleet {
    /// `check_commit_feature`.
    pub(super) async fn commit_feature_checked(&self, check: CheckCommitFeature) -> Result<CommitFeatureChecked, Refusal> {
        self.commit_words_flagged(&check).await;
        if !gives_message(&check.command) {
            return Ok(CommitFeatureChecked { allowed: true, says: String::new(), features: Vec::new() });
        }
        let named = adapters::feature_commits::feature_lines_in(&check.command);
        self.feature_library().commit_feature_checked(check, named, &self.projects_held()).await
    }
}
