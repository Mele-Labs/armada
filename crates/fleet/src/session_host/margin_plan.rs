//! Margin threads on a line of the Job's plan: the headline, the You'll see line, a group's gives and look lines, and a
//! task by its title. **A thread follows its line by group and field, never by position**, and is `gone` on a version
//! that drops the line or whose line no longer holds the quote. His Accept records the next version with the edit,
//! pending as the plan was. `crates/ipc/operations/comment_margin.toml` and its neighbours are the contract.

use std::sync::Arc;

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use api::Refusal;
use ipc::{MarginRoundKind, MarginState, MarginThreads, PlanField, PlanSpot, SessionRow, PLAN_DOCUMENT};
use store::{KeptMarginPlanSpot, KeptMarginThread, KeptPlan, KeptPlanChange};

use super::margin::{MarginPage, MARGIN_BUSY, MARGIN_NO_PAGE, MARGIN_NO_SUGGESTION, MARGIN_UNKEPT};
use super::margin_rounds::{state_word, Round, RoundPage};
use crate::daemon::Fleet;
use crate::plan_record::norm;

/// A comment on the plan names no line of it, or a page's names one.
pub(super) const MARGIN_PLAN_LINE: &str = "fleet.margin_plan_line";
/// An edit on a plan he no longer has to approve.
pub(super) const MARGIN_PLAN_APPROVED: &str = "fleet.margin_plan_approved";

/// The plan's title on a round's line and in his words.
pub(super) const PLAN_TITLE: &str = "Plan";

/// What the agent is told where the plan no longer waits on his approval.
pub(super) const RECORD_AGAIN: &str =
    "The plan is approved, so no edit on it waits on his Accept: record a new version with record_plan, the change in it and ask_again set";

pub(super) fn field_word(field: PlanField) -> &'static str {
    match field {
        PlanField::Headline => "headline",
        PlanField::YouSee => "you_see",
        PlanField::Gives => "gives",
        PlanField::Task => "task",
        PlanField::Look => "look",
    }
}

fn field_of(word: &str) -> Option<PlanField> {
    Some(match word {
        "headline" => PlanField::Headline,
        "you_see" => PlanField::YouSee,
        "gives" => PlanField::Gives,
        "task" => PlanField::Task,
        "look" => PlanField::Look,
        _ => return None,
    })
}

/// The spot as the wire carries it.
pub(super) fn spot_of(kept: &KeptMarginPlanSpot) -> Option<PlanSpot> {
    Some(PlanSpot { version: kept.version, group: kept.group.clone(), field: field_of(&kept.field)?, task: kept.task.clone() })
}

/// The spot as kept: a group's line names its group, a task its title too, and the plan's own lines name no group.
pub(super) fn spot_kept(spot: PlanSpot) -> Result<KeptMarginPlanSpot, String> {
    let named = |said: Option<String>| said.map(|one| one.trim().to_string()).filter(|one| !one.is_empty());
    let (group, task) = (named(spot.group), named(spot.task));
    let (group, task) = match spot.field {
        PlanField::Headline | PlanField::YouSee => (None, None),
        PlanField::Gives | PlanField::Look => (Some(group.ok_or("a group's line names its group")?), None),
        PlanField::Task => (Some(group.ok_or("a task names its group")?), Some(task.ok_or("a task is named by its title")?)),
    };
    Ok(KeptMarginPlanSpot { version: spot.version, group, field: field_word(spot.field).to_string(), task })
}

/// Where a line stands in a plan: a group and a task by their place in this version, found by id and title.
#[derive(Clone, Copy)]
enum Place {
    Headline,
    YouSee,
    Gives(usize),
    Look(usize),
    Task(usize, usize),
}

/// The line `spot` names in `plan`. **A task is looked for in its own group, then in any**, so one the agent moved
/// keeps its thread.
fn place_of(plan: &KeptPlan, spot: &KeptMarginPlanSpot) -> Option<Place> {
    let group = || plan.groups.iter().position(|one| Some(one.id.as_str()) == spot.group.as_deref());
    Some(match field_of(&spot.field)? {
        PlanField::Headline => Place::Headline,
        PlanField::YouSee => Place::YouSee,
        PlanField::Gives => Place::Gives(group()?),
        PlanField::Look => Place::Look(group()?),
        PlanField::Task => {
            let title = norm(spot.task.as_deref()?);
            let in_group = |at: usize| plan.groups[at].tasks.iter().position(|task| norm(&task.text) == title).map(|nth| Place::Task(at, nth));
            group().and_then(in_group).or_else(|| (0..plan.groups.len()).find_map(in_group))?
        }
    })
}

fn text_at(plan: &KeptPlan, place: Place) -> Option<&str> {
    match place {
        Place::Headline => plan.headline.as_deref(),
        Place::YouSee => plan.you_see.as_deref(),
        Place::Gives(at) => plan.groups[at].gives.as_deref(),
        Place::Look(at) => plan.groups[at].look.as_deref(),
        Place::Task(at, nth) => Some(plan.groups[at].tasks[nth].text.as_str()),
    }
}

