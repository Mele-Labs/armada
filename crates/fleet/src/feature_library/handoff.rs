//! Handing a Job the pages of the features it works in, by mechanism and once: Fleet's half. `fleet_feature_library::handoff` keeps what
//! was handed and reads each page; what stays here is reading the slugs a brief names, which `adapters` knows, filing the Job's writes
//! first, and whose pull requests are the person's.

use api::Refusal;
use ipc::{FeaturesHandedOver, HandOverFeatures};

use crate::daemon::Fleet;


/// The slugs a brief names: `Feature:` lines and backticked words, in the order written, each once.
pub fn named_in(brief: &str) -> Vec<String> {
    let mut named = adapters::feature_commits::feature_lines_in(brief);
    for slug in adapters::feature_commits::backticked_slugs_in(brief) {
        if !named.contains(&slug) {
            named.push(slug);
        }
    }
    named
}

impl Fleet {
    /// `hand_over_features`. **Quiet where there is nothing to hand**: a Job Fleet does not know, an ended one and a project
    /// with no library answer an empty text and keep nothing.
    pub(super) async fn features_handed_over(&self, hand: HandOverFeatures) -> Result<FeaturesHandedOver, Refusal> {
        // `features.featureCatalog` off: nothing is owed, and nothing is kept as handed, so a page is owed again once it is on.
        if !self.feature_catalog_on() {
            return Ok(FeaturesHandedOver { features: Vec::new(), text: String::new() });
        }
        self.feature_library()
            .features_handed_over(hand, &self.projects_held(), named_in, async || self.feature_writes_filed().await, async || self.owner_logins().await)
            .await
    }
}
