//! The review tools run on a Job's pull request, by a rule when it opened or by the owner from the Review tab,
//! as one set: kept, drawn on the Job's thread, and told to the Job once when the last has ended. `docs/concepts/pull-review.md`,
//! *Agent runs*; `docs/practices/protocol/the-checks-a-rule-runs-on-a-pull-request.md`.
//!
//! **A set holds which tools it started and the runs hold what they said.** The set's row is read
//! from `review_runs` each time it is drawn, so it cannot disagree with them, and a Fleet that stopped
//! mid-set finds its sets in the store at start ([`Fleet::check_sets_resumed`]) and finishes them.
//!
//! **Told once, whoever ends last.** The store's `told_at` is claimed before the word is sent, so two
//! runs ending together tell the Job once. A word nobody heard (the Job is muted, or waiting for a slot)
//! gives the claim back, and the next start tells it.
//!
//! **A tool started by hand joins the set of each live Job holding the pull request** when it starts
//! ([`Fleet::check_sets_kept_for_hand_run`]), so tools pressed together are told once. A pull request no live Job
//! holds keeps no set.
//!
//! **Nothing here holds a merge.** Findings are for the Job and the owner to settle; no gate reads them.

use std::collections::BTreeMap;
use std::sync::Arc;

use ipc::{
    FindingMark, Instant, ManifestId, Notice, PrCheckFinding, PrCheckTool, PrCheckToolState, PrChecksState, ReviewResult, ReviewRunState,
    SessionRow,
};
use store::{KeptCheckMark, KeptCheckSet};

use crate::daemon::Fleet;
use crate::review_runs::{run_of, short};
use crate::session_host::serving::Told;

/// The id a finding has for the Job: its tool's id and its place in the tool's list, from 1.
pub fn finding_id(tool: &str, index: usize) -> String {
    format!("{tool}-{}", index + 1)
}

/// What a set comes to, read from the runs and the marks.
pub struct SetView {
    pub row: SessionRow,
    pub tools: Vec<PrCheckTool>,
    /// Every tool is done or failed.
    pub finished: bool,
}

fn mark_of(marks: &BTreeMap<String, KeptCheckMark>, id: &str) -> (FindingMark, Option<String>) {
    match marks.get(id) {
        Some(kept) if kept.mark == "fixed" => (FindingMark::Fixed { commit: kept.commit.clone().unwrap_or_default() }, kept.why.clone()),
        Some(kept) if kept.mark == "disputed" => (FindingMark::Disputed, kept.why.clone()),
        Some(kept) => (FindingMark::ForOwner, kept.why.clone()),
        None => (FindingMark::Unmarked, None),
    }
}

/// The place of a finding in the words of a sentence: `a.rs line 4`, `a.rs lines 4 to 9`, and for the base's numbering
/// `a.rs old lines 4 to 9`.
fn place_said(place: &ipc::ReviewPlace) -> String {
    let side = if place.side == ipc::DiffSide::Left { "old " } else { "" };
    match place.start == place.end {
        true => format!("{} {side}line {}", place.path, place.start),
        false => format!("{} {side}lines {} to {}", place.path, place.start, place.end),
    }
}

/// What the Job is told when the last tool of a set ends: every finding by tool, each with the id
/// `mark_check_finding` takes, and the tools that failed with Fleet's reason.
pub fn check_set_said(number: u64, head: &str, tools: &[PrCheckTool], details: &BTreeMap<String, String>) -> String {
    let found: usize = tools.iter().map(|tool| tool.findings.len()).sum();
    let mut text = format!("The review tools finished on #{number} at {}.\n", short(head));
    for tool in tools {
        text.push('\n');
        match tool.state {
            PrCheckToolState::Failed => {
                text.push_str(&format!("{} failed: {}\n", tool.id, tool.failed.as_deref().unwrap_or("no reason was kept")));
            }
            _ if tool.findings.is_empty() => text.push_str(&format!("{} found nothing.\n", tool.id)),
            _ => {
                let many = if tool.findings.len() == 1 { "1 finding" } else { &format!("{} findings", tool.findings.len()) };
                text.push_str(&format!("{}, {many}\n", tool.id));
                for finding in &tool.findings {
                    let place = finding.place.as_ref().map(place_said).unwrap_or_default();
                    let detail = details.get(&finding.id).map(String::as_str).unwrap_or_default();
                    let line = [finding.id.as_str(), place.as_str(), finding.text.as_str(), detail].iter().filter(|part| !part.is_empty()).copied().collect::<Vec<_>>().join("  ");
                    text.push_str(&line);
                    text.push('\n');
                }
            }
        }
    }
    text.push('\n');
    match found {
        0 => text.push_str("There is no finding to mark."),
        _ => text.push_str(
            "Fix the findings you agree are clear, commit and push, then call mark_check_finding for each with the commit as fixed. \
             Bring the rest to the owner: call mark_check_finding for each with for_owner true and one sentence in why.",
        ),
    }
    text
}

