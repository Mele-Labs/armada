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
    /// How many of the project's Jobs may build at once. The first mate holds a start a Job asked for past it and starts
    /// it later; Fleet tells it the cap and how many build now with each start. None is no cap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub building_cap: Option<u32>,
    /// When it was last saved, RFC 3339. Absent where it never was. Ignored on a save.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved_at: Option<String>,
    /// Since when it is past `daily_tokens` today, RFC 3339: the tick that first read it past. Absent under the cap or with
    /// none, and until a tick has read it after Fleet started. Only `get_first_mate` fills it; ignored on a save.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub past_cap_since: Option<String>,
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

/// `read_item`: the first mate's reading of one open ask of one of its project's Jobs, attached beside the Job's own. The
/// project is read from the path. At least one of `read`, `about_jobs` and `area` is given, and a second reading of the
/// same item replaces the first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadItem {
    /// The Job whose ask it is.
    pub session_id: crate::SessionId,
    /// The ask's `id` on that Job's record.
    pub item: String,
    /// Its one-line read. Fleet trims it, and a blank one is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<String>,
    /// The Jobs the ask is about. Fleet refuses one it does not know.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub about_jobs: Vec<crate::SessionId>,
    /// The feature catalog area of the ask, its own judgement. Fleet trims it and maps nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
}

/// `read_item`'s answer: what was kept, and nothing else of the Job's record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemRead {
    pub session_id: crate::SessionId,
    /// The ask's `id`, trimmed.
    pub item: String,
    pub reading: crate::FirstMateReading,
}

/// `list_errands`: the errands of one project, the open ones first, then the ended ones, the newest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Errands {
    pub errands: Vec<Errand>,
}

/// One time a project's first mate asked Fleet to wake it at, with its own words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstMateReminder {
    /// Names the reminder when it is dropped.
    pub id: String,
    /// The project, by id.
    pub project: String,
    /// What the first mate is woken with, in its own words.
    pub words: String,
    /// The next wake, RFC 3339 in UTC.
    pub next_at: String,
    /// Whether it wakes every day at `daily_at` and not once.
    #[serde(default, skip_serializing_if = "is_false")]
    pub daily: bool,
    /// The local `HH:MM` a daily one wakes at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_at: Option<String>,
    /// When it was set, RFC 3339.
    pub set_at: String,
    /// Whether he asked for it, such as "remind me after lunch", and not the first mate for its own wake.
    #[serde(default, skip_serializing_if = "is_false")]
    pub for_him: bool,
}

/// `set_reminder`: when to wake the first mate, and the words to wake it with. The project is read from the path. **Exactly
/// one of `at` and `daily_at`.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetReminder {
    pub words: String,
    /// Once, at this instant, RFC 3339, which must be in the future.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// Every day at this local time, `HH:MM`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_at: Option<String>,
    /// Whether he asked for it. False is a wake the first mate set for itself.
    #[serde(default, skip_serializing_if = "is_false")]
    pub for_him: bool,
}

/// `list_reminders` and `drop_reminder`: the reminders one project's first mate keeps now, the soonest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstMateReminders {
    pub reminders: Vec<FirstMateReminder>,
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
    /// What kind of act it was, where the operation has kinds: for `settle_start` the outcome's `kind` (`started`,
    /// `folded`, `filed`, `queued` or `dropped`); for `set_reminder` its `at` or `daily_at` as given; for `drop_reminder`
    /// `dropped`; for `command_started_sessions` the act (`answer`, `approve`, `pause` or `other`). Other operations keep
    /// what their Undo reads: the hold's id for `set_hold`, the rule for `lift_hold`, the item for `read_item`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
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

/// `POST /other_mac/first_mate_undo`: an Undo pressed on his other Mac's Record of a shared project's first mate, run on
/// the Mac that keeps the Record. **Sent at once and never queued**, since an Undo can go stale. Since 3 Dec 2026.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstMateUndoFromMac {
    pub project: String,
    pub act: String,
    #[serde(default)]
    pub undo: UndoFirstMateAct,
}