fn text_at_mut(plan: &mut KeptPlan, place: Place) -> Option<&mut String> {
    match place {
        Place::Headline => plan.headline.as_mut(),
        Place::YouSee => plan.you_see.as_mut(),
        Place::Gives(at) => plan.groups[at].gives.as_mut(),
        Place::Look(at) => plan.groups[at].look.as_mut(),
        Place::Task(at, nth) => Some(&mut plan.groups[at].tasks[nth].text),
    }
}

fn group_at(place: Place) -> Option<usize> {
    match place {
        Place::Headline | Place::YouSee => None,
        Place::Gives(at) | Place::Look(at) | Place::Task(at, _) => Some(at),
    }
}

/// Whitespace read as one space, as a page's passage is.
fn squeezed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether the line stands in `plan` and holds `quote`, and the group it is in there.
fn holds(plan: &KeptPlan, spot: &KeptMarginPlanSpot, quote: &str) -> Option<Option<String>> {
    let place = place_of(plan, spot)?;
    let quote = squeezed(quote);
    let line = squeezed(text_at(plan, place)?);
    (!quote.is_empty() && line.contains(&quote)).then(|| group_at(place).map(|at| plan.groups[at].id.clone()))
}

/// A plan thread found again on `plan`: on its line where that holds the quote, else `gone` with its spot as it was.
/// `None` where nothing moved.
pub(super) fn found_again(plan: &KeptPlan, mut thread: KeptMarginThread) -> Option<KeptMarginThread> {
    let mut spot = thread.plan.clone()?;
    let gone = match holds(plan, &spot, &thread.quote) {
        Some(group) => {
            spot.group = group;
            false
        }
        None => true,
    };
    if gone == thread.gone && Some(&spot) == thread.plan.as_ref() {
        return None;
    }
    thread.gone = gone;
    thread.plan = Some(spot);
    Some(thread)
}

/// Whether a new thread with `quote` on `spot` opens gone: the plan holds no such line, or the line not the words.
pub(super) fn opens_gone(plan: &KeptPlan, spot: &KeptMarginPlanSpot, quote: &str) -> bool {
    holds(plan, spot, quote).is_none()
}

/// The line as a message names it: `Plan, group "Wire", gives line`.
pub(super) fn line_named(plan: &KeptPlan, spot: &KeptMarginPlanSpot) -> String {
    let group = spot.group.as_deref().map(|id| {
        let title = plan.groups.iter().find(|one| one.id == id).map_or(id, |one| one.title.as_str());
        format!("{PLAN_TITLE}, group \"{title}\"")
    });
    let group = group.unwrap_or_else(|| PLAN_TITLE.to_string());
    match field_of(&spot.field) {
        Some(PlanField::Headline) => format!("{PLAN_TITLE}, headline"),
        Some(PlanField::YouSee) => format!("{PLAN_TITLE}, You'll see line"),
        Some(PlanField::Gives) => format!("{group}, gives line"),
        Some(PlanField::Look) => format!("{group}, look line"),
        Some(PlanField::Task) => format!("{group}, task \"{}\"", spot.task.as_deref().unwrap_or_default()),
        None => group,
    }
}

/// The group's title a round's note stands under. None for the plan's own lines.
pub(super) fn group_title(plan: &KeptPlan, spot: &KeptMarginPlanSpot) -> Option<String> {
    let id = spot.group.as_deref()?;
    plan.groups.iter().find(|one| one.id == id).map(|one| one.title.clone())
}

/// Whether the plan waits on his approval: recorded, not approved and not put away.
pub(super) fn waits_on_him(plan: &KeptPlan) -> bool {
    plan.approved_at.is_none() && plan.set_aside_at.is_none()
}

/// The next version of `plan` with `struck` read as `added` on the line `spot` names, pending under the ask the plan
/// already makes, and the line's words now. Why not, where the line does not hold `struck`.
pub(super) fn edited(plan: &KeptPlan, spot: &KeptMarginPlanSpot, struck: &str, added: &str, now: &str) -> Result<(KeptPlan, String), String> {
    if struck.trim().is_empty() {
        return Err(String::from("an edit strikes words the line holds: `struck` is empty"));
    }
    let place = place_of(plan, spot).ok_or("the plan no longer holds the line this thread is on")?;
    let mut next = plan.clone();
    let line = text_at_mut(&mut next, place).ok_or("the plan no longer holds the line this thread is on")?;
    let written = if line.contains(struck) {
        line.replacen(struck, added, 1)
    } else if squeezed(line).contains(&squeezed(struck)) {
        squeezed(line).replacen(&squeezed(struck), added, 1)
    } else {
        return Err(format!("the line holds no \"{struck}\": strike words exactly as they read, inside the thread's line"));
    };
    let old = std::mem::replace(line, written.clone());
    let mut changes = Vec::new();
    if let Place::Task(at, nth) = place {
        changes.push(KeptPlanChange { kind: "renamed".into(), id: plan.groups[at].tasks[nth].id.clone(), other: old });
    }
    next.version = plan.version + 1;
    next.recorded_at = now.to_string();
    next.asked_version = next.version;
    next.approved_at = None;
    next.set_aside_at = None;
    next.changes = Some(changes);
    Ok((next, written))
}

