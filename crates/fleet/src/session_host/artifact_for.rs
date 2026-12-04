//! The links Fleet adds to an artifact's For line when a revision is kept: the Job's plan and each open pull
//! request the Job holds. `docs/concepts/artifact.md`, *The For line*.

use std::collections::BTreeMap;

use ipc::{ArtifactFor, ArtifactLink, ArtifactLinkKind, ARTIFACT_FOR};
use store::{AttachmentState, Holder, KeptAttachment, KeptPlan};

use crate::daemon::Fleet;
use crate::pull_requesting::PR;

impl Fleet {
    /// The agent's For line with the links Fleet knows of Job `id`, as [`ArtifactFor::with_links`] keeps them. None
    /// where both are empty.
    pub async fn for_line(&self, id: &str, said: Option<ArtifactFor>) -> Option<ArtifactFor> {
        let (plan, held) = {
            let store = self.store().lock().await;
            (store.session_plan(id).ok().flatten(), store.attachments_of(&Holder::session(id)).unwrap_or_default())
        };
        ArtifactFor::with_links(said, known_links(plan.as_ref(), &held))
    }
}

/// The plan where the Job has one, then each open pull request held, lowest number first.
fn known_links(plan: Option<&KeptPlan>, held: &[KeptAttachment]) -> Vec<ArtifactLink> {
    let mut links = Vec::new();
    if plan.is_some() {
        links.push(ArtifactLink { kind: ArtifactLinkKind::PlanStep, label: "Plan".to_string(), target: "plan".to_string() });
    }
    let mut pulls: Vec<(u64, String)> = held
        .iter()
        .filter(|one| one.kind == PR && one.state != AttachmentState::GivenBack)
        .filter(|one| !matches!(one.detail.get("state").map(String::as_str), Some("merged" | "closed")))
        .filter_map(|one| Some((one.target.trim_start_matches('#').parse().ok()?, one.detail.get("title").map(|title| title.trim().to_string()).unwrap_or_default())))
        .collect();
    pulls.sort();
    pulls.dedup_by_key(|(number, _)| *number);
    links.extend(pulls.into_iter().map(|(number, title)| ArtifactLink {
        kind: ArtifactLinkKind::PullRequest,
        label: if title.is_empty() { format!("#{number}") } else { format!("#{number} {title}") },
        target: format!("#{number}"),
    }));
    links
}

/// `detail` with the For line written where there is one.
pub fn with_for(detail: &mut BTreeMap<String, String>, line: Option<&ArtifactFor>) {
    if let Some(encoded) = line.and_then(|line| ipc::encode(line).ok()) {
        detail.insert(ARTIFACT_FOR.to_string(), encoded);
    }
}
