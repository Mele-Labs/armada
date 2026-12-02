//! The issues he might pick up and the pull requests he might be interested in: each mapped to the features it touches
//! and ranked by how many of the owner's Jobs worked on those features lately. `docs/concepts/feature-catalog.md`,
//! *Ranking the issues he might pick up*.
//!
//! **No model and no forge call of its own.** The issue lists are the ones the tracker was last read for, the pull
//! requests are the ones the review lists left with their files, and the Jobs are what the library recorded. The first
//! half of this file needs no Fleet: what a row matches, which Jobs count, and the order the rows go in.

use std::collections::{BTreeMap, BTreeSet};

use core_model::Timestamp;
use ipc::{MatchedBy, MatchedFeature, RankedIssue, RankedPull};
use store::{feature_state, KeptFeature, KeptOpenPull};

use super::mapping::FeatureMap;

/// How far back a Job counts, in days.
pub const DAYS: u32 = 30;
pub const DAY_MS: i64 = 86_400_000;

/// The Jobs that filed a file under each feature within [`DAYS`] of `now` (epoch milliseconds), by feature id. A time that
/// does not read counts for nothing, so a row Fleet cannot date never lifts a feature.
pub fn recent_jobs(times: &[(String, String, String)], now: i64) -> BTreeMap<String, BTreeSet<String>> {
    let since = now - i64::from(DAYS) * DAY_MS;
    let mut recent: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (feature, job, last_at) in times {
        if Timestamp::from_rfc3339(last_at.as_str()).epoch_millis().is_some_and(|at| at >= since) {
            recent.entry(feature.clone()).or_default().insert(job.clone());
        }
    }
    recent
}

/// What a row is matched against.
pub struct Ground<'a> {
    pub map: &'a FeatureMap,
    /// The Jobs that filed a file under each feature in the window, by feature id.
    pub recent: &'a BTreeMap<String, BTreeSet<String>>,
    /// The project's open pull requests, with their files.
    pub pulls: &'a [KeptOpenPull],
}

/// The matches of one row as they build up, by feature id.
#[derive(Default)]
pub struct Matches<'a>(BTreeMap<&'a str, (&'a KeptFeature, BTreeSet<MatchedBy>)>);

impl<'a> Matches<'a> {
    fn add(&mut self, feature: &'a KeptFeature, by: MatchedBy) {
        self.0.entry(feature.id.as_str()).or_insert_with(|| (feature, BTreeSet::new())).1.insert(by);
    }

    /// The matched features, the most Jobs first and then by title, and the Jobs across them each counted once.
    fn settle(self, recent: &BTreeMap<String, BTreeSet<String>>) -> (Vec<MatchedFeature>, u32) {
        let mut jobs: BTreeSet<&str> = BTreeSet::new();
        let mut found: Vec<MatchedFeature> = self
            .0
            .into_values()
            .map(|(feature, by)| {
                let here = recent.get(&feature.id);
                jobs.extend(here.into_iter().flatten().map(String::as_str));
                MatchedFeature {
                    slug: feature.slug.clone(),
                    title: feature.title.clone(),
                    by: by.into_iter().collect(),
                    jobs: here.map_or(0, |here| u32::try_from(here.len()).unwrap_or(u32::MAX)),
                }
            })
            .collect();
        found.sort_by(|a, b| b.jobs.cmp(&a.jobs).then_with(|| a.title.cmp(&b.title)).then_with(|| a.slug.cmp(&b.slug)));
        (found, u32::try_from(jobs.len()).unwrap_or(u32::MAX))
    }
}

/// `text` with its case and separators taken off, so `Project-Dashboard` and `project dashboard` read alike.
pub fn plain(text: &str) -> String {
    text.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_lowercase).collect::<Vec<_>>().join(" ")
}

