//! A Job reads and commands the Jobs it started. `docs/concepts/session/a-job-that-started-jobs.md`.
//!
//! **Neither call names the Job it is for.** Fleet places the caller by its connection, as
//! `start_another_session` does, and a Job's children are the Jobs its `started_to` attachments
//! name. **A read answers the whole tree below the caller**, each Job with `started_by`, the Job that
//! started it; **a command is for any Job in that tree**, so a call that places no hosted Job is refused,
//! and so is an entry naming a Job that is not below the caller.

use serde::{Deserialize, Serialize};

use crate::session_plan::SessionPlan;
use crate::session_summary::SessionSummary;
use crate::session_waits::{SessionWait, StartAfter, StartBase, StartCondition};
use crate::sessions::{SessionId, SessionRecord, SessionStanding, SessionState, WaitingItem};

/// The refusal of a read or a command whose call places no hosted Job. Here because the route
/// answers a whole batch with it.
pub const STARTED_UNPLACED: &str = "fleet.started_unplaced";

/// The workflow step a child is on, and what that step waits for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartedStep {
    /// The step's index in the workflow.
    pub index: u32,
    /// The step's label, as the rail draws it.
    pub label: String,
    /// What the step waits for, one sentence for each end that has not come: `Waiting on PR #812: Approved`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting_on: Vec<String>,
}

/// How a child ended, and what it said it achieved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartedResult {
    /// Why it ended, as the ledger has it: `closed` for an end by Fleet or a person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_reason: Option<String>,
    /// What the agent said the Job achieved with `all_done`. Absent where it never said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
}

/// One Job below the caller, in one answer: who started it, where it stands, what it waits on and who
/// for, its pull requests, and its result once it ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartedJob {
    /// Its id, title, state, branch and pull requests, as `list_sessions` gives them.
    #[serde(flatten)]
    pub summary: SessionSummary,
    /// The Job that started it: the caller for a child, the child for a grandchild.
    pub started_by: SessionId,
    /// What it is doing. Absent for a Job Fleet has read nothing of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standing: Option<SessionStanding>,
    /// It waits on its start card for the person to press Start.
    pub held: bool,
    /// The person or a Job paused it: it holds no slot and runs no turn.
    pub paused: bool,
    /// The step of its workflow it is on. Absent for a Job on no workflow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<StartedStep>,
    /// What it waits on the person for, the items Needs you shows for it, Fleet's own among them
    /// (`start:<id>`, `unsent:<id>`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting_for: Vec<WaitingItem>,
    /// What it asks that waits on the Job above it first, kept off the person's Needs you: settle each with `answer` or
    /// `approve`, or hand it to him with `pass_up`. Since 1 Dec 2026.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with_parent: Vec<WaitingItem>,
    /// What it holds for its project's first mate first, kept off the person's Needs you: the first mate settles each with
    /// `answer` or `approve`, or hands it to him with `pass_up`, and he gets one it drops by itself after 15 minutes. Since 2 Dec 2026.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with_first_mate: Vec<WaitingItem>,
    /// The Job it waits on before it starts, and the condition. Absent once it has started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits: Option<SessionWait>,
    /// The waits after the first, for a Job that waits on several: it starts when `waits` and each of these
    /// hold. Empty for a Job that waits on one, and once it has started.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also_waits: Vec<SessionWait>,
    /// It waits on no Job, and no place is free below its parent for it: it begins by itself when one frees.
    #[serde(default, skip_serializing_if = "is_false")]
    pub queued_for_place: bool,
    /// Present once it ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<StartedResult>,
    /// The plan it asks the Job above it, or its first mate, to approve: headline, groups, tasks and gates, so the
    /// approval is read before it is given. Present only while `with_parent` or `with_first_mate` holds that ask.
    /// Since 7 Dec 2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<SessionPlan>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl StartedJob {
    /// `record` as a line, started by `started_by`. `step` is the label of the step it is on, which the record
    /// carries as an index; `said` is its `all_done` summary, which a record of an ended Job does not.
    pub fn of(record: &SessionRecord, started_by: SessionId, step: Option<String>, said: Option<String>) -> StartedJob {
        let ended = record.state == SessionState::Ended;
        let asks_plan = record.plan.as_ref().map(|plan| format!("plan:{}", plan.version));
        let plan_asked =
            asks_plan.is_some_and(|asks| record.with_parent.iter().chain(&record.with_first_mate).any(|item| item.id == asks));
        StartedJob {
            summary: SessionSummary::of(record),
            started_by,
            standing: record.standing,
            held: record.hosted.as_ref().is_some_and(|hosted| hosted.start.is_some()),
            paused: record.hosted.as_ref().is_some_and(|hosted| hosted.paused.is_some()),
            step: record.workflow_step.zip(step).map(|(index, label)| StartedStep {
                index,
                label,
                waiting_on: record.workflow_waiting_on.clone(),
            }),
            waiting_for: record.waiting_for.clone(),
            with_parent: record.with_parent.clone(),
            with_first_mate: record.with_first_mate.clone(),
            waits: record.waits.clone(),
            also_waits: record.also_waits.clone(),
            queued_for_place: record.queued_for_place,
            result: ended.then(|| StartedResult {
                end_reason: record.end_reason.clone(),
                summary: said.or_else(|| record.done_summary.clone()),
            }),
            plan: record.plan.clone().filter(|_| plan_asked),
        }
    }
}

