//! What the owner settled in a Job, filed for the feature pages: Fleet's half. `fleet_feature_library::deciding` keeps each answer; what stays
//! here is reading an artifact's parts, which only Fleet can.

use std::collections::BTreeMap;

use store::Store;

use crate::daemon::Fleet;
use crate::session_host::artifact_parts::stored;

pub use fleet_feature_library::deciding::*;

impl Fleet {
    /// Every answer an artifact's detail holds, kept. Called wherever an artifact is reported, so each place that settles
    /// a sketch, a page or a part is heard once.
    pub fn artifact_decided(&self, store: &mut Store, job: &str, target: &str, detail: &BTreeMap<String, String>, now: &str) {
        self.feature_library().artifact_decided(store, job, target, detail, now, &stored(detail));
    }
}
