//! A Session's agent starts a Session, or forks its own conversation into one, and the new one
//! waits for the person. Since 23.80. `docs/concepts/session.md`, *A Session an agent started*.
//!
//! **Neither call names the Session it is for.** Fleet places the caller by its connection, as
//! `show_window` does, so an agent cannot fork another's conversation or start one in another's
//! name. A call that places no hosted Session is refused.

use serde::{Deserialize, Serialize};

use crate::ids::ManifestId;
use crate::sessions::SessionId;

/// The refusal of a start or fork whose call places no hosted Session. Here because the route answers a
/// whole batch with it where its first Job is refused so.
pub const AGENT_START_UNPLACED: &str = "fleet.agent_start_unplaced";

/// `start_another_session`: a new Session in `manifest_id`'s repository, with the agent's first message
/// held for the person. Answered with [`SessionHeld`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartAnotherSession {
    /// The repository the Session starts in. **Absent, the caller's own**, which is the ordinary
    /// dispatch and the only one a Job in a repository with no `armada.yml` can name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest_id: Option<ManifestId>,
    /// What the Session is called. Blank is refused: the thread names it in a row that opens it.
    pub title: String,
    /// The first message. **Held on the new Job's start card**: nothing runs until the person presses Start.
    pub message: String,
    /// The group of the caller's plan this Session is handed. Since the linked Sessions.
    ///
    /// **Present, the new Session is a linked Session the caller follows**: it is titled with the
    /// group's title, its first message is the group's tasks word for word and the caller's handoff
    /// with `message` after them, and both ledgers keep the group id (`detail.group` on the
    /// `started_by` and `started_to` rows). Refused where the caller's plan holds no such group, or
    /// has handed it already.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// A Session this one waits on, and when it starts. **Present, the new Session starts when the
    /// condition is met** and its first message, the other Session's handoff then `message`, is held
    /// for the person as any start's is. The Session waited on is told what `after.needs` says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<crate::session_waits::StartAfter>,
    /// More Jobs this one waits on, with `after`: **it starts when `after` and each of these hold**, and
    /// each may name its own condition. Present without `after`, the first of these is the wait that
    /// stands for it. A Job named twice is refused. Since 30 Nov 2026.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also_after: Vec<crate::session_waits::StartAfter>,
    /// The story kind the person's words are, an id of [`crate::story_kinds`]. **Present, the Job starts on that
    /// kind's workflow**, as the dispatch sheet starts it, and on none where the kind has none; the proposer does not
    /// change it. Refused 422 `fleet.story_kind_unknown` for an id the file does not hold, and as `StartSession`'s
    /// `workflow` is where the repository holds no such workflow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// The workflow the Job starts on, an id the repository holds, set as the person's pick on the start card sets it.
    /// **Present, it is the Job's workflow whatever `kind` says**, and blank starts a Job on none. Refused as
    /// `StartSession`'s `workflow` is. Since 1 Dec 2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
    /// The plan the Job starts on, in `record_plan`'s shape without `session_id`. **Recorded for the new Job and approved
    /// by the caller before its first turn**, kept as the caller's answer with `by_job`, so its plan step is passed
    /// and does not wait on the person. Refused as `record_plan` refuses it, and then no Job is left. Since 1 Dec 2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<crate::RecordPlan>,
    /// **It lands last by design**, as a broad sweep that rebases on fresh main does. Where it and another Job
    /// write the same files, Fleet keeps their clash settled with the other first, as `settle_clash` would, and
    /// tells neither of them. `docs/concepts/fleet.md`, *Claims a Job holds*.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub yields: bool,
    /// **It is not the caller's**: work the person asked for that is unrelated to the caller's own. No `started_by` or
    /// `started_to` row is written, so it is in no tree, its asks stay on its own row, no `jobs_ended` gate or `all_done`
    /// of the caller waits on it and it takes no place below the caller. Refused with `group`. Since 1 Dec 2026.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub apart: bool,
    /// The agent CLI the new Job runs on, by a name [`ModelChoices::runs_on`](crate::ModelChoices::runs_on)
    /// gives, as the composer's menu picks it. Absent is the machine's own, `harness.agent`. Refused as
    /// [`StartSession::harness`](crate::StartSession::harness) is, where it names none or one this machine
    /// has not installed. Since 6 Dec 2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harness: Option<String>,
    /// The model the new Job runs on. Absent is the machine's own default, as Dispatch's `Auto`. Since 6 Dec 2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The effort the new Job runs at. Absent is the CLI's own. Since 6 Dec 2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
}

/// `start_another_session`'s body: one Job's fields at the top, or several Jobs in `jobs`, never both.
/// One Job is answered with [`SessionHeld`], several with [`SessionsHeld`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartAnotherSessions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest_id: Option<ManifestId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<crate::session_waits::StartAfter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also_after: Vec<crate::session_waits::StartAfter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<crate::RecordPlan>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub yields: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub apart: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harness: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// **Each started as a call of its own would start it**, in order: the same linking under the
    /// caller and the same refusals. One refused leaves the others started.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub jobs: Vec<StartAnotherSession>,
}

/// What a call with `jobs` answers: one entry per Job, in the order given.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SessionsHeld {
    pub jobs: Vec<HeldOrRefused>,
}

/// One Job of [`SessionsHeld`]: `held` where it started, `refused` with the refusal a call of its own
/// would have answered where it did not. Exactly one is present.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeldOrRefused {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<SessionHeld>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<crate::WireError>,
}

/// `hand_to_session`: the person hands one group of a Session's plan to a Session of its own, from
/// Bridge. Answered with [`SessionHeld`]. **Unlike `start_another_session` the first message is
/// sent**, since the press is the person's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandToSession {
    /// The Session whose plan holds the group. It follows the new one.
    pub session_id: SessionId,
    /// The group's id in that plan.
    pub group: String,
}

/// `fork_this_session`: a new Session that starts as a copy of the caller's own conversation, with the
/// agent's first message held for the person. Answered with [`SessionHeld`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForkThisSession {
    /// What the fork is called. Blank is refused.
    pub title: String,
    /// The first message. **Held on the start card**, as [`StartAnotherSession::message`] is.
    pub message: String,
    /// The row of the caller's thread the copy ends at, **included**: a message. Absent, the copy
    /// ends at the caller's latest message of its own that the transcript holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
}

/// What both calls answer. The Session exists and is listed. **A fork is always held**; a Job started by a Job
/// is held on its start card only where the project's `agent_starts` is `ask_me`, and otherwise runs at once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionHeld {
    pub session_id: SessionId,
    pub title: String,
    /// Whether it is a fork of the caller's conversation.
    pub fork: bool,
    /// Whether it waits on its start card. `false` is a Job that has begun, or is about to once the proposer has
    /// read its brief.
    pub held: bool,
    /// **Set where no Job was started**: the start went to the project's first mate, and `session_id` is blank.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_first_mate: Option<StartToFirstMate>,
}

/// A start that went to the project's first mate in place of starting a Job.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartToFirstMate {
    /// The held start's id, as `list_held_starts` lists it.
    pub start: String,
    /// What the caller is told of it.
    pub said: String,
}

/// A Session as another's thread names it, to open it by.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionLink {
    pub id: SessionId,
    pub title: String,
}
