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
    /// When it was last saved, RFC 3339. Absent where it never was. Ignored on a save.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved_at: Option<String>,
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
}

/// `list_notes`: for the first mate, the notes held for it that it has not settled; for the person, every note ever held,
/// settled or not. The oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstMateNotes {
    pub notes: Vec<FirstMateNote>,
}
