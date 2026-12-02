//! A project's glossary: Fleet's half. `fleet_feature_library::glossary` reads it and files a flag; what stays here is placing a call in a
//! project, filing the Job's writes first, and reading the `Feature:` lines off a commit, which `adapters` knows.

use api::Refusal;
use ipc::{CheckCommitFeature, Glossary};

use crate::daemon::Fleet;


impl Fleet {
    /// `get_glossary`.
    pub(super) async fn glossary_read(&self, caller: Option<api::Caller>, project: Option<String>) -> Result<Glossary, Refusal> {
        let store = self.store().lock().await;
        let projects = self.feature_library().projects_asked(&store, project.as_deref(), &self.projects_held(), || caller.and_then(|caller| self.session_holding(&caller)))?;
        self.feature_library().glossary_of(&store, &projects)
    }

    /// A commit a Job is about to make, read for the words its project's glossary says not to use. **A flag, never a
    /// refusal**: what is found is filed as a `glossary_flag` link on each feature the Job is on, naming the word, the
    /// term to use and the Job, and nothing here can fail the commit.
    pub(super) async fn commit_words_flagged(&self, check: &CheckCommitFeature) {
        let found = self.feature_library().commit_words_found(check, &self.projects_held()).await;
        if found.is_empty() {
            return;
        }
        self.feature_writes_filed().await;
        let named = adapters::feature_commits::feature_lines_in(&check.command);
        self.feature_library().commit_words_filed(check, &named, found).await;
    }
}
