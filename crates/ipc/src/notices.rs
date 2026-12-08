//! A Fleet notice a person turned off — `set_notice_mute` in `crates/ipc/operations/`.

use serde::{Deserialize, Serialize};

/// A notice Fleet writes to a Session. The word is what a thread row's `notice` carries and what
/// the store keeps a mute under. **Every notice carries one**, so a person can name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Notice {
    /// "slot-N is N commits behind the base."
    BehindBase,
    /// "#N failed its checks at <commit>."
    PrChecksFailed,
    /// "#N conflicts with <base>."
    PrConflicts,
    /// "#N left the merge queue."
    PrDropped,
    /// "#N is unmergeable in the merge queue."
    PrUnmergeable,
    /// "#N merged into <base>", with what to do before `all_done`.
    PrMerged,
    /// "Auto-merge is on for #N."
    PrAutoMerge,
    /// "#N is approved and its checks passed: it is ready to merge."
    PrReadyToMerge,
    /// "#N is in the merge queue."
    PrQueued,
    /// A pull request Fleet opened is this Job's to see merged.
    PrHanded,
    /// "#N: 2 new comments from <login>, in <file>": a human reviewer commented or edited.
    PrComments,
    /// The branch a Session's slot is leased on merged, so the slot is free to reuse.
    SlotFree,
    /// What keeps a Session's slot after its branch merged.
    SlotKept,
    /// The build Fleet and Bridge run moved.
    BuildMoved,
    /// Two Jobs, or a Job and main, wrote the same lines.
    WriteClash,
    /// A slot the Session held was left with work in it.
    SlotStranded,
    /// Main went red and the Session has it to fix.
    MainRed,
    /// The Job stood on a workflow step past its usual time, and is told once what the step waits on.
    RailNudge,
    /// The instructions of the workflow step the Session entered.
    RailStep,
    /// A turn ended with nothing running and nothing asked, and the Session is told to carry on or name what it waits on.
    StopNudge,
    /// A usage rule tripped: context size, idle time or the plan's limit.
    UsageTrip,
    /// The plan's limit ended and the Session is woken.
    LimitWake,
    /// The owner signed the harness in again and the Session its expiry stopped is woken.
    SignInWake,
    /// The owner approved the plan.
    PlanApproved,
    /// Auto land is on and the forge would not turn on auto-merge.
    AutoLandRefused,
    /// Fleet asks for the Job's retro note.
    RetroNote,
    /// A reminder about a reply: it claimed something it had no call for, or it asked in words where the
    /// owner answers by buttons, so the Job is told to ask again with options.
    ReplyClaim,
    /// The context handoff: the brief asked of the old Job, and the carry-on of the new.
    ContextHandoff,
    /// A walk window could not show its page.
    WalkFailed,
    /// A native walk is building from the Job's commit: it reaches him marked Building, and opens once built.
    WalkBuilding,
    /// The owner moved the Session to another workflow.
    WorkflowChanged,
    /// How the work is delivered is being asked.
    DeliveryAsked,
    /// How the work is delivered was chosen.
    DeliveryChosen,
    /// A watch Fleet runs for the Job saw what it was watching for.
    WatchSaw,
    /// The owner taught Armada something the Session should follow from now on.
    Taught,
    /// The backlog gave an issue the Job claimed to someone else.
    IssueLost,
    /// A sketch in a Job's document will not draw.
    DocumentSketch,
    /// Fleet marked a task of the plan from what it saw, or saw one in progress go stale.
    TaskMarked,
    /// A lifecycle rule of the Job told its agent something, or woke it.
    LifecycleRule,
    /// The last instance the Job held open reached an end state.
    LifecyclesClear,
    /// The Operator handed the Job work, merged another into it, or keeps it in touch with another.
    Operator,
    /// The Job that started this one ended it, and said why.
    StartedJobEnded,
    /// A gate of the plan closed, so the group ends.
    GateClosed,
    /// A gate holds: its Checks went red, or `all_done` could not finish when the last gate closed.
    GateHold,
    /// A claim of the Job's in its project's store: an item it waits on, the end of that wait, or a
    /// file another Job writes too.
    Claims,
    /// A pull request that changes the wire types is in the merge queue or merged, and the Job's
    /// branch reads some of them.
    WireChanged,
    /// The machine is loaded and another Job's builds take the turn, so this Job's are paused; or
    /// its turn came and they run again.
    BuildsHeld,
    /// The Job ran one Check red five times in a row, and is told once to read the failure before
    /// the next run, since each run is a full compile.
    RedStreak,
    /// The review tools a rule ran on the Job's pull request all ended: their findings, and what to do with them.
    ReviewChecks,
    /// The person allowed or refused the commands a Requests environment's secrets run.
    SecretCommands,
    /// The person allowed or refused a command or an API write a UAT session asked for, and what a command printed.
    UatAsks,
    /// The person signed a test account in, or skipped it, when Fleet could not.
    AccountSignIn,
    /// The Check bay checked a commit the Job pushed: it passed, or the errors it found, each with its file and line.
    CheckBay,
    /// A standing rule the person or a Job set for every Job, told once on the Job's next turn.
    StandingRule,
}

