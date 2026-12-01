//! The owner's answer to a proposal to retire a feature. `docs/concepts/feature-catalog.md`, *Librarian*.
//!
//! **Only a feature the librarian proposed for Retire is answered**, so Fleet's proposal stays the one way in. Retire takes
//! the feature out of the catalog and leaves its links where they are. Keep holds until a later check finds other evidence.

use api::Refusal;
use ipc::{AnswerRetire, RetireAnswered, WireError};
use store::upkeep_kind;

use super::reading::Loaded;
use crate::Library;

/// A feature the librarian has not proposed for Retire.
const NOT_PROPOSED: &str = "fleet.retire_not_proposed";

impl Library {
    /// `answer_retire`. **Nothing is kept on a refusal.**
    pub async fn retire_answered(&self, answer: AnswerRetire) -> Result<RetireAnswered, Refusal> {
        let (project, slug) = (answer.project.trim().to_string(), answer.slug.trim().to_string());
        let at = self.ctx.now().as_str().to_string();
        let mut store = self.ctx.store().lock().await;
        let loaded = Loaded::read(&store, &project).map_err(|why| self.ctx.unwritten(why))?;
        let feature = loaded.feature_named(&slug).ok_or_else(|| self.feature_unknown(&slug))?.slug.clone();
        let proposed = store.upkeep_in(&project).map_err(|why| self.ctx.unwritten(why))?.iter().any(|mark| mark.slug == feature && mark.kind != upkeep_kind::PLANNED);
        if !proposed {
            return Err(Refusal::IllegalMove(WireError::raised(NOT_PROPOSED, format!("the librarian has not proposed to retire `{feature}`"), self.ctx.run_id())));
        }
        if answer.retire {
            store.retire_feature(&project, &feature).map_err(|why| self.ctx.unwritten(why))?;
        } else {
            store.keep_retire_proposal(&project, &feature, &at).map_err(|why| self.ctx.unwritten(why))?;
        }
        Ok(RetireAnswered { project, slug: feature, retired: answer.retire })
    }
}
