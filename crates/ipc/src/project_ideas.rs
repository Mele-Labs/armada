//! Ideas: the task rows of a project, grown. `docs/practices/protocol/projects.md`, *Ideas*.
//!
//! **An idea is a `ProjectRow::Task`.** It has a stage, a record of who moved it, links to what it became and a page
//! he writes in. Every field here is read from Fleet and written by Fleet's acts; nothing here is a second table.

use serde::{Deserialize, Serialize};

use crate::{ids::Instant, ProjectHolder, ProjectTaskState, SessionId};

/// Where an idea stands. **The stage is the truth**; a task's `state` stays on the wire for clients that read only
/// that, and Fleet derives it with [`IdeaStage::state`]. A client treats a stage it does not know as `idea`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdeaStage {
    #[default]
    Idea,
    Shaping,
    Planned,
    Building,
    Landed,
    /// Merged and in the build he runs, to be tried.
    InYourBuild,
    Done,
}

impl IdeaStage {
    /// The `state` a task of this stage carries: `idea`, `shaping` and `planned` are open, `building` is held,
    /// `landed` and `in_your_build` are asked, and `done` is done.
    pub fn state(self) -> ProjectTaskState {
        match self {
            IdeaStage::Idea | IdeaStage::Shaping | IdeaStage::Planned => ProjectTaskState::Open,
            IdeaStage::Building => ProjectTaskState::Held,
            IdeaStage::Landed | IdeaStage::InYourBuild => ProjectTaskState::Asked,
            IdeaStage::Done => ProjectTaskState::Done,
        }
    }

    /// For `skip_serializing_if`: the first stage is left out.
    pub fn is_idea(&self) -> bool {
        matches!(self, IdeaStage::Idea)
    }
}

/// A move a Job proposed and nobody has confirmed. **The idea stays at its stage** until `confirm_idea_proposal`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdeaProposal {
    pub stage: IdeaStage,
    pub by: ProjectHolder,
    pub at: Instant,
}

/// One move of an idea between stages. `get_idea_moves` reads the whole record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdeaMove {
    /// Unique among the idea's moves. `undo_idea_move` names it.
    pub id: String,
    pub from: IdeaStage,
    pub to: IdeaStage,
    pub by: MoveBy,
    pub at: Instant,
    /// Taken back. **An undone move stays in the record**, and the idea is at `from` again. Absent while false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub undone: bool,
}

/// Who moved an idea.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MoveBy {
    /// Fleet, on a fact it saw.
    Fleet { fact: StageFact },
    /// A Job proposed it and he confirmed it.
    Job { holder: ProjectHolder },
    /// He did.
    Person,
}

/// What Fleet saw that moved an idea. Tagged by `kind`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StageFact {
    /// A quiz round on the idea was answered.
    Quiz { session_id: SessionId },
    /// A design for it was written.
    Design { session_id: SessionId },
    /// A plan for it was approved.
    PlanApproved { session_id: SessionId },
    /// A pull request for it was opened.
    PullOpened { number: u64, manifest_id: crate::ManifestId },
    /// A pull request for it merged.
    Merged { number: u64, manifest_id: crate::ManifestId },
    /// The build he runs holds the merge. `build` is the build's name as `get_building` gives it.
    InBuild { build: String },
    /// A UAT round that covers it was signed off. `round` is the round's id.
    RoundSignedOff { round: String },
    /// A Job started on it.
    JobStarted { session_id: SessionId },
    /// A Job that held it finished and asked him.
    JobFinished { session_id: SessionId },
    /// A Job that held it ended without finishing, and let go of it.
    JobLetGo { session_id: SessionId },
}

/// What an idea links to, other than issues and pull requests, which keep their own fields. Tagged by `kind`.
/// **Two links are the same where their kind and key are**: `title` is read when the row is, and `unlink_idea` ignores it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum IdeaLink {
    Feature {
        slug: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
    },
    /// A design entry, by the id `get_design_catalogue` gives it.
    Design {
        entry: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
    },
    Job {
        session_id: SessionId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
    },
    /// A test case, by the feature or the sub project that owns it.
    Case {
        owner: CaseOwner,
        case: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
    },
}

