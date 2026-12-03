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
}

/// `list_reminders` and `drop_reminder`: the reminders one project's first mate keeps now, the soonest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstMateReminders {
    pub reminders: Vec<FirstMateReminder>,
}
