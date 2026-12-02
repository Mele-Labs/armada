//! Which features of a project some typed words are about, read by meaning with the local language model, so a feature is
//! found by what it does and not by its name. Bridge's sentence asks it beside its own match of the words.
//!
//! **It only ever adds.** The model not loaded yet, blank words and any failure all answer an empty list, and the word match
//! Bridge holds stands without it.
//!
//! **Fleet's half.** `fleet_feature_library::meaning` has what needs only the store; what stays here reaches a hosted Session, a model, the forge,
//! a repository or a project's session.

use std::sync::Arc;
use api::Refusal;
use ipc::FeaturesByMeaning;
use crate::daemon::Fleet;

pub use fleet_feature_library::meaning::*;

impl Fleet {
    /// `get_features_by_meaning`.
    pub(super) async fn features_by_meaning(&self, caller: Option<api::Caller>, project: Option<String>, words: String) -> Result<FeaturesByMeaning, Refusal> {
        let (chosen, features) = {
            let store = self.store().lock().await;
            let projects = self.feature_library().projects_asked(&store, project.as_deref(), &self.projects_held(), || caller.and_then(|caller| self.session_holding(&caller)))?;
            // A Job in several projects reads the first that has a library, as `list_features` does.
            let mut chosen = projects[0].clone();
            for one in &projects {
                if store.project_has_features(one).map_err(|why| self.ledger_fault(why))? {
                    chosen = one.clone();
                    break;
                }
            }
            let mut features = Vec::new();
            for feature in store.features_in(&chosen).map_err(|why| self.ledger_fault(why))?.into_iter().filter(|feature| feature.state != store::feature_state::PENDING) {
                let sections = store.feature_sections(&feature.id).map_err(|why| self.ledger_fault(why))?;
                let runs = sections.iter().find(|section| section.section == "runs").map(|section| section.text.as_str());
                features.push((feature.slug.clone(), texts_of(&feature.title, &feature.summary, runs)));
            }
            (chosen, features)
        };
        let none = FeaturesByMeaning { project: chosen.clone(), slugs: Vec::new() };
        let Some(model) = self.language_model().model() else { return Ok(none) };
        let vectors: Arc<Vectors> = self.language_model().feature_vectors();
        let slugs = tokio::task::spawn_blocking(move || nearest(&*model, &vectors, &words, &features)).await.unwrap_or_default();
        Ok(FeaturesByMeaning { project: chosen, slugs })
    }
}