/// Whose test case a link names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CaseOwner {
    /// A feature's slug.
    Feature { slug: String },
    /// A sub project's id.
    SubProject { id: String },
}

/// Whether the cases an idea links to pass. **Room only**: Fleet leaves it absent until UAT rounds exist (epic
/// `armada-90r5`), and a client draws nothing for an absent one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdeaTest {
    Passing,
    Failing,
    NotTested,
}

/// `move_idea`: the stage he moves an idea to, whichever stage it is at. Fleet records it as a move by him.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveIdea {
    pub stage: IdeaStage,
}

/// `propose_idea_stage`: the stage a Job thinks the idea is at. Fleet keeps it as `proposed`, replacing an earlier
/// one of the same Job, and moves nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposeIdeaStage {
    pub stage: IdeaStage,
}

/// `undo_idea_move`: the move to take back, by its `id`. **Undoing a move Fleet made holds the idea**: the same fact
/// does not move it again, and only a later fact, or he, does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndoIdeaMove {
    pub move_id: String,
}

/// `link_idea` and `unlink_idea`: a link, matched as [`IdeaLink`] says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkIdea {
    pub link: IdeaLink,
}

/// `add_idea`: a Job writes down an idea from his words. **Fleet records the Job as `added_by`**, and refuses with
/// `fleet.idea_removed_by_him` a title he removed from the project, whichever Job added it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddIdea {
    /// The project's id. Absent is the project the Job is in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    pub title: String,
    /// His words for it, kept as the idea's notes. Absent is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
}

/// `get_idea_moves`' answer: the idea's whole record, oldest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdeaMoves {
    pub moves: Vec<IdeaMove>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stage_derives_the_state_old_clients_read() {
        let pairs = [
            (IdeaStage::Idea, ProjectTaskState::Open),
            (IdeaStage::Shaping, ProjectTaskState::Open),
            (IdeaStage::Planned, ProjectTaskState::Open),
            (IdeaStage::Building, ProjectTaskState::Held),
            (IdeaStage::Landed, ProjectTaskState::Asked),
            (IdeaStage::InYourBuild, ProjectTaskState::Asked),
            (IdeaStage::Done, ProjectTaskState::Done),
        ];
        for (stage, state) in pairs {
            assert_eq!(stage.state(), state, "{stage:?}");
        }
    }

    #[test]
    fn a_move_reads_by_its_kinds() {
        let moved: IdeaMove = serde_json::from_str(
            r#"{"id":"m1","from":"planned","to":"building","by":{"kind":"fleet","fact":{"kind":"pull_opened","number":7,"manifest_id":"armada"}},"at":"2026-12-04T10:00:00.000Z"}"#,
        )
        .expect("a move");
        assert!(!moved.undone, "absent is not undone");
        assert!(matches!(moved.by, MoveBy::Fleet { fact: StageFact::PullOpened { number: 7, .. } }));
        let person: MoveBy = serde_json::from_str(r#"{"kind":"person"}"#).expect("a person");
        assert_eq!(person, MoveBy::Person);
        let text = serde_json::to_string(&IdeaStage::InYourBuild).expect("a stage");
        assert_eq!(text, r#""in_your_build""#);
    }

    #[test]
    fn a_link_reads_by_its_kind() {
        let link: IdeaLink = serde_json::from_str(r#"{"kind":"case","owner":{"kind":"sub_project","id":"s1"},"case":"c-4"}"#).expect("a link");
        assert_eq!(link, IdeaLink::Case { owner: CaseOwner::SubProject { id: "s1".into() }, case: "c-4".into(), title: None });
        let back = serde_json::to_string(&link).expect("written");
        assert!(!back.contains("title"), "an absent title is left out: {back}");
    }
}
