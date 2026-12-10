//! What a Job may do to the Jobs it started, decided on values. `docs/concepts/session/a-job-that-started-jobs.md`.
//!
//! **A Job below the caller is one its own `started_to` attachments name, or one a Job below it
//! names**: a fork, a sibling and another Job's child are none of its. The effects are `session_host::commanding`'s;
//! what is decided here needs no store, so the acceptance test calls it.

use std::time::Duration;

use core_model::Timestamp;
use ipc::{
    Attachment, AttachmentState, DeliveryChoice, StartAfter, StartBase, StartCondition, StartedAct, StartedCommand, WaitingActKind,
    WaitingItem, WaitingSource,
};

/// The attachment on a starter that names the Job it started.
pub const STARTED_TO: &str = "started_to";
/// The attachment on a started Job that names its starter.
pub const STARTED_BY: &str = "started_by";
/// `detail` on a started Job's `started_by` row, `"true"` where it was started to land last
/// (`StartAnotherSession::yields`): its clashes are settled with the other Job first and told to neither.
pub const YIELDS: &str = "yields";

/// An entry names a Job that is not below the caller.
pub const NOT_YOURS: &str = "fleet.started_not_yours";
/// A withdraw of a Job that has begun.
pub const BEGUN: &str = "fleet.started_begun";
/// A withdraw of a Job that has ended.
pub const ENDED: &str = "fleet.started_ended";
/// An end with no reason to tell the Job.
pub const NEEDS_WHY: &str = "fleet.started_needs_why";
/// A change that changes nothing.
pub const NEEDS_CHANGE: &str = "fleet.started_needs_change";
/// A set that names no model, effort or workflow.
pub const NEEDS_SET: &str = "fleet.started_needs_set";
/// An answer or an approve that names no item.
pub const NEEDS_ITEM: &str = "fleet.started_needs_item";
/// An answer with neither a choice nor words.
pub const NEEDS_ANSWER: &str = "fleet.started_needs_answer";
/// A set naming a model that is not switched on.
pub const UNKNOWN_MODEL: &str = "fleet.started_unknown_model";
/// A set naming an effort Fleet does not know.
pub const UNKNOWN_EFFORT: &str = "fleet.started_unknown_effort";
/// An answer to an item that is not a question the Job asked.
pub const NOT_ANSWERABLE: &str = "fleet.started_not_answerable";
/// An approve of an item that does not ask for approval.
pub const NOT_APPROVABLE: &str = "fleet.started_not_approvable";
/// A pass_up of an item that is not held for the caller: one the person sees already, or one that is gone.
pub const NOT_HELD: &str = "fleet.started_not_held";
/// A command whose task ended before it answered.
pub const ABORTED: &str = "fleet.started_aborted";

/// One Job below the caller, and the two facts a ruling reads of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Child {
    pub id: String,
    /// It has not ended.
    pub live: bool,
    /// An agent has run in it: it is neither held on its start card nor waiting on another Job.
    pub begun: bool,
}

/// What Fleet does for one command, once it is ruled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Do {
    Withdraw,
    End { why: String },
    Pause,
    Resume,
    Change { condition: Option<StartCondition>, base: Option<StartBase>, waits: Vec<StartAfter> },
    Drop,
    Start { delivery: Option<DeliveryChoice> },
    Stop,
    Set { model: Option<String>, effort: Option<String>, workflow: Option<String> },
    Answer { item_id: String, choice: Option<u32>, text: Option<String> },
    Approve { item_id: String },
    PassUp { item_id: String },
}

/// Why a command is not done: a code of its own and a sentence that says so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub code: &'static str,
    pub said: String,
}

/// The ids of the Jobs `attachments`, a starter's, name as started, oldest first and once each.
pub fn children_in(attachments: &[Attachment]) -> Vec<String> {
    let mut named: Vec<&Attachment> = attachments.iter().filter(|one| one.kind == STARTED_TO).collect();
    named.sort_by(|a, b| a.since.as_str().cmp(b.since.as_str()));
    let mut ids: Vec<String> = Vec::new();
    for one in named {
        // A link is `spent`, a fact that stays; one given back names no child.
        if one.state != AttachmentState::GivenBack && !ids.contains(&one.target) {
            ids.push(one.target.clone());
        }
    }
    ids
}