/// Whether `name` stands in `text` as whole words, both being [`plain`].
pub fn names(text: &str, name: &str) -> bool {
    !name.is_empty() && format!(" {text} ").contains(&format!(" {name} "))
}

/// Whether `title` names the issue `reference`, as `#123` or `ABC-123` does: whole, so `#12` is not in `#123`.
pub fn mentions(title: &str, reference: &str) -> bool {
    let (title, reference) = (title.to_lowercase(), reference.trim().to_lowercase());
    if reference.is_empty() {
        return false;
    }
    let word = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
    title.match_indices(&reference).any(|(at, found)| {
        let before = title[..at].chars().next_back();
        let after = title[at + found.len()..].chars().next();
        before.is_none_or(|c| !word(c)) && after.is_none_or(|c| !word(c))
    })
}

pub fn live(feature: &&KeptFeature) -> bool {
    feature.state != feature_state::PENDING
}

impl Ground<'_> {
    /// The features an issue matches: by the files of an open pull request that names it, a label and its own title.
    /// `manifest` is the repository it was listed from, and a pull request of another repository does not name it.
    pub fn issue(&self, manifest: Option<&str>, issue: &ipc::TrackedIssue) -> (Vec<MatchedFeature>, u32) {
        let mut found = Matches::default();
        for pull in self.pulls.iter().filter(|pull| manifest.is_none_or(|one| one == pull.manifest_id) && mentions(&pull.title, &issue.reference)) {
            for file in &pull.files {
                for owner in self.map.owners(Some(&pull.manifest_id), file).into_iter().filter(|owner| live(&owner.feature)) {
                    found.add(owner.feature, MatchedBy::PullRequestFiles);
                }
            }
        }
        let labels: Vec<String> = issue.labels.iter().map(|label| plain(label)).collect();
        let title = plain(&issue.title);
        for feature in self.map.features().iter().filter(live) {
            let (slug, area) = (plain(&feature.slug), plain(&feature.area));
            if labels.iter().any(|label| *label == slug || *label == area) {
                found.add(feature, MatchedBy::Label);
            }
            if names(&title, &slug) || names(&title, &plain(&feature.title)) {
                found.add(feature, MatchedBy::Title);
            }
        }
        found.settle(self.recent)
    }

    /// The features a pull request's own files fall in.
    pub fn pull(&self, pull: &KeptOpenPull) -> (Vec<MatchedFeature>, u32) {
        let mut found = Matches::default();
        for file in &pull.files {
            for owner in self.map.owners(Some(&pull.manifest_id), file).into_iter().filter(|owner| live(&owner.feature)) {
                found.add(owner.feature, MatchedBy::Files);
            }
        }
        found.settle(self.recent)
    }
}

/// The order of the issues: those that matched a feature before those that matched none, then the most Jobs, then the
/// newest, then the reference so the order never wobbles.
pub fn order_issues(rows: &mut [RankedIssue]) {
    rows.sort_by(|a, b| {
        a.features
            .is_empty()
            .cmp(&b.features.is_empty())
            .then_with(|| b.jobs.cmp(&a.jobs))
            .then_with(|| b.issue.updated_at.as_str().cmp(a.issue.updated_at.as_str()))
            .then_with(|| a.issue.reference.cmp(&b.issue.reference))
    });
}

/// The order of the pull requests: those that matched a feature first, then the most Jobs, then the newest number.
pub fn order_pulls(rows: &mut [RankedPull]) {
    rows.sort_by(|a, b| {
        a.features.is_empty().cmp(&b.features.is_empty()).then_with(|| b.jobs.cmp(&a.jobs)).then_with(|| b.number.cmp(&a.number))
    });
}

/// An issue he might pick up: open, assigned to nobody, held by no Job and closed by no pull request.
pub fn pickable(issue: &ipc::TrackedIssue) -> bool {
    issue.state == ipc::IssueState::Open && issue.assignees.is_empty() && issue.holders.is_empty() && !issue.linked_pull_request
}

