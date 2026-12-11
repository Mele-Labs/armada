//! What an agent is told after it acts on its own Session through the door.
//!
//! The row grows with every attachment, 10 KB at the median and past 60 KB for a long Session, and
//! an agent pastes each answer into its context for good. The receipt is the session id and what
//! the act set, so it weighs the same on the first call and the thousandth. Bridge's route answers
//! the row as it always did: the door alone sets [`crate::door::DoorCalled`].

use ipc::{SessionRecord, WaitingSource};
use serde::Serialize;

#[derive(Serialize)]
pub(crate) struct Receipt<'a> {
    session_id: &'a str,
    #[serde(flatten)]
    set: Set<'a>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Set<'a> {
    WaitingFor {
        waiting_for: Vec<Item<'a>>,
        /// Fleet's own items on the same list, read-only to the agent. Left off when there are none.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        fleet: Vec<FleetItem<'a>>,
    },
    Window {
        window: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        title: Option<&'a str>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        takes: Vec<&'a str>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        steps: Vec<&'a str>,
    },
    Withdrawn {
        withdrawn: &'a str,
    },
    Sketch {
        sketch: &'a str,
    },
    /// The id the part was kept under, which a later `add_part` with it revises.
    Part {
        part: String,
    },
    File {
        path: &'a str,
    },
    Plan {
        #[serde(skip_serializing_if = "Option::is_none")]
        plan: Option<PlanReceipt<'a>>,
    },
    Asked {
        #[serde(skip_serializing_if = "Option::is_none")]
        asked: Option<&'a str>,
    },
    Drafted {
        #[serde(skip_serializing_if = "Option::is_none")]
        draft: Option<&'a str>,
    },
    /// The id of the item the proposed component waits on him as.
    Component {
        #[serde(skip_serializing_if = "Option::is_none")]
        component: Option<&'a str>,
    },
    Handoff {
        #[serde(skip_serializing_if = "Option::is_none")]
        handoff: Option<&'a str>,
    },
    Workflow {
        #[serde(skip_serializing_if = "Option::is_none")]
        workflow: Option<&'a str>,
        #[serde(skip_serializing_if = "Option::is_none")]
        workflow_step: Option<u32>,
        skipped_steps: &'a [u32],
    },
    Copy {
        #[serde(skip_serializing_if = "Option::is_none")]
        workflow: Option<&'a str>,
        own: bool,
        steps: Vec<&'a str>,
        lifecycles: Vec<&'a str>,
        rules: Vec<&'a str>,
        changes: Vec<&'a str>,
    },
    /// Every open ask in the order he is shown them, with why.
    NeedsFirst {
        needs_first: Vec<Placed<'a>>,
    },
    Done {
        done: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        done_since: Option<&'a str>,
        /// Where the call was held rather than taken: the group whose gate is open.
        #[serde(skip_serializing_if = "Option::is_none")]
        held: Option<String>,
        /// The retro's question, on the call that made the claim whose retro is still to be written. Its reply is
        /// read off the thread, so asking wakes nothing (owner, 10 Dec 2026).
        #[serde(skip_serializing_if = "Option::is_none")]
        retro_asks: Option<&'static str>,
    },
}

/// What `all_done` asks for the claim's retro. **One fixed message**, so no model writes to it.
const RETRO_ASKS: &str = "What got in your way in this job? Say it in your reply, one line per thing, or 'nothing'.";

/// What the agent reads when its plan is recorded and not yet put to the person, ahead of each
/// window that holds it.
const PLAN_HELD: &str = "The owner is not asked to approve this plan until he has approved every page you showed. A page you changed after showing it waits until you show it again with show_window.";

/// What the agent reads when its plan waits on the Job that started it, not on the owner (armada-iima).
const PLAN_WITH_PARENT: &str = "This plan waits on the Job that started you: it approves it, or passes it up to the owner.";

/// What the agent reads when its plan waits on its project's first mate first.
const PLAN_WITH_FIRST_MATE: &str = "This plan waits on your project's first mate: it approves it, or passes it up to the owner.";

/// What the agent reads when its plan stands as it is recorded: its step does not ask, or the owner
/// already approved what the step lists. Without it the agent waits on a card he is never shown.
const PLAN_STANDS: &str = "This plan stands approved as recorded: its step does not ask the owner, or he already approved what it lists, so Fleet puts no plan to him. Carry on with its tasks, and do not wait for or ask about its approval.";

