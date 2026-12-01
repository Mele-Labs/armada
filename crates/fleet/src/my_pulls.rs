//! Whose pull requests Fleet watches. `docs/concepts/fleet.md`, *Whose pull requests Fleet reads*.
//!
//! **Mine is the author's login being one of two**: the account the repository claims as
//! (`SigningIn::profile_for`) or the one the forge's command line is signed in as on this machine.
//! Case does not matter. **Where neither is known every pull request is mine**, and so is one whose forge named no author, because a rule that cannot be read must not go quiet.


use crate::daemon::Fleet;

pub use fleet_context::Mine;

impl Fleet {
    /// Who the repository at `root`'s pull requests are mine by.
    pub async fn mine_in(&self, root: &str) -> Mine {
        let (project, signing, at) = (self.project_login_of_root(root), self.signing_in().clone(), root.to_string());
        let signed = tokio::task::spawn_blocking(move || signing.profile_for(&at, project).map(|bound| bound.login))
        .await
        .ok()
        .flatten();
        Mine::of([signed, self.local_login(root).await])
    }

    /// The forge command line's login, **asked until it answers and then kept**: a signed-out `gh`
    /// is asked again at the next reading, and a signed-in one never twice.
    async fn local_login(&self, root: &str) -> Option<String> {
        if let Some(kept) = self.sweeping().lock().await.local_login.clone() {
            return Some(kept);
        }
        let asked = self.forge_asked(root, |vcs: &dyn crate::VersionControl, root: &str| vcs.forge_login(root)).await;
        if let Some(login) = &asked {
            self.sweeping().lock().await.local_login = Some(login.clone());
        }
        asked
    }
}
