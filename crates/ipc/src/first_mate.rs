//! A project's first mate: the contract the person writes for it, which Fleet keeps in its store and only the person's
//! own route changes. `.armada/documents/first-mate.html`, *Its contract and how it learns*.

use serde::{Deserialize, Serialize};

fn is_false(value: &bool) -> bool {
    !*value
}

/// `get_first_mate` and `save_first_mate`: one project's contract, whole. **A project with none saved answers the
/// default**, off, so Bridge draws the same cards either way.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstMateContract {
    /// The project, by id. Read from the path on a save; the body's is ignored.
    #[serde(default)]
    pub project: String,
    /// Whether the first mate runs. Fleet starts its session within a tick of this turning on and ends it when it turns
    /// off.
    #[serde(default, skip_serializing_if = "is_false")]
    pub on: bool,
    /// What it is called where a title is drawn. `First mate` where blank.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Its own colour, a design-system accent token. Blank is Bridge's default for it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub accent: String,
    /// The contract in his words: what counts as simple, when it speaks up, nights. What *Edit as text* opens.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub words: String,
    /// What it brings him rather than settling itself: `ui`, `database`, `api_contracts`, or a line in his own words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub brings: Vec<String>,
    /// Paths a Job touching any of is flagged to him.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pinned_paths: Vec<String>,
    /// What it may do unasked. A switch absent is off.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub switches: Vec<FirstMateSwitch>,
    /// The rules he taught it, a row each, which he may remove.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<String>,
    /// Its daily token cap. Past it the first mate stops acting, he is told once, and Jobs reach him directly. None is
    /// no cap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_tokens: Option<u64>,
    /// What happens to his Jobs overnight. Keep running where he said nothing.
    #[serde(default, skip_serializing_if = "FirstMateNights::keeps_running")]
    pub nights: FirstMateNights,
    /// When it was last saved, RFC 3339. Absent where it never was. Ignored on a save.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved_at: Option<String>,
}

/// What the first mate does with his Jobs overnight. Fleet pauses nothing itself: the first mate acts on it with its own
/// pause verbs and reminders.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FirstMateNights {
    /// His Jobs run through the night.
    #[default]
    KeepRunning,
    /// His Jobs are paused at `at`, local time as `HH:MM`, and resumed in the morning when he is back.
    PauseAt { at: String },
}

impl FirstMateNights {
    fn keeps_running(&self) -> bool {
        matches!(self, Self::KeepRunning)
    }
}

/// One thing the first mate may do unasked, and how far.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstMateSwitch {
    pub name: FirstMateSwitchName,
    pub mode: FirstMateSwitchMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FirstMateSwitchName {
    AnswerSimpleAsks,
    NudgeStuckJobs,
    FoldDuplicateWork,
}

/// `trial` says what it would do and does nothing; `acting` does it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FirstMateSwitchMode {
    Off,
    Trial,
    Acting,
}

/// Who set a hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoldSetBy {
    /// The project's first mate, on his word.
    FirstMate,
    /// He did, himself.
    You,
}

/// One hold on a project: a rule every Job of the project follows until he lifts it, such as "no local builds, CI only".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectHold {
    /// Names the hold when it is lifted.
    pub id: String,
    /// The project, by id.
    pub project: String,
    /// The rule, in his words.
    pub rule: String,
    /// When it was set, RFC 3339.
    pub set_at: String,
    pub set_by: HoldSetBy,
}

/// `set_hold`: the rule to hold the project's Jobs to. The project is read from the path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetHold {
    pub rule: String,
}

/// `list_holds` and `lift_hold`: the holds on one project now, the oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectHolds {
    pub holds: Vec<ProjectHold>,
}

/// One line of what the first mate brings him, with the two examples the first mate wrote for it. **Its reading of the
/// line, not his contract**: Fleet keeps it apart from the contract, and his correction of a line goes through
/// `save_first_mate` as ever.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BringsExample {
    /// The `brings` line of the contract it reads, as written there.
    pub line: String,
    /// One thing it would bring him under the line.
    pub would_bring: String,
    /// One thing it would not.
    pub would_not: String,
    /// When it was written, RFC 3339.
    pub written_at: String,
}

/// `write_brings_example`: the two examples for one `brings` line. The project is read from the path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WriteBringsExample {
    pub line: String,
    pub would_bring: String,
    pub would_not: String,
}

/// `list_brings_examples`: the examples for the lines the contract has now, in the contract's order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BringsExamples {
    pub examples: Vec<BringsExample>,
}

/// Whether an errand still stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrandState {
    /// He handed it over and it has not ended.
    Open,
    /// The first mate ended it, with a reason.
    Ended,
}

/// One errand he handed a project's first mate, kept by Fleet so a restart or a hand on at the context limit loses
/// nothing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Errand {
    /// Names the errand when it is ended.
    pub id: String,
    /// The project, by id.
    pub project: String,
    /// The errand in his words, such as "pause all Jobs until the migration lands, then resume them".
    pub words: String,
    /// When it lapses, in his words or as a time. Kept as text, never read by Fleet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
    /// How often it repeats, in his words or as a time. Kept as text, and Fleet does nothing with it yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub every: Option<String>,
    pub state: ErrandState,
    /// When it was handed over, RFC 3339.
    pub set_at: String,
    /// When it ended, RFC 3339. Absent while it is open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<String>,
    /// Why it ended, in the first mate's words. Absent while it is open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_why: Option<String>,
}

/// `set_errand`: the errand to keep. The project is read from the path.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetErrand {
    pub words: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub every: Option<String>,
}

/// `end_errand`: why the errand ends. The project and the errand are read from the path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndErrand {
    pub why: String,
}

/// `list_errands`: the errands of one project, the open ones first, then the ended ones, the newest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Errands {
    pub errands: Vec<Errand>,
}

/// What became of an act of the first mate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FirstMateActOutcome {
    /// Fleet did it.
    Done,
    /// The project's gate or Fleet refused it, and nothing changed. `why` says what.
    Refused,
}

/// One act of a project's first mate, kept by Fleet as it was made.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstMateAct {
    /// Names the act when he undoes it.
    pub id: String,
    /// The project, by id.
    pub project: String,
    /// When it was made, RFC 3339.
    pub at: String,
    /// The operation it called, such as `pause_session` or `tell_session`.
    pub operation: String,
    /// The Job it named, where it named one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<String>,
    /// What it said or asked: the message to a Job, the rule of a hold, or the call's body, cut to 2000 characters.
    pub words: String,
    pub outcome: FirstMateActOutcome,
    /// Why it was refused, for a refused act.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// When he undid it, RFC 3339. Absent until he does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undone_at: Option<String>,
}

/// `list_first_mate_acts`: the acts of one project's first mate, the oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstMateActs {
    pub acts: Vec<FirstMateAct>,
}

/// What he wants done with a Job the first mate started, when he undoes the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UndoChoice {
    /// End the Job.
    End,
    /// Keep its work, stop its turn and pause it.
    Keep,
    /// Let it carry on. The act is marked undone and nothing else changes.
    LetGo,
}

/// `undo_first_mate_act`: what an Undo needs beyond the act. The project and the act are read from the path.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndoFirstMateAct {
    /// His real answer, for the undo of an answer or an approval the first mate gave for him. The Job is sent it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    /// For the undo of a Job the first mate started: what to do with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<UndoChoice>,
}