/// `list_started_sessions`: every Job below the caller, each child followed by its own descendants,
/// oldest first at each level. Answered with this.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartedSessions {
    pub jobs: Vec<StartedJob>,
}

/// What a Job does to a Job below it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartedAct {
    /// End a child still held on its start card or waiting on another Job, with no agent ever run.
    /// Refused for one that has begun.
    Withdraw,
    /// End a live child. Needs `why`, which the child is told.
    End,
    /// Pause a child: it gives up its slot and keeps its context.
    Pause,
    /// Resume a paused child.
    Resume,
    /// Change the condition a waiting child starts on, or where it starts from, or the Jobs it waits on.
    Change,
    /// Drop a waiting child's wait: its card stays held for the person and waits on nothing.
    Drop,
    /// Press Start on a Job still held on its start card, as the person's press does.
    Start,
    /// Stop the Job's current turn, as Bridge's Stop does. The Job stays live.
    Stop,
    /// Set the Job's `model`, `effort` and `workflow`, each as the person's own pick does.
    Set,
    /// Answer an item in the Job's `waiting_for` that asks a question. The answer is marked as the caller's.
    Answer,
    /// Approve an item the Job raised with `approves: true`, or its plan, as the person's Approve does. Marked as the caller's.
    Approve,
    /// Hand an item held for the caller to the person: the same item waits in his Needs you on the Job's own row, and
    /// his answer goes to the Job.
    PassUp,
}

impl StartedAct {
    /// The word the act goes by on the wire and in a refusal.
    pub fn word(self) -> &'static str {
        match self {
            StartedAct::Withdraw => "withdraw",
            StartedAct::End => "end",
            StartedAct::Pause => "pause",
            StartedAct::Resume => "resume",
            StartedAct::Change => "change",
            StartedAct::Drop => "drop",
            StartedAct::Start => "start",
            StartedAct::Stop => "stop",
            StartedAct::Set => "set",
            StartedAct::Answer => "answer",
            StartedAct::Approve => "approve",
            StartedAct::PassUp => "pass_up",
        }
    }
}

/// One entry of `command_started_sessions`: an act on one Job below the caller.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartedCommand {
    /// The Job. Refused where it is not below the caller.
    pub session_id: SessionId,
    pub act: StartedAct,
    /// Why, for `end`: the child is told it. Required there and ignored elsewhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// For `change`: when the child starts. As `change_waiting`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<StartCondition>,
    /// For `change`: where the child starts from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<StartBase>,
    /// For `change`: **the Jobs the child waits on, every one a wait of its own**, replacing the waits it has.
    /// It starts when each holds. A single `condition` or `base` is for a child that waits on one Job, and is
    /// refused for one that waits on several, and with `waits`. Since 30 Nov 2026.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waits: Vec<StartAfter>,
    /// For `answer` and `approve`: the id of the item in the Job's `waiting_for`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_id: Option<String>,
    /// For `answer`: an index into the item's options, as `answer_waiting`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<u32>,
    /// For `answer`: the answer in words, as `answer_waiting`'s `text`. Read under `words` too, the name the refusal
    /// and the kept answer use, so a caller who sends either is heard.
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "words")]
    pub text: Option<String>,
    /// For `set`: the model the Job's next turn runs on. An empty string clears the pick.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// For `set`: the effort the Job's next turn runs on. An empty string clears the pick.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// For `set`: a workflow id the Job's repository holds. An empty string clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
    /// For `start`: how the work lands, read where the Job's workflow asks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery: Option<crate::DeliveryChoice>,
}

/// `command_started_sessions`' body: the entries, each done as a call of its own would be, in order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartedCommands {
    pub commands: Vec<StartedCommand>,
}

/// What a call with `commands` answers: one entry per command, in the order given.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StartedAnswers {
    pub commands: Vec<StartedAnswer>,
}

/// One entry of [`StartedAnswers`]: `done` with the child as it now stands, or `refused` with the
/// reason. Exactly one is present.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StartedAnswer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<StartedJob>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<crate::WireError>,
}