/// `command` against the caller's `children`: what to do, or why not. **The first thing asked is whether
/// the Job is the caller's**, so nothing is learned of another Job's state from the refusal.
pub fn ruled(children: &[Child], command: &StartedCommand) -> Result<Do, Refused> {
    let id = command.session_id.as_str();
    let act = command.act;
    let Some(child) = children.iter().find(|one| one.id == id) else {
        return Err(Refused {
            code: NOT_YOURS,
            said: format!("job {id} is not below this job, so it is not yours to {}", act.word()),
        });
    };
    match act {
        StartedAct::Withdraw if !child.live => Err(Refused { code: ENDED, said: format!("job {id} has ended, so there is nothing to withdraw") }),
        StartedAct::Withdraw if child.begun => {
            Err(Refused { code: BEGUN, said: format!("job {id} has begun, so it cannot be withdrawn; end it instead") })
        }
        StartedAct::Withdraw => Ok(Do::Withdraw),
        StartedAct::End => match command.why.as_deref().map(str::trim).filter(|why| !why.is_empty()) {
            Some(why) => Ok(Do::End { why: why.to_string() }),
            None => Err(Refused { code: NEEDS_WHY, said: format!("ending job {id} needs a why, which the job is told") }),
        },
        StartedAct::Pause => Ok(Do::Pause),
        StartedAct::Resume => Ok(Do::Resume),
        StartedAct::Change if command.condition.is_none() && command.base.is_none() && command.waits.is_empty() => {
            Err(Refused { code: NEEDS_CHANGE, said: format!("changing job {id} needs a condition, a base or the jobs it waits on") })
        }
        StartedAct::Change if !command.waits.is_empty() && (command.condition.is_some() || command.base.is_some()) => Err(Refused {
            code: NEEDS_CHANGE,
            said: format!("changing job {id} takes the jobs it waits on, each with its own condition and base, or one condition or base, and not both"),
        }),
        StartedAct::Change => Ok(Do::Change { condition: command.condition.clone(), base: command.base, waits: command.waits.clone() }),
        StartedAct::Drop => Ok(Do::Drop),
        StartedAct::Start => Ok(Do::Start { delivery: command.delivery }),
        StartedAct::Stop => Ok(Do::Stop),
        StartedAct::Set if command.model.is_none() && command.effort.is_none() && command.workflow.is_none() => {
            Err(Refused { code: NEEDS_SET, said: format!("setting job {id} needs a model, an effort or a workflow") })
        }
        StartedAct::Set => Ok(Do::Set { model: command.model.clone(), effort: command.effort.clone(), workflow: command.workflow.clone() }),
        StartedAct::Answer | StartedAct::Approve | StartedAct::PassUp => {
            let Some(item_id) = command.item_id.as_deref().map(str::trim).filter(|item| !item.is_empty()) else {
                return Err(Refused { code: NEEDS_ITEM, said: format!("{} on job {id} needs the id of the item it is for", act.word()) });
            };
            let item_id = item_id.to_string();
            let words = command.text.as_deref().map(str::trim).filter(|text| !text.is_empty());
            match act {
                StartedAct::Answer if command.choice.is_none() && words.is_none() => {
                    Err(Refused { code: NEEDS_ANSWER, said: format!("answering job {id} needs `choice` or `words`") })
                }
                StartedAct::Answer => Ok(Do::Answer { item_id, choice: command.choice, text: words.map(str::to_string) }),
                StartedAct::PassUp => Ok(Do::PassUp { item_id }),
                _ => Ok(Do::Approve { item_id }),
            }
        }
    }
}

/// Whether `item` was raised on the Job's own, and not passed up to the person or raised in reply to words he wrote to the
/// Job, the last of `incoming` before it.
fn raised_unprompted(item: &WaitingItem, passed_up: &[String], incoming: &[(String, bool)]) -> bool {
    if passed_up.iter().any(|one| *one == item.id) {
        return false;
    }
    let since = item.since.as_str();
    let last = incoming.iter().filter(|(at, _)| at.as_str() <= since).next_back();
    !last.is_some_and(|(_, his)| *his)
}