impl<H, V, W> Fleet<H, V, W>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    /// The Job's newest plan, as margin threads name it in place of a page.
    pub(super) async fn margin_plan(&self, id: &str) -> Result<MarginPage, Refusal> {
        let plan = self.store().lock().await.session_plan(id).map_err(|why| self.ledger_fault(why))?;
        let plan = plan.ok_or_else(|| self.hosted_refusal(MARGIN_NO_PAGE, "this job has recorded no plan"))?;
        Ok(MarginPage {
            path: PLAN_DOCUMENT.to_string(),
            round: RoundPage { name: PLAN_DOCUMENT.to_string(), title: PLAN_TITLE.to_string() },
            written: None,
            newest: None,
            revisions: plan.version as usize,
            plan: Some(plan),
        })
    }

    /// Each thread on the plan found again on `plan`, its newest version. A thread is only kept where it moved.
    pub(crate) async fn plan_margins_found_again(&self, id: &str, plan: &KeptPlan) {
        let mut store = self.store().lock().await;
        let Ok(threads) = store.margin_threads(id, Some(PLAN_DOCUMENT)) else { return };
        let moved: Vec<KeptMarginThread> = threads.into_iter().filter_map(|thread| found_again(plan, thread)).collect();
        if !moved.is_empty() {
            let _ = store.keep_margin_threads(id, &moved);
        }
    }

    /// Accept on a plan thread: the Job told, then the next version recorded with the edit, **pending as the plan
    /// was**, so his one approval still answers it.
    pub(super) async fn plan_suggestion_accepted(self: Arc<Self>, id: &str, mut thread: KeptMarginThread, page: MarginPage) -> Result<MarginThreads, Refusal> {
        let mut suggestion = self.undecided(&thread)?;
        let plan = page.plan.as_ref().ok_or_else(|| self.hosted_fault(MARGIN_UNKEPT, "the job's plan is not kept"))?;
        if !waits_on_him(plan) {
            return Err(self.hosted_refusal(MARGIN_PLAN_APPROVED, "the plan is approved, so an edit on it is no longer his to accept"));
        }
        let mut spot = thread.plan.clone().ok_or_else(|| self.hosted_refusal(MARGIN_PLAN_LINE, &format!("thread `{}` is on no line of the plan", thread.id)))?;
        let _settling = self
            .hosts()
            .settling(id, &format!("margin:{PLAN_DOCUMENT}"))
            .ok_or_else(|| self.hosted_refusal(MARGIN_BUSY, "the plan is being edited now"))?;
        let now = self.now().as_str().to_string();
        let (next, line) = edited(plan, &spot, &suggestion.struck, &suggestion.added, &now)
            .map_err(|why| self.hosted_refusal(MARGIN_NO_SUGGESTION, &format!("the edit no longer fits the plan: {why}")))?;
        let told = format!(
            "He accepted your edit on thread {} of the plan: \"{}\" now reads \"{}\". Plan v{} holds it, and waits on his approval as the \
             plan did. Build on it, and record the plan again only for a change of your own.",
            thread.id, suggestion.struck, suggestion.added, next.version
        );
        let said = format!("Accepted the change on \"{}\" in {PLAN_TITLE}", thread.quote);
        let round = Round { kind: MarginRoundKind::Accepted, said, told, threads: vec![thread.id.clone()], notes: Vec::new() };
        self.round_sent(id, &page.round, round).await?;
        // The line reads as edited, so the version kept next finds it: a task renamed is followed by its new title.
        if thread.quote.contains(&suggestion.struck) {
            thread.quote = thread.quote.replacen(&suggestion.struck, &suggestion.added, 1);
        } else if suggestion.struck.contains(&thread.quote) {
            thread.quote = suggestion.added.clone();
        }
        if spot.task.is_some() {
            spot.task = Some(line);
        }
        thread.plan = Some(spot);
        suggestion.decided = Some(String::from("accepted"));
        suggestion.decided_at = Some(self.instant().as_str().to_string());
        suggestion.decided_revision = Some(next.version);
        thread.suggestion = Some(suggestion);
        thread.state = state_word(MarginState::Answered).to_string();
        let origin = {
            let mut store = self.store().lock().await;
            store.keep_session_plan(id, &next).map_err(|why| self.ledger_fault(why))?;
            store.keep_margin_threads(id, std::slice::from_ref(&thread)).map_err(|why| self.ledger_fault(why))?;
            store.session(id).map_err(|why| self.ledger_fault(why))?.map(|session| session.origin)
        };
        self.plan_margins_found_again(id, &next).await;
        // The thread places an approved plan by the row of its version, as a recording puts one.
        if origin.as_deref() == Some("bridge") {
            self.row_put(id, SessionRow::Plan { id: self.row_id(id), at: self.instant(), version: next.version }).await;
        }
        self.margins_moved(id).await;
        let _ = self.published_hosted(id).await;
        self.margin_threads_of(id, PLAN_DOCUMENT).await
    }
}
