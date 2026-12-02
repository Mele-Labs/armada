//! What a Job owes the feature library as it ends. **A Job that has pushed work owes a section of each feature its
//! commits named in a `Feature:` line that it has not written since it started**, and the done card names each as a
//! row. A feature whose files it changed without naming it is owed nothing. A Job whose commits named none owes
//! nothing, and neither does one with nothing pushed.

use std::collections::BTreeSet;

use ipc::FeatureSectionKind;
use store::{feature_gist_by, feature_link_kind, Holder, SessionState, Store, WriteError};

use super::consulting::READ;

/// The ledger's kind for a pull request a Session holds. Fleet's `pull_requesting::PR` is this one.
pub const PR_KIND: &str = "pr";

/// For each feature the Job's commits named, the sections it has not written since it started, in a page's order.
/// A feature the Job wrote every section of is not listed.
pub fn owed_by(store: &Store, job: &str) -> Result<Vec<(String, Vec<FeatureSectionKind>)>, WriteError> {
    let Some(session) = store.session(job)? else {
        return Ok(Vec::new());
    };
    // Only what its commits name: files it changed under another feature link the Job there but owe nothing.
    let mut features: BTreeSet<String> = store.feature_ids_named_by_job(job)?.into_iter().collect();
    features.extend(store.feature_links_of_job(job, feature_link_kind::COMMIT)?.into_iter().map(|link| link.feature_id));
    let mut owed = Vec::new();
    for id in features {
        let Some(feature) = store.feature_by_id(&id)? else {
            continue;
        };
        // Approving a plan is not consent to change a Job already running: only a Job started once the feature was in
        // the catalog owes it.
        if feature.added_at.as_str() > session.started_at.as_str() {
            continue;
        }
        let written: BTreeSet<String> = store
            .feature_sections(&id)?
            .into_iter()
            .filter(|section| section.job == job && section.written_at.as_str() >= session.started_at.as_str())
            .map(|section| section.section)
            .collect();
        let missing: Vec<FeatureSectionKind> = FeatureSectionKind::ALL.into_iter().filter(|kind| !written.contains(kind.name())).collect();
        if !missing.is_empty() {
            owed.push((feature.slug, missing));
        }
    }
    Ok(owed)
}

/// The most docs named as welcome a gist, so a Job that read forty pages is not handed forty lines.
const MOST_GISTS_ASKED: usize = 8;

/// A doc or ticket this Job read that is linked under a feature it owes, and has no gist of its own: the feature's slug,
/// the address it was read by and its title. Each address once, under the first feature that holds it, at most eight.
pub fn gists_welcome(store: &Store, job: &str, owed: &[(String, Vec<FeatureSectionKind>)]) -> Result<Vec<(String, String, String)>, WriteError> {
    let mut named: Vec<(String, String, String)> = Vec::new();
    for kind in [feature_link_kind::DOC, feature_link_kind::TICKET] {
        for link in store.feature_links_of_job(job, kind)? {
            if link.via != READ || link.gist_by == feature_gist_by::JOB || named.iter().any(|(_, target, _)| *target == link.target) {
                continue;
            }
            let Some(feature) = store.feature_by_id(&link.feature_id)? else {
                continue;
            };
            if owed.iter().any(|(slug, _)| *slug == feature.slug) {
                named.push((feature.slug, link.target, link.title));
            }
        }
    }
    named.truncate(MOST_GISTS_ASKED);
    Ok(named)
}

/// The features the Job owes sections of as it claims done, each with the sections owed. Empty where nothing is
/// owed, the Job pushed nothing, or it has ended: the person's End job never asks.
pub fn sections_owed(store: &Store, job: &str) -> Result<Vec<(String, Vec<FeatureSectionKind>)>, WriteError> {
    let Some(session) = store.session(job)? else {
        return Ok(Vec::new());
    };
    if session.state == SessionState::Ended {
        return Ok(Vec::new());
    }
    let pushed = store.attachments_of(&Holder::session(job))?.iter().any(|one| one.kind == PR_KIND);
    if !pushed {
        return Ok(Vec::new());
    }
    owed_by(store, job)
}
