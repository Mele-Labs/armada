//! The librarian's `gists` part: a one-line gist for a linked doc that has none. `docs/concepts/feature-catalog.md`,
//! *Librarian*.
//!
//! **The model only fills gaps.** A Job's own words and the doc's first sentence say it for free, so a doc is sent only
//! where no read link of it says anything, and the doc is a file of the project's repository. Up to ten docs go in one
//! call, the oldest links first, thirty docs a run, and each call is spent from the night's share
//! (`features.librarianModelShare`). The small model that sorts his messages (`models.dispute`) answers one line a number.
//!
//! **Fleet's half.** `fleet_feature_library::librarian_gists` has what needs only the store; what stays here reaches a hosted Session, a model, the forge,
//! a repository or a project's session.

use store::WriteError;
use crate::daemon::Fleet;

pub use fleet_feature_library::librarian_gists::*;

impl Fleet {
    /// The part for `project`: each batch of docs that lack a gist asked once while `calls_left` allows a call. A doc
    /// the model gave no line for is left as it was.
    pub(super) async fn gist_docs(&self, project: &str, calls_left: u32) -> Result<Gisted, WriteError> {
        let targets = lacking(&*self.store().lock().await, project)?;
        let lacking = targets.len();
        let roots = self.seed_roots(project).unwrap_or_default();
        let found = tokio::task::spawn_blocking(move || openings(&roots, &targets)).await.unwrap_or_default();
        let mut done = Gisted { lacking, found: found.len(), ..Gisted::default() };
        for batch in found.chunks(PER_CALL) {
            if done.calls >= calls_left {
                done.left += batch.len();
                continue;
            }
            done.calls += 1;
            let reply = match self.story_asked(&question(batch)).await {
                Ok(reply) => reply,
                Err(why) => {
                    eprintln!("fleet: the librarian's gists for project {project} were not written: {why}");
                    continue;
                }
            };
            let mut store = self.store().lock().await;
            for (number, gist) in gists_of(&reply, batch.len()) {
                if store.keep_feature_librarian_gist(project, &batch[number - 1].target, &gist)? > 0 {
                    done.wrote += 1;
                }
            }
        }
        Ok(done)
    }
}
