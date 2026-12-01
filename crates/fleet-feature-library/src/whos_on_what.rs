//! Who is on what: the open pull requests of the Reviews lists, teammates' included, each kept with its author and the
//! files it changes, and the files mapped to the features that own them. `docs/concepts/feature-catalog.md`,
//! *Who's on what*.

use std::cmp::Reverse;

use fleet_context::Mine;
use store::{KeptFeature, Store};

use crate::reading::Loaded;

/// The most pull requests a feature's brief names as open elsewhere.
const MOST_ELSEWHERE: usize = 5;

/// The lines of a feature's brief for each open pull request of somebody else that changes a file the feature owns,
/// newest first. **None where the owner's own login is not known**, since then nobody can be called a teammate.
pub fn elsewhere_of(store: &Store, loaded: &Loaded, feature: &KeptFeature, mine: &Mine) -> Vec<String> {
    if mine.login().is_none() {
        return Vec::new();
    }
    let Ok(mut pulls) = store.open_pulls_kept() else { return Vec::new() };
    pulls.retain(|pull| !mine.knows(Some(&pull.author)) && pull.files.iter().any(|file| loaded.map.feature_owns(&feature.id, Some(&pull.manifest_id), file)));
    pulls.sort_by_key(|pull| Reverse(pull.number));
    pulls
        .into_iter()
        .take(MOST_ELSEWHERE)
        .map(|pull| format!("Open elsewhere: #{} \"{}\" by {} touches this feature.", pull.number, pull.title, pull.author))
        .collect()
}