impl Notice {
    /// Whether the notice is about code going out: a branch, a slot, a pull request, a merge or
    /// the choice of how they are delivered. **A Job on a workflow that carries no code is sent none.**
    pub fn about_code_delivery(self) -> bool {
        matches!(
            self,
            Notice::BehindBase
                | Notice::PrChecksFailed
                | Notice::PrConflicts
                | Notice::PrDropped
                | Notice::PrUnmergeable
                | Notice::PrMerged
                | Notice::PrAutoMerge
                | Notice::PrReadyToMerge
                | Notice::PrQueued
                | Notice::PrHanded
                | Notice::PrComments
                | Notice::SlotFree
                | Notice::SlotKept
                | Notice::WriteClash
                | Notice::SlotStranded
                | Notice::MainRed
                | Notice::AutoLandRefused
                | Notice::DeliveryAsked
                | Notice::DeliveryChosen
                | Notice::WireChanged
                | Notice::ReviewChecks
                | Notice::CheckBay
        )
    }

    /// Whether a project's first mate is told it. **It waits on its own events**, so it hears no word Fleet sends a Job:
    /// only what he taught it, the wake back into a turn a limit or a sign-in cut short, and the answers to its own asks.
    pub fn heard_by_a_first_mate(self) -> bool {
        matches!(
            self,
            Notice::Taught
                | Notice::LimitWake
                | Notice::SignInWake
                | Notice::SecretCommands
                | Notice::UatAsks
                | Notice::AccountSignIn
        )
    }

    /// Whether the notice answers something a person did, such as an approval, a choice, a teaching or
    /// a sign-in. **The week's pace never holds one**: the turn is his, and a Job that missed it would
    /// not carry on. Every other notice is Fleet's own word and waits while the week is ahead.
    pub fn answers_a_person(self) -> bool {
        matches!(
            self,
            Notice::LimitWake
                | Notice::SignInWake
                | Notice::PlanApproved
                | Notice::DeliveryChosen
                | Notice::Taught
                | Notice::WorkflowChanged
                | Notice::ContextHandoff
                | Notice::SecretCommands
                | Notice::UatAsks
                | Notice::AccountSignIn
        )
    }

    /// The notice [`Notice::word`] spells `word`, for one kept by its word. `None` for a word no
    /// notice has. The word is the wire spelling, which `every_notice_carries_the_word_it_is_spelt_as_on_the_wire` holds.
    pub fn of_word(word: &str) -> Option<Notice> {
        serde_json::from_value(serde_json::Value::String(word.to_string())).ok()
    }

    pub fn word(self) -> &'static str {
        match self {
            Notice::BehindBase => "behind_base",
            Notice::PrChecksFailed => "pr_checks_failed",
            Notice::PrConflicts => "pr_conflicts",
            Notice::PrDropped => "pr_dropped",
            Notice::PrUnmergeable => "pr_unmergeable",
            Notice::PrMerged => "pr_merged",
            Notice::PrAutoMerge => "pr_auto_merge",
            Notice::PrReadyToMerge => "pr_ready_to_merge",
            Notice::PrQueued => "pr_queued",
            Notice::PrHanded => "pr_handed",
            Notice::PrComments => "pr_comments",
            Notice::SlotFree => "slot_free",
            Notice::SlotKept => "slot_kept",
            Notice::BuildMoved => "build_moved",
            Notice::WriteClash => "write_clash",
            Notice::SlotStranded => "slot_stranded",
            Notice::MainRed => "main_red",
            Notice::RailNudge => "rail_nudge",
            Notice::RailStep => "rail_step",
            Notice::StopNudge => "stop_nudge",
            Notice::UsageTrip => "usage_trip",
            Notice::LimitWake => "limit_wake",
            Notice::SignInWake => "sign_in_wake",
            Notice::PlanApproved => "plan_approved",
            Notice::AutoLandRefused => "auto_land_refused",
            Notice::RetroNote => "retro_note",
            Notice::ReplyClaim => "reply_claim",
            Notice::ContextHandoff => "context_handoff",
            Notice::WalkFailed => "walk_failed",
            Notice::WalkBuilding => "walk_building",
            Notice::WorkflowChanged => "workflow_changed",
            Notice::DeliveryAsked => "delivery_asked",
            Notice::DeliveryChosen => "delivery_chosen",
            Notice::WatchSaw => "watch_saw",
            Notice::Taught => "taught",
            Notice::IssueLost => "issue_lost",
            Notice::DocumentSketch => "document_sketch",
            Notice::TaskMarked => "task_marked",
            Notice::LifecycleRule => "lifecycle_rule",
            Notice::LifecyclesClear => "lifecycles_clear",
            Notice::Operator => "operator",
            Notice::StartedJobEnded => "started_job_ended",
            Notice::GateClosed => "gate_closed",
            Notice::GateHold => "gate_hold",
            Notice::Claims => "claims",
            Notice::WireChanged => "wire_changed",
            Notice::BuildsHeld => "builds_held",
            Notice::RedStreak => "red_streak",
            Notice::ReviewChecks => "review_checks",
            Notice::SecretCommands => "secret_commands",
            Notice::UatAsks => "uat_asks",
            Notice::AccountSignIn => "account_sign_in",
            Notice::CheckBay => "check_bay",
            Notice::StandingRule => "standing_rule",
        }
    }
}

/// What a mute covers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NoticeScope {
    /// One Job, until a person lifts it.
    Job { session_id: String },
    /// Every Job in a repository, until a person lifts it.
    Repo { manifest_id: String },
    /// One Job, for an hour from the press. Lifting it lifts the Job's mute too.
    Hour { session_id: String },
}

/// `set_notice_mute`' body and answer: mute the notice, or lift the mute.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetNoticeMute {
    pub notice: Notice,
    pub scope: NoticeScope,
    pub muted: bool,
}
