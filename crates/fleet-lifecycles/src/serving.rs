//! What a Job holds, as the wire spells it: the label a person reads an instance by, the rules a Job
//! froze, and the rules that apply to a repository. Fleet's `Lifecycles` serving is `crate::lifecycles::serving`.

use std::path::Path;

use core_model::{InstanceRef};
use ipc::AppliedRule;
use store::Store;

use super::kinds::{JOB, PULL_REQUEST};
use super::wire;

/// What a person reads for an instance: the ticket's key, `PR #812`, the Job's title. **A Job with
/// no title, or none Fleet holds, is its id**, and nothing is made up in its place.
pub fn label_of(store: &Store, subject: &InstanceRef) -> String {
    match subject.lifecycle().as_str() {
        PULL_REQUEST => format!("PR #{}", subject.key()),
        JOB => store
            .session(subject.key())
            .ok()
            .flatten()
            .and_then(|kept| kept.title)
            .filter(|title| !title.trim().is_empty())
            .unwrap_or_else(|| subject.key().to_string()),
        _ => subject.key().to_string(),
    }
}

/// The rules `session` froze, as the file each was read from says them. **Where it was kept is read from the
/// path**: a file under a repository's `.armada` is the repository's, and any other is Kit's. **Each act
/// reads under the autonomy the copy froze**, the defaults the Job plans with.
pub fn copy_rules(store: &Store, session: &str) -> Vec<AppliedRule> {
    let Some(copy) = store.job_copy_of(session).ok().flatten() else { return Vec::new() };
    let defaults = super::copying::frozen_defaults(&copy.autonomy);
    copy.pieces
        .iter()
        .filter(|piece| piece.kind == store::PieceKind::Rule)
        .filter_map(|piece| {
            let rule = config::parse_rule(Path::new(&piece.path), &piece.text).ok()?;
            let source = if piece.path.contains("/.armada/") { "repository" } else { "kit" };
            let reach = match rule.scope() {
                core_model::LifecycleScope::Everywhere => "everywhere",
                core_model::LifecycleScope::Within(_) => "repository",
            };
            Some(AppliedRule {
                rule: wire::rule_under(&rule, &defaults),
                kept: ipc::PieceKept {
                    rank: ipc::PieceRank { reach: reach.to_string(), source: source.to_string(), home: false },
                    path: Some(piece.path.clone()),
                    overridden_by: None,
                    hides: None,
                },
            })
        })
        .collect()
}

/// The rules of `applying` as the wire spells them, each under the autonomy `defaults` lay for its acts.
pub fn applied_rules(applying: &config::Rules, defaults: &core_model::rule::AutonomyDefaults) -> Vec<AppliedRule> {
    applying
        .files()
        .iter()
        .map(|file| AppliedRule {
            rule: wire::rule_under(file.rule(), defaults),
            kept: wire::kept(file.rank(), Some(file.path()), file.overridden_by(), file.hides()),
        })
        .collect()
}
