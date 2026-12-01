//! A plan's paths meeting the plan of a Job on another of his Macs, read from the Job rows each Mac shares with this one
//! (`other_macs`). `armada-hu76.2`. **It tells and holds nothing**: the overlap rides on the plan as `other_macs`, for
//! Bridge to draw.
//!
//! **A Mac asleep past [`ASLEEP_PAST`] is left out**: its rows are the last it sent, and may name work long finished.

use std::collections::BTreeSet;

use ipc::{PlanOverlap, SessionId, SessionRecord, SessionState};
use store::{FromMac, Store};

/// How long a Mac may be asleep, in seconds, before its rows are left out.
pub const ASLEEP_PAST: i64 = 2 * 60 * 60;

/// A live Job another Mac shares: the Mac, and the Job's plan's paths.
struct ElsewhereJob {
    mac: String,
    session_id: String,
    title: String,
    manifest_id: String,
    paths: Vec<String>,
}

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

/// The live Jobs his other Macs share, read from what this Mac keeps of them at `now`, in seconds. A row this build cannot
/// read, a Mac no longer paired or asleep past [`ASLEEP_PAST`], and an ended Job are left out.
fn elsewhere(store: &Store, now: i64) -> Vec<ElsewhereJob> {
    let held = store.held_from_macs(FromMac::Sessions).unwrap_or_default();
    if held.is_empty() {
        return Vec::new();
    }
    let macs = store.paired_macs().unwrap_or_default();
    let mut found = Vec::new();
    for one in held {
        let Some(mac) = macs.iter().find(|mac| mac.id == one.mac) else { continue };
        if mac.asleep_since.is_some_and(|since| now - since > ASLEEP_PAST) {
            continue;
        }
        let Ok(record) = ipc::decode::<SessionRecord>("a Job row from another Mac", one.body.as_bytes()) else { continue };
        if record.state == SessionState::Ended {
            continue;
        }
        let paths: BTreeSet<String> = record.plan.iter().flat_map(|plan| plan.groups.iter().flat_map(|group| group.paths.iter().cloned())).collect();
        found.push(ElsewhereJob {
            mac: mac.id.clone(),
            session_id: record.id.as_str().to_string(),
            title: record.title.clone().unwrap_or_else(|| record.id.as_str().to_string()),
            manifest_id: record.manifest_id.as_ref().map(|id| id.as_str().to_string()).unwrap_or_default(),
            paths: paths.into_iter().collect(),
        });
    }
    found
}

/// The Jobs on his other Macs, in `manifest`, whose plans meet `paths`, a plan's own, at `now` in seconds.
pub fn plan_overlap(store: &Store, manifest: &str, paths: &[String], now: i64) -> Vec<PlanOverlap> {
    if paths.is_empty() {
        return Vec::new();
    }
    elsewhere(store, now)
        .into_iter()
        .filter(|one| one.manifest_id == manifest)
        .filter_map(|one| {
            let met = shared_paths(paths, &one.paths);
            (!met.is_empty()).then(|| PlanOverlap { mac: one.mac, session_id: SessionId::carried(&one.session_id), title: one.title, paths: met })
        })
        .collect()
}
