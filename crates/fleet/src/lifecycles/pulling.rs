//! The pull request a rule reads or acts on, and the files it changes as the forge says. One way for the
//! three that need it: a `changes` condition ([`super::ruling`]), review tools ([`super::reviewing`]) and
//! judges ([`super::judges`]).

use store::{AttachmentState, Holder, KeptAttachment, KeptRuleAct, Store, WriteError};

use super::keeping::PULL_REQUEST;
use crate::daemon::Fleet;

/// The pull requests the Job holds and has not given back, in the order it took them on.
pub(super) fn pulls_held(store: &Store, job: &str) -> Result<Vec<KeptAttachment>, WriteError> {
    Ok(store
        .attachments_of(&Holder::session(job))?
        .into_iter()
        .filter(|one| one.kind == crate::pull_requesting::PR && one.state != AttachmentState::GivenBack)
        .collect())
}

/// The latest pull request of `held` the forge numbers.
pub(super) fn latest_of(held: &[KeptAttachment]) -> Option<u64> {
    held.iter().rev().find_map(|one| one.target.parse::<u64>().ok())
}

/// The pull request a rule's act is for: the one it is done to, else the one whose entering set it off, else
/// the pull request the Job holds, the latest if it holds several.
pub(super) fn number_of(row: &KeptRuleAct, held: &[KeptAttachment]) -> Option<u64> {
    let named = row.on.iter().chain(row.entered.iter()).find(|(lifecycle, _)| lifecycle == PULL_REQUEST).map(|(_, key)| key.as_str());
    named.and_then(|key| key.trim_start_matches('#').parse::<u64>().ok()).or_else(|| latest_of(held))
}

impl Fleet {
    /// The paths pull request `number` of the repository `manifest` changes, from the repository root.
    /// `Err` says why the forge was not asked or would not answer.
    pub(super) async fn pull_request_files(&self, manifest: &str, number: u64) -> Result<Vec<String>, String> {
        let served = self.repositories().serving(manifest).ok_or("the Job is in no repository this Fleet serves")?;
        let root = served.root().to_string();
        self.forge_asked(&root, move |vcs: &dyn crate::VersionControl, root: &str| vcs.pull_request_diff(root, &number.to_string()))
            .await
            .map(|diff| diff.files)
            .ok_or_else(|| format!("the forge would not give the files of pull request {number}"))
    }
}