impl Fleet {
    /// The set as the thread draws it, and the word the Job is told, from the runs kept now.
    pub async fn check_set_view(&self, set: &KeptCheckSet) -> (SetView, BTreeMap<String, String>) {
        let (runs, marks) = {
            let store = self.store().lock().await;
            (
                store.review_runs(&set.manifest_id, set.number).unwrap_or_default(),
                store.check_marks(set.id).unwrap_or_default().into_iter().map(|kept| (kept.finding.clone(), kept)).collect::<BTreeMap<_, _>>(),
            )
        };
        let resolved = self.repositories().serving(&set.manifest_id).map(|served| self.review_tools_resolved(served.root()));
        let mut details = BTreeMap::new();
        let mut tools = Vec::new();
        for tool in &set.tools {
            let name = resolved.as_ref().and_then(|resolved| resolved.get(tool)).map_or_else(|| tool.clone(), |def| def.name.clone());
            let run = runs.iter().find(|row| row.kind == "tool" && row.name == *tool && row.head == set.head).map(run_of);
            let Some(run) = run else {
                let failed = Some(String::from("no run of it was kept"));
                tools.push(PrCheckTool { id: tool.clone(), name, state: PrCheckToolState::Failed, blocking: false, failed, findings: Vec::new() });
                continue;
            };
            let state = match run.state {
                ReviewRunState::Queued | ReviewRunState::Running => PrCheckToolState::Running,
                ReviewRunState::Done => PrCheckToolState::Done,
                ReviewRunState::Failed => PrCheckToolState::Failed,
            };
            let mut findings = Vec::new();
            if let Some(ReviewResult::Findings { findings: found }) = &run.result {
                for (index, finding) in found.iter().enumerate() {
                    let id = finding_id(tool, index);
                    let (mark, why) = mark_of(&marks, &id);
                    let detail = match finding.comment.is_empty() {
                        true => crate::review_runs::cut_to_sentences(&finding.body, 2),
                        false => finding.comment.clone(),
                    };
                    details.insert(id.clone(), detail);
                    findings.push(PrCheckFinding { id, text: finding.title.clone(), place: Some(finding.at.clone()), mark, why, blocking: false });
                }
            }
            tools.push(PrCheckTool { id: tool.clone(), name, state, blocking: false, failed: run.failed.clone(), findings });
        }
        let finished = tools.iter().all(|tool| tool.state != PrCheckToolState::Running);
        let row = SessionRow::PrChecks {
            id: format!("pr-checks-{}", set.id),
            at: Instant::carried(set.started_at.clone()),
            number: set.number,
            head: set.head.clone(),
            state: if finished { PrChecksState::Finished } else { PrChecksState::Running },
            tools: tools.clone(),
        };
        (SetView { row, tools, finished }, details)
    }

    /// Draw the set on the Job's thread, and the Job again.
    pub async fn check_set_drawn(&self, set: &KeptCheckSet) -> (SetView, BTreeMap<String, String>) {
        let (view, details) = self.check_set_view(set).await;
        self.row_put(&set.session_id, view.row.clone()).await;
        let _ = self.published_hosted(&set.session_id).await;
        (view, details)
    }

