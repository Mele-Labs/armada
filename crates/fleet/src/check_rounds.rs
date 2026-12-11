//! The Job's one fix round on what its review tools found, the card of what the round left, the owner's three
//! ways of clearing a finding, and whether a pull request's merge is held. `docs/concepts/pull-review.md`,
//! *Agent runs*; `docs/practices/protocol/the-checks-a-rule-runs-on-a-pull-request.md`.
//!
//! **A round is one told set.** It ends once the Job has marked every finding and, where it fixed one, pushed:
//! Fleet then re-runs, at the new head, each tool that found something whose scope the push touched, beside the
//! tools set on `push` (a push during a round is the round's, so it does not start a round of its own). That
//! re-run is a set of its own, `rerun`, told to nobody, and it ends the round: there is no second automatic one.
//!
//! **Only a blocking tool holds the merge**, and [`held_by`] is the one place that says whether one does; the merge
//! and auto-merge acts, a rule's forge write and `all_done` all ask it through [`Fleet::checks_holding`].
//!
//! **What stands is each tool's newest ended run.** A tool that came back clean clears every finding it had; one
//! that did not stands with what it found. The card and the hold read the same standing, so they cannot disagree.

use std::collections::BTreeMap;
use std::sync::Arc;

use api::Refusal;
use ipc::{
    CheckFindingMarked, CheckLeftover, CheckLeftovers, DismissCheckFinding, FindingMark, Notice, PrCheckTool, PrCheckToolState, RuleOnDispute,
    SendBackCheckFinding, WaitingAct, WaitingActKind, WaitingItem, WaitingSource, WaiveCheckFinding,
};
use store::{KeptCheckCard, KeptCheckSet};

use crate::check_triggers::scope_touched;
use crate::daemon::Fleet;

/// What the owner's acts on a finding are refused with: a repository, pull request or finding that is not so.
const ACT_REFUSED: &str = "fleet.check_act_refused";
/// Armada's landing of a pull request its review tools hold. 409.
pub const MERGE_HELD: &str = "fleet.merge_held_by_checks";
/// `all_done` from a Job whose pull request its review tools hold. 409.
pub const DONE_HELD: &str = "fleet.done_held_by_checks";
/// The id of a card's item, `check_leftovers:<repository>#<number>`.
pub const CARD_PREFIX: &str = "check_leftovers:";
/// The longest a waive's reason may be: one line.
const REASON_AT_MOST: usize = 280;

/// One tool as it stands on a pull request: the newest set in which it ended, and what it said there.
#[derive(Clone, Debug)]
pub struct Standing {
    pub set: KeptCheckSet,
    pub tool: PrCheckTool,
    /// A sentence or two on each finding, by id.
    pub details: BTreeMap<String, String>,
    /// The owner's reason, where he waived the tool's failure to run.
    pub waived: Option<String>,
    /// The findings of this set he dismissed from his card, a failure to run by its tool's id.
    pub dismissed: Vec<String>,
}

/// A blocking tool that failed to run holds the merge until it runs again or the owner waives it. The owner's
/// answer of 2 Dec 2026; [`held_by`] is the one place that reads it.
const A_FAILED_RUN_HOLDS: bool = true;

/// **Whether one tool holds the merge, and by what, in words for a refusal. The one decision.** An advisory tool
/// holds nothing. A blocking one holds while any finding of its newest run is not waived, a fixed one included
/// until a re-run comes back clean, and while it failed to run and was not waived.
pub fn held_by(standing: &Standing) -> Option<String> {
    let tool = &standing.tool;
    if !tool.blocking {
        return None;
    }
    if tool.state == PrCheckToolState::Failed && A_FAILED_RUN_HOLDS && standing.waived.is_none() {
        return Some(format!("{}, a blocking tool that failed to run and has not run again or been waived", tool.name));
    }
    tool.findings
        .iter()
        .find(|finding| !matches!(finding.mark, FindingMark::Waived { .. }))
        .map(|finding| format!("{} \"{}\", a blocking finding of {} that is still open", finding.id, finding.text, tool.name))
}