/// What settles a window that holds the plan, said after its address.
fn settled_by(why: ipc::PlanHoldWhy) -> &'static str {
    match why {
        ipc::PlanHoldWhy::Unapproved => "not approved since you last showed it. It is in his Needs you list, and his Approve settles it. A walk he has moved past is taken back with withdraw_window",
        ipc::PlanHoldWhy::Changing => "you are changing it. The end of your turn settles it",
        ipc::PlanHoldWhy::Changed => "changed since you last showed it. Show it again with show_window when it is ready, and his Approve settles it",
        ipc::PlanHoldWhy::Walk => "the walk this plan names. Show it with show_window if you have not, and his Approve settles it",
    }
}

/// Who the plan `version` waits on before the owner: the Job that started this one, or the first mate.
fn plan_waits_on(record: &SessionRecord, version: u32) -> Option<&'static str> {
    let id = format!("plan:{version}");
    let asks = |items: &[ipc::WaitingItem]| items.iter().any(|item| item.source == WaitingSource::Plan && item.id == id);
    if asks(&record.with_parent) {
        Some(PLAN_WITH_PARENT)
    } else if asks(&record.with_first_mate) {
        Some(PLAN_WITH_FIRST_MATE)
    } else {
        None
    }
}

/// [`PLAN_HELD`], then each window that holds the plan and what settles it.
fn plan_held(held_by: &[ipc::PlanHold]) -> String {
    let windows = held_by.iter().map(|one| format!(" {}: {}.", one.url, settled_by(one.why)));
    std::iter::once(String::from(PLAN_HELD)).chain(windows).collect()
}

/// The plan as the agent needs it back: the version, and each group and task with the id Fleet gave
/// it, which the agent sends again to keep it the same one through a rename.
#[derive(Serialize)]
struct PlanReceipt<'a> {
    version: u32,
    /// What the agent does with the tasks below: they are its task list, word for word.
    task_list: &'static str,
    /// Said while the plan is recorded but not yet put to the person, so the agent does not tell him
    /// it waits on his approval.
    #[serde(skip_serializing_if = "Option::is_none")]
    held: Option<String>,
    /// Said where the plan waits on the Job above or the first mate, so the agent does not tell the owner it waits on him.
    #[serde(skip_serializing_if = "Option::is_none")]
    waits_on: Option<&'static str>,
    /// Said where the plan was approved as it was recorded, so the agent goes on rather than waiting.
    #[serde(skip_serializing_if = "Option::is_none")]
    stands: Option<&'static str>,
    groups: Vec<GroupReceipt<'a>>,
}

#[derive(Serialize)]
struct GroupReceipt<'a> {
    id: &'a str,
    title: &'a str,
    tasks: Vec<TaskReceipt<'a>>,
}

#[derive(Serialize)]
struct TaskReceipt<'a> {
    id: &'a str,
    title: &'a str,
}

/// An item as the agent set it, so a reply shows what Fleet made of its `act`, `options` and `steps`.
#[derive(Serialize)]
struct Item<'a> {
    id: &'a str,
    text: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    act: Option<&'a ipc::WaitingAct>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    options: &'a [ipc::WaitingOption],
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    approves: bool,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    steps: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    artifact: Option<&'a str>,
    /// Kept, and waiting on the Job that started this one before the person.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    with_parent: bool,
    /// Kept, and waiting on the first mate of this Job's project before the person.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    with_first_mate: bool,
}

/// One open ask in its place, as `order_waiting` answers it: mine or Fleet's, and why it stands there.
#[derive(Serialize)]
struct Placed<'a> {
    id: &'a str,
    why: &'a str,
}

/// An item Fleet put on the list, as the agent reads it: what kind, and its one line. Never the agent's.
#[derive(Serialize)]
struct FleetItem<'a> {
    id: &'a str,
    kind: WaitingSource,
    text: &'a str,
}

impl<'a> Receipt<'a> {
    /// The agent's own items as Fleet kept them: one of Fleet's that names the same target wins, and
    /// the agent's is then not among them. Fleet's items follow apart, so the count matches Bridge's.
    /// **One held for the Job above or the first mate is kept too**, and listed with `with_parent` or `with_first_mate`: left off, a Job read
    /// its kept question as dropped and asked the person again.
    pub(crate) fn waiting_for(record: &'a SessionRecord) -> Self {
        let his = record.waiting_for.iter().map(|item| (item, false, false));
        let above = record.with_parent.iter().map(|item| (item, true, false));
        let mate = record.with_first_mate.iter().map(|item| (item, false, true));
        let waiting_for = his
            .chain(above)
            .chain(mate)
            .filter(|(item, ..)| item.source == WaitingSource::Agent)
            .map(|(item, with_parent, with_first_mate)| Item {
                id: &item.id,
                text: &item.text,
                act: item.act.as_ref(),
                options: &item.options,
                approves: item.approves,
                steps: &item.steps,
                artifact: item.artifact.as_deref(),
                with_parent,
                with_first_mate,
            })
            .collect();
        let fleet = record
            .waiting_for
            .iter()
            .filter(|item| item.source != WaitingSource::Agent)
            .map(|item| FleetItem { id: &item.id, kind: item.source, text: &item.text })
            .collect();
        Receipt::of(record, Set::WaitingFor { waiting_for, fleet })
    }