    /// A tool run moved: draw each set it is in. **Never tells**; the telling is [`Self::check_sets_settled_by`]'s.
    pub async fn check_sets_drawn_for(&self, run: &ipc::ReviewRun) {
        if run.kind != ipc::ReviewRunKind::Tool {
            return;
        }
        let sets = self.store().lock().await.check_sets_over(run.manifest_id.as_str(), run.number, &run.head, &run.name).unwrap_or_default();
        for set in sets {
            self.check_set_drawn(&set).await;
        }
    }

    /// A review tool the owner started by hand: keep it in the set of each live Job that holds the pull request, and
    /// settle the set so a result kept already, or a run that has ended since, is told too. A pull request no live
    /// Job holds keeps nothing and tells nobody.
    ///
    /// **A set already told is opened again while the run is still going**, so the Job is told once more when it ends
    /// and not at once. The check and the opening are one hold of the store, so a run ending between them is not told twice.
    pub async fn check_sets_kept_for_hand_run(self: &Arc<Self>, run: &ipc::ReviewRun) {
        // A range is a run of its own kind of head, which a set does not read.
        if run.kind != ipc::ReviewRunKind::Tool || run.since.is_some() {
            return;
        }
        let at = self.now().as_str().to_string();
        let manifest = run.manifest_id.as_str();
        let kept: Vec<KeptCheckSet> = {
            let mut store = self.store().lock().await;
            let holders: Vec<String> = store
                .attachments_at(crate::pull_requesting::PR, &run.number.to_string(), Some(manifest))
                .unwrap_or_default()
                .into_iter()
                .filter(|held| held.state != store::AttachmentState::GivenBack)
                .map(|held| held.holder.id)
                .filter(|id| store.session(id).ok().flatten().is_some_and(|row| row.state != store::SessionState::Ended))
                .collect();
            let going = store
                .review_runs(manifest, run.number)
                .unwrap_or_default()
                .iter()
                .any(|row| row.kind == "tool" && row.name == run.name && row.head == run.head && matches!(row.state.as_str(), "queued" | "running"));
            let mut kept = Vec::new();
            for job in holders {
                let Ok(set) = store.keep_check_set(&job, manifest, run.number, &run.head, std::slice::from_ref(&run.name), &at) else { continue };
                if going {
                    let _ = store.untell_check_set(set.id);
                }
                kept.push(set);
            }
            kept
        };
        for set in kept {
            self.check_set_settled(set.id).await;
        }
    }

    /// A tool run ended: tell the Job of each set it was the last of.
    pub async fn check_sets_settled_by(self: &Arc<Self>, run: &ipc::ReviewRun) {
        if run.kind != ipc::ReviewRunKind::Tool {
            return;
        }
        let sets = self.store().lock().await.check_sets_over(run.manifest_id.as_str(), run.number, &run.head, &run.name).unwrap_or_default();
        for set in sets {
            self.check_set_settled(set.id).await;
        }
    }

    /// Draw the set, and tell the Job once if every tool has ended.
    pub async fn check_set_settled(self: &Arc<Self>, id: i64) {
        let Some(set) = self.store().lock().await.check_set(id).ok().flatten() else { return };
        let (view, details) = self.check_set_drawn(&set).await;
        if !view.finished || set.told_at.is_some() {
            return;
        }
        let at = self.now().as_str().to_string();
        let claimed = self.store().lock().await.tell_check_set(id, &at).unwrap_or(false);
        if !claimed {
            return;
        }
        let text = check_set_said(set.number, &set.head, &view.tools, &details);
        if let Ok(Told::Unheard) = self.noticed_by_fleet(&set.session_id, &text, Notice::ReviewChecks).await {
            let _ = self.store().lock().await.untell_check_set(id);
        }
    }

    /// What a Fleet that stopped owes: each set the Job was not told the end of has its dead runs ended,
    /// is drawn, and is told if every tool has ended.
    pub async fn check_sets_resumed(self: &Arc<Self>) {
        let owed = self.store().lock().await.check_sets_untold().unwrap_or_default();
        for set in owed {
            if let Some(served) = self.repositories().serving(&set.manifest_id) {
                self.review_runs_swept(&served, &ManifestId::carried(set.manifest_id.clone()), set.number).await;
            }
            self.check_set_settled(set.id).await;
        }
    }
}