/// What is left on a pull request: each finding not waived, and each tool that failed to run and was not waived,
/// blocking first. What he dismissed is not on it, though it holds the merge as it did.
pub fn leftovers_of(standing: &[Standing]) -> Vec<CheckLeftover> {
    let mut left = Vec::new();
    for one in standing {
        let tool = &one.tool;
        if tool.state == PrCheckToolState::Failed && one.waived.is_none() && !one.dismissed.contains(&tool.id) {
            left.push(CheckLeftover {
                id: tool.id.clone(),
                tool: tool.name.clone(),
                blocking: tool.blocking,
                place: None,
                title: String::from("Failed to run"),
                detail: tool.failed.clone().unwrap_or_else(|| String::from("Fleet kept no reason")),
                mark: FindingMark::Unmarked,
                why: None,
                lines: None,
            });
        }
        let open = |finding: &&ipc::PrCheckFinding| !matches!(finding.mark, FindingMark::Waived { .. }) && !one.dismissed.contains(&finding.id);
        for finding in tool.findings.iter().filter(open) {
            left.push(CheckLeftover {
                id: finding.id.clone(),
                tool: tool.name.clone(),
                blocking: finding.blocking,
                place: finding.place.clone(),
                title: finding.text.clone(),
                detail: one.details.get(&finding.id).cloned().unwrap_or_default(),
                mark: finding.mark.clone(),
                why: finding.why.clone(),
                lines: None,
            });
        }
    }
    left.sort_by_key(|one| !one.blocking);
    left
}

/// How many of a finding's lines the card carries.
const LINES_SHOWN: usize = 12;
/// How much of a file is read for them.
const LINES_READ_AT_MOST: usize = 1 << 20;