    /// The Job's open asks in their order, each with why: Fleet serves them in that order.
    pub(crate) fn needs_first(record: &'a SessionRecord) -> Self {
        let needs_first = record.waiting_for.iter().map(|item| Placed { id: &item.id, why: &item.why }).collect();
        Receipt::of(record, Set::NeedsFirst { needs_first })
    }

    pub(crate) fn window(record: &'a SessionRecord, show: &'a ipc::ShowWindow) -> Self {
        let set = Set::Window {
            window: &show.url,
            title: show.title.as_deref(),
            takes: show
                .variations
                .iter()
                .map(|take| take.name.as_str())
                .collect(),
            steps: show.steps.iter().map(|step| step.say.as_str()).collect(),
        };
        Receipt::of(record, set)
    }

    pub(crate) fn withdrawn(record: &'a SessionRecord, withdraw: &'a ipc::WithdrawWindow) -> Self {
        Receipt::of(record, Set::Withdrawn { withdrawn: withdraw.url.trim() })
    }

    pub(crate) fn sketch_withdrawn(record: &'a SessionRecord, withdraw: &'a ipc::WithdrawSketch) -> Self {
        Receipt::of(record, Set::Withdrawn { withdrawn: withdraw.title.trim() })
    }

    pub(crate) fn document_withdrawn(record: &'a SessionRecord, withdraw: &'a ipc::WithdrawDocument) -> Self {
        Receipt::of(record, Set::Withdrawn { withdrawn: withdraw.path.trim() })
    }

    pub(crate) fn draft_withdrawn(record: &'a SessionRecord, withdraw: &'a ipc::WithdrawDraft) -> Self {
        Receipt::of(record, Set::Withdrawn { withdrawn: withdraw.draft.trim() })
    }

    pub(crate) fn quiz_withdrawn(record: &'a SessionRecord, withdraw: &'a ipc::WithdrawQuiz) -> Self {
        Receipt::of(record, Set::Withdrawn { withdrawn: withdraw.round.trim() })
    }

    pub(crate) fn prototype(record: &'a SessionRecord, show: &'a ipc::ShowPrototype) -> Self {
        Receipt::of(record, Set::Part { part: show.scene.trim().to_string() })
    }

    pub(crate) fn part(record: &'a SessionRecord, add: &'a ipc::AddPart) -> Self {
        let kind = match &add.part {
            ipc::NewPart::Drawing { .. } => "drawing",
            ipc::NewPart::Words { .. } => "words",
            ipc::NewPart::Takes { .. } => "takes",
            ipc::NewPart::Buttons { .. } => "buttons",
            ipc::NewPart::Table { .. } => "table",
        };
        let part = add.part.id().map(str::trim).filter(|id| !id.is_empty()).unwrap_or(kind).to_string();
        Receipt::of(record, Set::Part { part })
    }

    pub(crate) fn sketch(record: &'a SessionRecord, show: &'a ipc::ShowSketch) -> Self {
        Receipt::of(record, Set::Sketch { sketch: show.title.trim() })
    }

    /// The path as Fleet resolved it: the file the agent showed last, which is the row with the
    /// latest `shown`. The body's own path may be relative, and the agent should learn the real one.
    pub(crate) fn file(record: &'a SessionRecord, show: &'a ipc::ShowFile) -> Self {
        let path = record
            .attachments
            .iter()
            .filter(|one| one.kind == "artifact" && one.detail.get("form").map(String::as_str) == Some("file"))
            .filter_map(|one| Some((one.detail.get("shown")?, one.target.as_str())))
            .max_by_key(|(shown, _)| *shown)
            .map_or(show.path.trim(), |(_, target)| target);
        Receipt::of(record, Set::File { path })
    }

    pub(crate) fn plan(record: &'a SessionRecord) -> Self {
        let plan = record.plan.as_ref().map(|plan| PlanReceipt {
            version: plan.version,
            task_list: ipc::TASK_LIST_IS_THE_PLAN,
            // Only a window or page Fleet names holds the plan: one it does not put to the owner may be the Job above's
            // or the first mate's to approve, and no page holds that one (armada-iima).
            held: (!plan.approved && !plan.held_by.is_empty()).then(|| plan_held(&plan.held_by)),
            waits_on: (!plan.approved).then(|| plan_waits_on(record, plan.version)).flatten(),
            stands: plan.approved.then_some(PLAN_STANDS),
            groups: plan
                .groups
                .iter()
                .map(|group| GroupReceipt {
                    id: &group.id,
                    title: &group.title,
                    tasks: group.tasks.iter().map(|task| TaskReceipt { id: &task.id, title: &task.text }).collect(),
                })
                .collect(),
        });
        Receipt::of(record, Set::Plan { plan })
    }