/// What the first mate did with a start a Job asked for. `kind` names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StartOutcome {
    /// It started a Job for it, this one.
    Started { session_id: String },
    /// It told a running Job to take the work on, this one.
    Folded { session_id: String },
    /// It filed the work with `file_ask`, as the ask whose `ask_id` this is, and started nothing.
    Filed { reference: String },
    /// It starts it later, past the project's building cap. Settled again once it does.
    Queued,
    /// It let the start run as the Job asked, in that Job's name, so the Job made is the asking Job's own: a lead's
    /// start stays the lead's. Fleet starts it.
    Allowed,
    /// It started nothing, for this reason.
    Dropped { reason: String },
}

/// Where a start a Job asked for stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeldStartState {
    /// It waits on the first mate.
    Held,
    /// The first mate starts it later.
    Queued,
    /// The first mate settled it: `outcome` says how.
    Settled,
    /// Nothing settled it in time, so it went to him as a Job's start does with no first mate.
    Lapsed,
}

/// One start a Job asked for, held for its project's first mate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldStart {
    /// Names the start when it is settled.
    pub id: String,
    /// The project, by id.
    pub project: String,
    /// The Job that asked for it.
    pub job: String,
    /// The title and the first message the Job gave.
    pub title: String,
    pub message: String,
    /// The story kind and the workflow the Job named, where it named one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
    /// When it was held, RFC 3339, or held again where he undid how the first mate settled it.
    pub held_at: String,
    pub state: HeldStartState,
    /// How the first mate settled it, the last time it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<StartOutcome>,
    /// When it was settled or lapsed, RFC 3339.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settled_at: Option<String>,
}

/// `list_held_starts`: the starts one project's Jobs asked for, the oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldStarts {
    pub starts: Vec<HeldStart>,
}

/// `settle_start`: what the first mate did with a start. The project and the start are read from the path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettleStart {
    pub outcome: StartOutcome,
}

/// What Armada's first mate did with a note or bug report about Armada.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NoteOutcome {
    /// A Job takes it: a running one it was sent to, or one started for it.
    Job { session_id: String },
    /// Filed to the tracker, as the issue's reference.
    Issue { reference: String },
    /// Kept for later, off his list until he asks for it.
    Held,
    /// Dropped, and why. The reason is never blank.
    Dropped { reason: String },
    /// A repeat of another note, by that note's id.
    MergedInto { note: String },
}

/// What was done with a note, when and by which first mate's session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteSettled {
    pub outcome: NoteOutcome,
    /// When it was settled, RFC 3339.
    pub at: String,
    /// The session of the first mate that settled it.
    pub by: String,
    /// The Mac whose first mate settled it, where that was another of his Macs. Since 3 Dec 2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mac: Option<String>,
}

/// `settle_note`: what Armada's first mate did with a note. The note is read from the path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettleNote {
    pub outcome: NoteOutcome,
}

/// What a held note is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteKind {
    /// A bug report a Job made with `report_bug`.
    Bug,
    /// A note he left on a screen of Armada with the annotation layer. Its `id` is the note's own, the name of its
    /// `.armada/annotations/<id>.json`, so Bridge shows what was done with it on the note.
    Annotation,
}

/// One note or bug report about Armada held for Armada's first mate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstMateNote {
    /// The note's own id: a bug report's `id`, or an annotation's.
    pub id: String,
    pub kind: NoteKind,
    /// Its one line.
    pub title: String,
    /// What it says.
    pub words: String,
    /// The Job that sent it. Empty for an annotation, which he left himself.
    pub session_id: String,
    /// That Job's title when it sent it; empty where it had none, and for an annotation.
    pub job_title: String,
    /// The project of that Job, where it is in one, or the project an annotation was held in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// When it was held for the first mate, RFC 3339. It reaches him by itself fifteen minutes after, unsettled.
    pub held_at: String,
    /// When it stopped waiting on the first mate unsettled, RFC 3339, and took the path it takes without one. Absent while it
    /// waits, and for one the first mate settled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lapsed_at: Option<String>,
    /// What the first mate did with it. Absent until it settles it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settled: Option<NoteSettled>,
    /// The other Mac whose first mate it went to: the Mac holding its shared project. Absent where it waits on this Mac's
    /// own first mate, and where it never reached that Mac and took the direct way. Since 3 Dec 2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mac: Option<String>,
    /// On the Mac whose first mate holds it, the other Mac it was made on. Since 3 Dec 2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_mac: Option<String>,
}

/// `list_notes`: for the first mate, the notes held for it that it has not settled; for the person, every note ever held,
/// settled or not. The oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstMateNotes {
    pub notes: Vec<FirstMateNote>,
}