/// Whether `item`, raised by a Job another Job started, waits on that Job first rather than on the person: a question
/// the agent asked or put on a card, a question that lapsed, or a plan to approve. **His own stay his**: an item passed up
/// to him (`passed_up`), one raised in reply to words he wrote to the Job, the last of `incoming` before it, and
/// anything the Job above cannot settle, such as a command to run, a permission, a walk or a sketch.
pub fn asks_parent_first(item: &WaitingItem, passed_up: &[String], incoming: &[(String, bool)]) -> bool {
    let asks = match item.source {
        WaitingSource::AskCard | WaitingSource::LapsedAsk | WaitingSource::Plan => true,
        WaitingSource::Agent => item.act.as_ref().is_none_or(|act| act.kind == WaitingActKind::Answer),
        _ => false,
    };
    asks && raised_unprompted(item, passed_up, incoming)
}

/// `items` split into the person's and those held for the Job above, each in the order given.
pub fn parent_first(items: Vec<WaitingItem>, passed_up: &[String], incoming: &[(String, bool)]) -> (Vec<WaitingItem>, Vec<WaitingItem>) {
    items.into_iter().partition(|item| !asks_parent_first(item, passed_up, incoming))
}

/// How long an item waits on its project's first mate before it is the person's.
pub const HOLD: Duration = Duration::from_secs(15 * 60);

/// Whether `item`, raised by a Job of a project whose first mate runs, waits on the first mate first: what a parent holds
/// for its Job, and a walk, a draft, a sketch, a document, a preview or a goal met. **His own stay his**: a permission, a
/// sign in, a secret, a command to run, and an item the first mate passed up (`passed_up`), one raised in reply to words
/// he wrote, one at least [`HOLD`] old at `now`, and one whose time does not read, so nothing stays hidden.
pub fn asks_first_mate_first(item: &WaitingItem, passed_up: &[String], incoming: &[(String, bool)], now: &Timestamp) -> bool {
    asks_first_mate_since(item, passed_up, incoming, now, item.since.as_str())
}

/// [`asks_first_mate_first`] with the hold counted from `since`.
fn asks_first_mate_since(item: &WaitingItem, passed_up: &[String], incoming: &[(String, bool)], now: &Timestamp, since: &str) -> bool {
    let first = match item.source {
        WaitingSource::Walk
        | WaitingSource::Draft
        | WaitingSource::Sketch
        | WaitingSource::Component
        | WaitingSource::Document
        | WaitingSource::ReadyToTry
        | WaitingSource::GoalMet => raised_unprompted(item, passed_up, incoming),
        _ => asks_parent_first(item, passed_up, incoming),
    };
    first && lapses_at(since).zip(now.epoch_millis()).is_some_and(|(lapses, now)| now < lapses)
}

/// When `item` began to wait on the first mate: when the Job above passed it up (`parent_passed`, each item's id and the
/// time), where it did, so the first mate has its whole hold for what a lead could not settle, else when it was raised.
pub fn held_for_first_mate_since<'a>(item: &'a WaitingItem, parent_passed: &'a [(String, String)]) -> &'a str {
    let raised = item.since.as_str();
    let millis = |at: &str| Timestamp::from_rfc3339(at).epoch_millis();
    match parent_passed.iter().find(|(id, _)| *id == item.id) {
        Some((_, passed)) if millis(passed) > millis(raised) => passed.as_str(),
        _ => raised,
    }
}

/// When an item raised at `since` stops waiting on the first mate, in milliseconds since the epoch, where `since` reads.
pub fn lapses_at(since: &str) -> Option<i64> {
    let held = i64::try_from(HOLD.as_millis()).unwrap_or(i64::MAX);
    Timestamp::from_rfc3339(since).epoch_millis().map(|since| since.saturating_add(held))
}

/// `items` split into the person's and those held for the project's first mate, each in the order given.
pub fn first_mate_first(
    items: Vec<WaitingItem>,
    passed_up: &[String],
    incoming: &[(String, bool)],
    now: &Timestamp,
) -> (Vec<WaitingItem>, Vec<WaitingItem>) {
    first_mate_first_since(items, passed_up, incoming, now, &[])
}

/// [`first_mate_first`] with each item the Job above passed up held from when it did ([`held_for_first_mate_since`]).
pub fn first_mate_first_since(
    items: Vec<WaitingItem>,
    passed_up: &[String],
    incoming: &[(String, bool)],
    now: &Timestamp,
    parent_passed: &[(String, String)],
) -> (Vec<WaitingItem>, Vec<WaitingItem>) {
    items.into_iter().partition(|item| !asks_first_mate_since(item, passed_up, incoming, now, held_for_first_mate_since(item, parent_passed)))
}