/// Lines `start` on of a file, at most [`LINES_SHOWN`] and never past `end`. None where the file has no line there.
fn lines_of(text: &str, place: &ipc::ReviewPlace) -> Option<String> {
    let from = usize::try_from(place.start).ok()?.checked_sub(1)?;
    let wanted = usize::try_from(place.end.max(place.start) - place.start + 1).ok()?.min(LINES_SHOWN);
    let lines: Vec<&str> = text.lines().skip(from).take(wanted).collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// The tool a finding id names: the tool itself, for a tool that failed, else the id with its place cut off.
fn tool_of(finding: &str, tools: &[String]) -> Option<String> {
    if tools.iter().any(|tool| tool == finding) {
        return Some(finding.to_string());
    }
    let (tool, place) = finding.rsplit_once('-')?;
    place.parse::<u32>().ok().map(|_| tool.to_string())
}

/// The id of the Needs you item of a pull request's card.
fn card_item_id(repository: &str, number: u64) -> String {
    format!("{CARD_PREFIX}{repository}#{number}")
}

/// The Needs you item of each card a Job holds. **Answered on the card**: by a waive, a send back, a ruling or a
/// dismissal, of one finding or of the card.
pub fn check_card_items(cards: &[KeptCheckCard], job: &str) -> Vec<WaitingItem> {
    cards
        .iter()
        .filter_map(|kept| {
            let card: CheckLeftovers = ipc::decode("a card of what the review tools left", kept.card.as_bytes()).ok()?;
            let text = match (card.findings.len(), card.held_at_cap) {
                (0, _) => format!("#{} {}: review runs held at the cost cap", card.number, card.title),
                (left, false) => format!("#{} {}: {left} left after the Job's fix round", card.number, card.title),
                (left, true) => format!("#{} {}: {left} left, and review runs held at the cost cap", card.number, card.title),
            };
            Some(WaitingItem {
                order: 0,
                why: String::new(),
                approves: false,
                id: card_item_id(&card.repository, card.number),
                text,
                since: ipc::Instant::carried(&kept.raised_at),
                source: WaitingSource::CheckLeftovers,
                act: Some(WaitingAct { kind: WaitingActKind::Message, target: job.to_string(), on: None }),
                options: Vec::new(),
                steps: Vec::new(),
                place: None,
                confirmed: false,
                holders: Vec::new(),
                creating_since: None,
                create_refused: None,
                artifact: None,
                goal_met: None,
                done: None,
                quiz: None,
                check_leftovers: Some(card),
                check_ask: None,
                read: None,
                about_jobs: Vec::new(),
                area: None,
                first_mate: None,
            })
        })
        .collect()
}

impl Fleet {
    /// Each tool of `sets` as it stands: the newest set in which it ended, in the order the tools were first kept. A
    /// tool still going, or held at the cap, stands where its last ended run left it.
    pub async fn tools_standing(&self, sets: &[KeptCheckSet]) -> Vec<Standing> {
        let mut out: Vec<Standing> = Vec::new();
        for set in sets.iter().rev() {
            let (view, details) = self.check_set_view(set).await;
            let (marks, dismissed) = {
                let store = self.store().lock().await;
                (store.check_marks(set.id).unwrap_or_default(), store.check_findings_dismissed(set.id).unwrap_or_default())
            };
            for tool in view.tools {
                if tool.state == PrCheckToolState::Running || out.iter().any(|one| one.tool.id == tool.id) {
                    continue;
                }
                let waived = marks.iter().find(|kept| kept.finding == tool.id && kept.mark == "waived").map(|kept| kept.reason.clone().unwrap_or_default());
                let details = details.iter().filter(|(id, _)| tool.findings.iter().any(|one| &one.id == *id)).map(|(id, said)| (id.clone(), said.clone())).collect();
                out.push(Standing { set: set.clone(), tool, details, waived, dismissed: dismissed.clone() });
            }
        }
        // In the order the tools were first kept, so a re-run does not move its tool to the end.
        let order: Vec<&String> = sets.iter().flat_map(|set| set.tools.iter()).collect();
        out.sort_by_key(|one| order.iter().position(|tool| **tool == one.tool.id));
        out
    }

    /// The newest set of `sets` in which `finding`'s tool ended, and the tool there. `Err(true)` where that tool
    /// is still going, `Err(false)` where no set has the finding. `failed_too` lets a failed tool's own id stand
    /// for its failure, which only the owner acts on.
    pub async fn finding_located(&self, sets: &[KeptCheckSet], finding: &str, failed_too: bool) -> Result<(KeptCheckSet, PrCheckTool), bool> {
        for set in sets.iter().rev() {
            let Some(tool) = tool_of(finding, &set.tools) else { continue };
            if !set.tools.contains(&tool) {
                continue;
            }
            let (view, _) = self.check_set_view(set).await;
            let Some(found) = view.tools.into_iter().find(|one| one.id == tool) else { continue };
            if found.state == PrCheckToolState::Running {
                return Err(true);
            }
            let failure = failed_too && found.id == finding && found.state == PrCheckToolState::Failed;
            return match failure || found.findings.iter().any(|one| one.id == finding) {
                true => Ok((set.clone(), found)),
                false => Err(false),
            };
        }
        Err(false)
    }

    /// The sets of one Job on one pull request, oldest first.
    async fn job_sets(&self, job: &str, manifest: &str, number: u64) -> Vec<KeptCheckSet> {
        let sets = self.store().lock().await.check_sets_of(job).unwrap_or_default();
        sets.into_iter().filter(|set| set.manifest_id == manifest && set.number == number).collect()
    }

    /// Move the Job's round on a pull request on, after a mark or a push: end it and re-run what the fix touched
    /// once every finding is marked and a fix is pushed, and re-run the tool of each finding the owner sent back
    /// once the Job has marked it again. **True where a round took the push in**, so it starts no round of its own.
    pub async fn check_round_advanced(self: &Arc<Self>, job: &str, manifest: &str, number: u64) -> bool {
        let sets = self.job_sets(job, manifest, number).await;
        let open = sets.iter().rev().find(|set| !set.rerun && set.told_at.is_some()).filter(|set| set.round_ended_at.is_none()).cloned();
        let mut covered = false;
        if let Some(round) = open {
            covered = self.check_round_ended(job, manifest, number, &round).await;
        }
        for set in &sets {
            self.check_sent_back_rerun(job, set).await;
        }
        self.check_card_kept(job, manifest, number).await;
        covered
    }

    /// The round on `round` ends where every finding is marked and, where one is fixed, the Job has pushed.
    /// **True where the round took the push in**: it stays open, it re-ran on the push, or, ending with nothing
    /// fixed, it ran the tools set on `push` for a push it took in.
    async fn check_round_ended(self: &Arc<Self>, job: &str, manifest: &str, number: u64, round: &KeptCheckSet) -> bool {
        let (view, _) = self.check_set_view(round).await;
        let findings: Vec<&ipc::PrCheckFinding> = view.tools.iter().flat_map(|tool| tool.findings.iter()).collect();
        if !view.finished || findings.iter().any(|finding| finding.mark == FindingMark::Unmarked) {
            return true;
        }
        let fixed = findings.iter().any(|finding| matches!(finding.mark, FindingMark::Fixed { .. }));
        let head = match fixed {
            true => self.pull_head(manifest, number).await,
            false => None,
        };
        let pushed = head.as_deref().filter(|head| *head != round.head);
        if fixed && pushed.is_none() {
            return true;
        }
        let at = self.now().as_str().to_string();
        if !self.store().lock().await.end_check_round(round.id, &at).unwrap_or(false) {
            return false;
        }
        let Some(head) = pushed else {
            return self.check_push_taken_in(job, manifest, number, round).await;
        };
        let changed = self.paths_pushed(manifest, &round.head, head).await;
        let rule = {
            let store = self.store().lock().await;
            self.review_rule_of(&store, job).unwrap_or_default()
        };
        let mut tools: Vec<String> = Vec::new();
        for tool in view.tools.iter().filter(|tool| !tool.findings.is_empty()) {
            // A tool the rule does not name, as one he pressed by hand, has no scope: every push touches it.
            // One the rule names but has switched off does not run again.
            if rule.pick(&tool.id).is_none_or(|pick| !pick.off && scope_touched(pick, changed.as_deref())) {
                tools.push(tool.id.clone());
            }
        }
        let mut on_push: Vec<String> = Vec::new();
        for pick in rule.at(core_model::rule::ReviewTrigger::Push) {
            if scope_touched(pick, changed.as_deref()) && !tools.iter().any(|one| one == pick.id.as_str()) {
                on_push.push(pick.id.as_str().to_string());
            }
        }
        // A re-run of what found something was let go already; a check on `push` set to Ask me waits for his OK again.
        tools.extend(self.check_asks_split(job, manifest, number, on_push).await);
        self.check_tools_started(job, manifest, number, &tools, true).await;
        true
    }

    /// A round that ended with nothing fixed re-runs nothing, but a push it took in while a finding was unmarked
    /// still has the tools set on `push`. **True where they ran**, so the push is not heard twice. A head some set of
    /// the Job already ran on was heard before the round was told, and runs nothing again.
    async fn check_push_taken_in(self: &Arc<Self>, job: &str, manifest: &str, number: u64, round: &KeptCheckSet) -> bool {
        let Some(head) = self.store().lock().await.check_pull_head(manifest, number).ok().flatten() else {
            return false;
        };
        if head == round.head || self.job_sets(job, manifest, number).await.iter().any(|set| set.head == head) {
            return false;
        }
        let changed = self.paths_pushed(manifest, &round.head, &head).await;
        self.check_push_heard(job, manifest, number, changed.as_deref()).await;
        true
    }

    /// A finding the owner sent back that the Job has marked again: its tool runs again, once, where a fix of it
    /// was pushed.
    async fn check_sent_back_rerun(self: &Arc<Self>, job: &str, set: &KeptCheckSet) {
        let marks = self.store().lock().await.check_marks(set.id).unwrap_or_default();
        for kept in marks.iter().filter(|kept| kept.sent_back_at.is_some() && kept.mark != "sent_back") {
            let Some(tool) = tool_of(&kept.finding, &set.tools) else { continue };
            if kept.mark == "fixed" && self.pull_head(&set.manifest_id, set.number).await.is_none_or(|head| head == set.head) {
                continue;
            }
            let _ = self.store().lock().await.end_send_back(set.id, &kept.finding);
            self.check_tools_started(job, &set.manifest_id, set.number, &[tool], true).await;
        }
    }

    /// Raise, replace or take down the card of what a Job's round left on a pull request. **Read only once no round
    /// is open and no re-run is going**, so the card shows what the round left and not what is still moving.
    pub async fn check_card_kept(&self, job: &str, manifest: &str, number: u64) {
        let sets = self.job_sets(job, manifest, number).await;
        // Runs held at the cap wait on him, so the card asks whatever else is moving.
        let mut held_at_cap = false;
        for set in &sets {
            held_at_cap |= !self.store().lock().await.check_tools_held(set.id).unwrap_or_default().is_empty();
        }
        for set in sets.iter().filter(|set| set.rerun) {
            if !held_at_cap && !self.check_set_view(set).await.0.finished {
                return;
            }
        }
        let latest = sets.iter().rev().find(|set| !set.rerun && set.told_at.is_some());
        let round_over = latest.is_some_and(|set| set.round_ended_at.is_some());
        if !held_at_cap && latest.is_some() && !round_over {
            return;
        }
        let standing = match round_over {
            true => self.tools_standing(&sets).await,
            false => Vec::new(),
        };
        let mut findings = leftovers_of(&standing);
        self.leftover_lines(manifest, &standing, &mut findings).await;
        if findings.is_empty() && !held_at_cap {
            let _ = self.store().lock().await.drop_check_card(job, manifest, number);
            let _ = self.published_hosted(job).await;
            return;
        }
        let mut fixed = 0u32;
        for set in sets.iter().filter(|set| !set.rerun) {
            let marks = self.store().lock().await.check_marks(set.id).unwrap_or_default();
            fixed += marks.iter().filter(|kept| kept.mark == "fixed").count() as u32;
        }
        let card = CheckLeftovers {
            repository: self.check_repository_named(manifest).await,
            number,
            title: self.pull_title(manifest, number).await.unwrap_or_default(),
            merge_held: standing.iter().any(|one| held_by(one).is_some()),
            findings,
            fixed,
            held_at_cap,
            cap_cents: { let store = self.store().lock().await; self.review_rule_of(&store, job).and_then(|rule| rule.cap_cents) },
        };
        let Ok(body) = ipc::encode(&card) else { return };
        let at = self.now().as_str().to_string();
        {
            let mut store = self.store().lock().await;
            let _ = store.keep_check_card(job, manifest, number, &body, &at);
            // A finding he has not dismissed asks again, though he dismissed the card it was on.
            if !card.findings.is_empty() {
                let _ = store.restore_waiting(job, &card_item_id(&card.repository, number));
            }
        }
        let _ = self.published_hosted(job).await;
    }

    /// Each placed finding's lines, read from the repository's objects at the head its tool ran on. One that will not
    /// read is left without.
    async fn leftover_lines(&self, manifest: &str, standing: &[Standing], findings: &mut [CheckLeftover]) {
        let Ok(served) = self.served_named(Some(&ipc::ManifestId::carried(manifest))) else { return };
        let root = served.root().to_string();
        let asked: Vec<(usize, String, ipc::ReviewPlace)> = findings
            .iter()
            .enumerate()
            .filter_map(|(at, one)| {
                let place = one.place.clone()?;
                let head = standing.iter().find(|held| held.tool.findings.iter().any(|finding| finding.id == one.id))?.set.head.clone();
                Some((at, head, place))
            })
            .collect();
        let read = tokio::task::spawn_blocking(move || {
            asked
                .into_iter()
                .filter_map(|(at, head, place)| {
                    let text = adapters::territory::text_at(std::path::Path::new(&root), &head, &place.path, LINES_READ_AT_MOST).ok().flatten()?;
                    lines_of(&text.text, &place).map(|lines| (at, lines))
                })
                .collect::<Vec<_>>()
        })
        .await
        .unwrap_or_default();
        for (at, lines) in read {
            findings[at].lines = Some(lines);
        }
    }

    /// Whether a pull request's merge is held by its review tools, and by what, in a sentence that names the pull
    /// request and the finding. Read from every Job's sets on it, through [`held_by`].
    pub async fn checks_holding(&self, manifest: &str, number: u64) -> Option<String> {
        if let Some(asked) = self.asks_holding(manifest, number).await {
            return Some(asked);
        }
        let sets = self.store().lock().await.check_sets_of_pull(manifest, number).unwrap_or_default();
        if sets.is_empty() {
            return None;
        }
        let standing = self.tools_standing(&sets).await;
        standing.iter().find_map(held_by).map(|what| format!("#{number} is held by {what}"))
    }

    /// Armada's own landing of a pull request, refused while its review tools hold it: the merge and auto-merge
    /// acts and a rule's forge write.
    pub async fn merge_not_held(&self, manifest: &str, number: u64) -> Result<(), Refusal> {
        match self.checks_holding(manifest, number).await {
            Some(held) => Err(Refusal::IllegalMove(ipc::WireError::raised(MERGE_HELD, format!("{held}, so Armada does not land it"), self.run_id()))),
            None => Ok(()),
        }
    }

    /// `all_done`, refused while a pull request the Job's review tools ran on is held by them.
    pub async fn done_not_held(&self, job: &str) -> Result<(), Refusal> {
        if let Some(asked) = self.job_asks_holding(job).await {
            let said = format!("{asked}. Bring it to the owner, who runs or skips it, before calling all_done");
            return Err(Refusal::IllegalMove(ipc::WireError::raised(DONE_HELD, said, self.run_id())));
        }
        let sets = self.store().lock().await.check_sets_of(job).unwrap_or_default();
        let mut pulls: Vec<(String, u64)> = sets.into_iter().map(|set| (set.manifest_id, set.number)).collect();
        pulls.sort();
        pulls.dedup();
        for (manifest, number) in pulls {
            if let Some(held) = self.checks_holding(&manifest, number).await {
                let said = format!("{held}. Fix it and push, or bring it to the owner, who can waive it, before calling all_done");
                return Err(Refusal::IllegalMove(ipc::WireError::raised(DONE_HELD, said, self.run_id())));
            }
        }
        Ok(())
    }

    /// The pull request's title, as the forge says it.
    pub(crate) async fn pull_title(&self, manifest: &str, number: u64) -> Option<String> {
        let served = self.repositories().serving(manifest)?;
        let facts = self
            .forge_asked(served.root(), move |vcs: &dyn crate::VersionControl, root: &str| vcs.pull_request_facts(root, &number.to_string()))
            .await?;
        Some(facts.title)
    }

    /// The repository as a card names it: `owner/name` where the forge knows it, else its manifest id.
    pub(crate) async fn check_repository_named(&self, manifest: &str) -> String {
        let named = self.named_repositories().await;
        named.into_iter().find(|one| one.manifest_id.as_str() == manifest).map_or_else(|| manifest.to_string(), |one| one.slug)
    }

    /// The manifest of the repository an owner's act names, as `owner/name` or as a manifest id.
    pub(crate) async fn check_repository_of(&self, repository: &str) -> Result<String, Refusal> {
        let wanted = repository.trim().to_lowercase();
        if let Some(one) = self.named_repositories().await.into_iter().find(|one| one.slug == wanted) {
            return Ok(one.manifest_id.as_str().to_string());
        }
        match self.repositories().serving(repository.trim()) {
            Some(served) => Ok(served.manifest().id().as_str().to_string()),
            None => Err(self.act_refused(format!("no repository this Fleet serves is {repository}"))),
        }
    }

    pub(crate) fn act_refused(&self, said: String) -> Refusal {
        Refusal::Unacceptable(ipc::WireError::raised(ACT_REFUSED, said, self.run_id()))
    }

    /// The set and tool a finding the owner acts on stands in, on any Job's sets of the pull request.
    async fn owner_finding(&self, repository: &str, number: u64, finding: &str) -> Result<(KeptCheckSet, PrCheckTool), Refusal> {
        let manifest = self.check_repository_of(repository).await?;
        let sets = self.store().lock().await.check_sets_of_pull(&manifest, number).unwrap_or_default();
        self.finding_located(&sets, finding, true).await.map_err(|running| match running {
            true => self.act_refused(format!("a review tool of #{number} is still going, and {finding} is read when it ends")),
            false => self.act_refused(format!("no finding {finding} in the review tools of #{number}")),
        })
    }

    /// `waive_check_finding`: the owner clears a finding with a line of reason.
    pub async fn check_finding_waived(&self, waive: WaiveCheckFinding) -> Result<CheckFindingMarked, Refusal> {
        let reason = waive.reason.trim();
        if reason.is_empty() || reason.chars().count() > REASON_AT_MOST {
            return Err(self.act_refused(format!("a waive says why in one line of at most {REASON_AT_MOST} characters")));
        }
        let (set, _) = self.owner_finding(&waive.repository, waive.number, &waive.finding).await?;
        self.waived(&set, &waive.finding, reason).await?;
        Ok(CheckFindingMarked { number: waive.number, finding: waive.finding, mark: FindingMark::Waived { reason: reason.to_string() } })
    }

    async fn waived(&self, set: &KeptCheckSet, finding: &str, reason: &str) -> Result<(), Refusal> {
        let at = self.now().as_str().to_string();
        self.store().lock().await.waive_check_mark(set.id, finding, reason, &at).map_err(|why| self.ledger_fault(why))?;
        self.check_set_drawn(set).await;
        self.check_card_kept(&set.session_id, &set.manifest_id, set.number).await;
        Ok(())
    }

    /// `send_back_check_finding`: the owner gives the Job one more round for one finding.
    pub async fn check_finding_sent_back(self: &Arc<Self>, back: SendBackCheckFinding) -> Result<CheckFindingMarked, Refusal> {
        let (set, tool) = self.owner_finding(&back.repository, back.number, &back.finding).await?;
        self.sent_back(&set, &tool, &back.finding).await?;
        Ok(CheckFindingMarked { number: back.number, finding: back.finding, mark: FindingMark::SentBack })
    }

    async fn sent_back(self: &Arc<Self>, set: &KeptCheckSet, tool: &PrCheckTool, finding: &str) -> Result<(), Refusal> {
        let at = self.now().as_str().to_string();
        self.store().lock().await.send_back_check_mark(set.id, finding, &at).map_err(|why| self.ledger_fault(why))?;
        self.check_set_drawn(set).await;
        self.check_card_kept(&set.session_id, &set.manifest_id, set.number).await;
        let title = tool.findings.iter().find(|one| one.id == finding).map_or_else(|| format!("{} failed to run", tool.name), |one| one.text.clone());
        let text = sent_back_said(set.number, finding, &title);
        let _ = self.told_by_fleet(&set.session_id, &text, Notice::ReviewChecks).await;
        Ok(())
    }

    /// `dismiss_check_finding`: the owner takes one finding off his card. **The Job is told nothing, and the merge
    /// is held as it was.** The finding stays off while the set it stands in stands; a re-run finds it afresh.
    pub async fn check_finding_dismissed(&self, dismiss: DismissCheckFinding) -> Result<DismissCheckFinding, Refusal> {
        let (set, _) = self.owner_finding(&dismiss.repository, dismiss.number, &dismiss.finding).await?;
        let at = self.now().as_str().to_string();
        self.store().lock().await.dismiss_check_finding(set.id, &dismiss.finding, &at).map_err(|why| self.ledger_fault(why))?;
        self.check_card_kept(&set.session_id, &set.manifest_id, set.number).await;
        Ok(dismiss)
    }

    /// His Dismiss on a whole card: each finding on it is dismissed as [`Fleet::check_finding_dismissed`] dismisses
    /// one, so a finding a later run leaves asks again. One whose tool is going again is left to ask.
    pub async fn check_card_dismissed(&self, card: &CheckLeftovers) {
        for left in &card.findings {
            let one = DismissCheckFinding { repository: card.repository.clone(), number: card.number, finding: left.id.clone() };
            let _ = self.check_finding_dismissed(one).await;
        }
    }

    /// `rule_on_dispute`: the owner agrees with the Job's dispute, which waives the finding with the Job's reason,
    /// or does not, which sends it back.
    pub async fn check_dispute_ruled(self: &Arc<Self>, ruling: RuleOnDispute) -> Result<CheckFindingMarked, Refusal> {
        let (set, tool) = self.owner_finding(&ruling.repository, ruling.number, &ruling.finding).await?;
        let Some(finding) = tool.findings.iter().find(|one| one.id == ruling.finding && one.mark == FindingMark::Disputed) else {
            return Err(self.act_refused(format!("the Job did not dispute {}", ruling.finding)));
        };
        match ruling.agree {
            true => {
                let reason = finding.why.clone().unwrap_or_default();
                self.waived(&set, &ruling.finding, &reason).await?;
                Ok(CheckFindingMarked { number: ruling.number, finding: ruling.finding, mark: FindingMark::Waived { reason } })
            }
            false => {
                self.sent_back(&set, &tool, &ruling.finding).await?;
                Ok(CheckFindingMarked { number: ruling.number, finding: ruling.finding, mark: FindingMark::SentBack })
            }
        }
    }
}

/// What the Job is told when the owner sends a finding back. `docs/contracts/agent-prompt/4a-injected-turns.md`,
/// *The review tools report*.
pub fn sent_back_said(number: u64, finding: &str, title: &str) -> String {
    format!(
        "The owner sent {finding} on #{number} back to you: {title}.\n\n\
         This is one more round, for this finding alone. Fix it, commit and push, then call mark_check_finding with the commit as fixed, \
         or with disputed or for_owner and one sentence in why. Its tool runs again on your push, and what is left goes to the owner."
    )
}
