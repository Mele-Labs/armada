//! `get_session_branch_patch`: a Job's worktree against where its branch met the base, for its
//! Changes tab before any pull request exists. The same patch the judge reads of a Job
//! (`judge_content::judge_diff`): commits, uncommitted and untracked writes alike.

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct, Worktree};
use api::Refusal;
use ipc::{ManifestId, SessionBranchPatch, SessionId, WireError};

use crate::catching_up::cut_to;
use crate::daemon::Fleet;

/// The Job holds no worktree now. A 409.
const NO_WORKTREE: &str = "fleet.session_no_worktree";
/// Git would not print the change. A 500.
const UNREAD: &str = "fleet.session_branch_patch_unread";

/// The most lines of a branch's patch answered. Bridge draws each file to its own bound, so this
/// only keeps one answer from carrying a generated tree whole.
const BRANCH_PATCH_LINES: usize = 20_000;
/// The most bytes of it.
const BRANCH_PATCH_BYTES: usize = 2 * 1024 * 1024;

impl<H, V, W> Fleet<H, V, W>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    pub(crate) async fn branch_patch_served(&self, id: SessionId) -> Result<SessionBranchPatch, Refusal> {
        let (session, hosting) = self.session_and_hosting(id.as_str()).await?;
        let raised = |code: &'static str, said: String| WireError::raised(code, said, self.run_id());
        let Some(branch) = hosting.lease_branch.clone() else {
            return Err(Refusal::IllegalMove(raised(NO_WORKTREE, format!("job {} holds no worktree", id.as_str()))));
        };
        // A Job in a folder with no Manifest is read with no base, as the judge reads it.
        let served = match hosting.manifest_id.is_empty() {
            true => None,
            false => self.served_named(Some(&ManifestId::carried(&hosting.manifest_id))).ok(),
        };
        let base = served.as_ref().and_then(|served| served.manifest().base());
        let worktree = self.based(base, Worktree::at(session.cwd.clone(), branch.clone()));
        let patch = self.work().patch(&worktree).map_err(|why| Refusal::Fault(raised(UNREAD, format!("the diff of {branch} would not read: {why}"))))?;
        let (patch, cut) = cut_to(patch.as_str().to_string(), BRANCH_PATCH_LINES, BRANCH_PATCH_BYTES);
        Ok(SessionBranchPatch { branch, patch, cut })
    }
}
