//! A plan's paths meeting the plan of a Job on another of his Macs, read from the Job rows each Mac shares with this one
//! (`other_macs`). `armada-hu76.2`. **It tells and holds nothing**: the overlap rides on the plan as `other_macs`, for
//! Bridge to draw.
//!
//! **A Mac asleep past [`ASLEEP_PAST`] is left out**: its rows are the last it sent, and may name work long finished.

use std::collections::BTreeSet;

use ipc::{PlanOverlap, SessionId, SessionState};
use serde::Deserialize;
use store::{FromMac, Store};

/// How long a Mac may be asleep, in seconds, before its rows are left out.
pub const ASLEEP_PAST: i64 = 2 * 60 * 60;

/// Each of `ours` that meets one of `theirs`, the more exact of the two named.
pub fn shared_paths(ours: &[String], theirs: &[String]) -> Vec<String> {
    let mut shared = BTreeSet::new();
    for one in ours {
        for other in theirs {
            if let Some(met) = met(one, other) {
                shared.insert(met.to_string());
            }
        }
    }
    shared.into_iter().collect()
}

/// Where two paths meet: the same file, a file under a folder the other names, or under a pattern's
/// fixed start. The longer of the two, which names the place more exactly.
fn met<'a>(one: &'a str, other: &'a str) -> Option<&'a str> {
    let (a, b) = (fixed(one), fixed(other));
    if a.0.is_empty() || b.0.is_empty() {
        return None;
    }
    let under = |path: (&str, bool), place: (&str, bool)| {
        path.0 == place.0 || (place.1 && path.0.starts_with(place.0)) || (path.0.starts_with(place.0) && path.0[place.0.len()..].starts_with('/'))
    };
    if under(a, b) {
        Some(one)
    } else if under(b, a) {
        Some(other)
    } else {
        None
    }
}

/// A path up to its first pattern character, without a leading `./` or a trailing `/`, and whether it was a pattern.
fn fixed(path: &str) -> (&str, bool) {
    let path = path.trim().trim_start_matches("./");
    match path.find(['*', '?', '[', '{']) {
        Some(at) => (&path[..at], true),
        None => (path.trim_end_matches('/'), false),
    }
}

/// A live Job another Mac shares, as a plan is weighed against it: its plan's paths.
pub struct SharedPlan {
    mac: String,
    session_id: String,
    title: String,
    manifest_id: String,
    paths: Vec<String>,
}

/// What a plan is weighed on in a row another Mac shares. The rest, its attachments above all, is skipped
/// unread: a list read every row whole for each planned Job it drew, megabytes under the store lock.
#[derive(Deserialize)]
struct PlanRow {
    id: String,
    #[serde(default)]
    title: Option<String>,
    state: SessionState,
    #[serde(default)]
    manifest_id: Option<String>,
    #[serde(default)]
    plan: Option<PlanPaths>,
}

#[derive(Deserialize)]
struct PlanPaths {
    #[serde(default)]
    groups: Vec<GroupPaths>,
}

#[derive(Deserialize)]
struct GroupPaths {
    #[serde(default)]
    paths: Vec<String>,
}

/// The live, planned Jobs his other Macs share, at `now` in seconds. A row this build cannot read, a Mac no longer
/// paired or asleep past [`ASLEEP_PAST`], and an ended Job are left out.
pub fn shared_plans(store: &Store, now: i64) -> Vec<SharedPlan> {
    let held = store.held_from_macs(FromMac::Sessions).unwrap_or_default();
    if held.is_empty() {
        return Vec::new();
    }
    let macs = store.paired_macs().unwrap_or_default();
    held.into_iter()
        .filter_map(|one| {
            let mac = macs.iter().find(|mac| mac.id == one.mac)?;
            if mac.asleep_since.is_some_and(|since| now - since > ASLEEP_PAST) {
                return None;
            }
            let row = ipc::decode::<PlanRow>("a Job row's plan from another Mac", one.body.as_bytes()).ok()?;
            let paths: BTreeSet<String> = row.plan?.groups.into_iter().flat_map(|group| group.paths).collect();
            (row.state != SessionState::Ended && !paths.is_empty()).then(|| SharedPlan {
                mac: one.mac,
                title: row.title.unwrap_or_else(|| row.id.clone()),
                session_id: row.id,
                manifest_id: row.manifest_id.unwrap_or_default(),
                paths: paths.into_iter().collect(),
            })
        })
        .collect()
}

/// The Jobs on his other Macs, in `manifest`, whose plans in `shared` meet `paths`, a plan's own.
pub fn plan_overlap(shared: &[SharedPlan], manifest: &str, paths: &[String]) -> Vec<PlanOverlap> {
    shared
        .iter()
        .filter(|one| one.manifest_id == manifest)
        .filter_map(|one| {
            let met = shared_paths(paths, &one.paths);
            (!met.is_empty()).then(|| PlanOverlap { mac: one.mac.clone(), session_id: SessionId::carried(&one.session_id), title: one.title.clone(), paths: met })
        })
        .collect()
}