    /// The newest open question at the place the agent named.
    pub(crate) fn asked(record: &'a SessionRecord, ask: &ipc::AskInWindow) -> Self {
        let asked = record
            .waiting_for
            .iter()
            .rev()
            .filter(|item| item.source == WaitingSource::WindowAsk)
            .find(|item| {
                item.place.as_ref().is_some_and(|place| {
                    place.url == ask.url.trim() && place.selector == ask.selector.trim()
                })
            })
            .map(|item| item.id.as_str());
        Receipt::of(record, Set::Asked { asked })
    }

    /// The newest open draft under the title the agent gave it. The item's text is Fleet's question, so the
    /// title is read from the artifact the item names, `draft:<title>`.
    pub(crate) fn drafted(record: &'a SessionRecord, draft: &ipc::ProposeDraft) -> Self {
        let drafted = record
            .waiting_for
            .iter()
            .rev()
            .filter(|item| item.source == WaitingSource::Draft)
            .find(|item| item.artifact.as_deref().and_then(|key| key.strip_prefix("draft:")) == Some(draft.title.trim()))
            .map(|item| item.id.as_str());
        Receipt::of(record, Set::Drafted { draft: drafted })
    }

    /// The item a proposed component raised.
    pub(crate) fn proposed(record: &'a SessionRecord, proposed: &ipc::ProposeComponent) -> Self {
        let text = format!("Approve the {} component?", proposed.component.name.trim());
        let component = record
            .waiting_for
            .iter()
            .rev()
            .filter(|item| item.source == WaitingSource::Component)
            .find(|item| item.text == text)
            .map(|item| item.id.as_str());
        Receipt::of(record, Set::Component { component })
    }

    /// The handoff card the brief raised: the newest open one.
    pub(crate) fn handed(record: &'a SessionRecord) -> Self {
        let handoff = record
            .waiting_for
            .iter()
            .rev()
            .find(|item| item.source == WaitingSource::Handoff)
            .map(|item| item.id.as_str());
        Receipt::of(record, Set::Handoff { handoff })
    }

    /// The workflow the Job follows and the steps skipped, after either was set.
    pub(crate) fn workflow(record: &'a SessionRecord) -> Self {
        let set = Set::Workflow {
            workflow: record.workflow.as_deref(),
            workflow_step: record.workflow_step,
            skipped_steps: &record.skipped_steps,
        };
        Receipt::of(record, set)
    }

    /// The Job's copy as ids and one line each change: the text of a piece is the Job's to ask for with
    /// `get_job_copy`, so it is not said again here.
    pub(crate) fn copy(copy: &'a ipc::JobCopy) -> Self {
        Receipt {
            session_id: copy.session_id.as_str(),
            set: Set::Copy {
                workflow: copy.workflow.as_ref().map(|workflow| workflow.as_str()),
                own: copy.own,
                steps: copy.steps.iter().map(|step| step.id.as_str()).collect(),
                lifecycles: copy.lifecycles.iter().map(|piece| piece.id.as_str()).collect(),
                rules: copy.rules.iter().map(|piece| piece.id.as_str()).collect(),
                changes: copy.changes.iter().map(|change| change.text.as_str()).collect(),
            },
        }
    }

    pub(crate) fn done(record: &'a SessionRecord) -> Self {
        let done_since = record.done_since.as_ref().map(|at| at.as_str());
        let held = record.plan.as_ref().and_then(|plan| {
            let held = plan.held.as_ref()?;
            let group = plan.groups.iter().find(|group| group.id == held.group)?;
            Some(format!("on the gate of \"{}\" ({}). Fleet finishes the Job when it closes.", group.title, group.gate.word()))
        });
        // The done item is in his list, or the one held for the Job above.
        let pending = record
            .waiting_for
            .iter()
            .chain(&record.with_parent)
            .filter_map(|item| item.done.as_ref())
            .any(|claim| claim.retro == Some(ipc::ClaimRetro::Pending));
        Receipt::of(
            record,
            Set::Done {
                done: done_since.is_some(),
                done_since,
                held,
                retro_asks: pending.then_some(RETRO_ASKS),
            },
        )
    }

    fn of(record: &'a SessionRecord, set: Set<'a>) -> Self {
        Receipt {
            session_id: record.id.as_str(),
            set,
        }
    }
}
