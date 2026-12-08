//! Projects: a person's ordered lists of tasks he wrote and issues he linked, across repositories.
//! `docs/practices/protocol/projects.md`.
//!
//! **A project is his, on this Mac, and has no repository.** Every row names its own, so a project
//! may hold rows of several; a task in no project is loose.
//!
//! **An issue row keeps no state.** It is the tracker's reference only; whether it is open, and its
//! title, are read from the tracker each time the rows are, and are absent where it could not say.

use serde::{Deserialize, Serialize};

use crate::{IdeaLink, IdeaMove, IdeaProposal, IdeaStage, IdeaTest, LinkIdea, MoveIdea, NewProjectNote, ProjectPageRef, UndoIdeaMove, WriteProjectPage};
use crate::{IssueState, ManifestId, RunCloud, RunPlace, SessionId, SetSubProjectRelease};

/// `list_projects`' answer, what every write answers, and `projects.changed` whole.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Projects {
    /// In the order he keeps them.
    pub projects: Vec<Project>,
    /// The tasks in no project, of every repository, in their own order.
    pub loose: Vec<ProjectRow>,
    /// The project files Fleet could not read, each with where it is and why. **A file a project of his
    /// names is here too**, and that project says so as `unread`.
    pub left_out: Vec<ProjectLeftOut>,
    /// The project files an act took out of their place but could not take away, each with where it is and
    /// the words the place gave. **Only the answer to that act carries it**: Delete, a place move or a merge
    /// whose old file stayed because a bucket refused the delete. Absent where nothing was left.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left_behind: Vec<ProjectLeftOut>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    /// In order, across repositories: a row's position is its place here.
    pub rows: Vec<ProjectRow>,
    /// The pages the project holds, in his order: its notes and sub project pages, and the idea pages of its rows. Absent where
    /// there are none. The page itself is `get_project_page`'s.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<ProjectPageRef>,
    /// The repositories, whole or by a folder, the file lists, in its order. **Empty where `unread`.**
    pub members: Vec<ProjectMember>,
    /// Where its file is kept. None chosen is `this_mac`, and it is never `repository`.
    pub place: ProjectPlace,
    /// Present where the file could not be read: the sentence that says why. `name` is then the last
    /// the store saw, and `members` is empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unread: Option<String>,
    /// What the project sets for how work behaves, **only the keys it sets**; absent where it sets none.
    /// `get_values` says what each key comes to, and from which layer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<crate::ValuesSet>,
    /// Whether its Jobs may be seen and acted on from his other Macs. **False until he turns it on**, and
    /// absent while false. A Job started for no project is never shared.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shared_with_macs: bool,
    /// The claims store its Jobs' claims go to. **Absent is none, and a project with none sends nothing.**
    /// `get_project_store` says which Macs are signed in to it and whether a deploy or a join can run now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store: Option<ProjectStore>,
    /// The id of the other Mac that holds this project, where this is a read copy of it. **Absent for this
    /// Mac's own projects.** An edit of a copy, of the project or a task, is sent to that Mac, which keeps the
    /// project; what a copy refuses (its place, its store, a Job link) is `fleet.other_mac_project_held`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mac: Option<String>,
    /// On a copy, the first mate's contract the Mac holding the project keeps for it, where one is saved: one contract
    /// per project, the same on both Macs, read here from the copy. **Absent on this Mac's own projects**, whose
    /// contract `get_first_mate` reads. Since 3 Dec 2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_mate: Option<Box<crate::FirstMateContract>>,
}

/// A project's claims store as its file names it. `docs/contracts/central-store.md`, *A store per project*.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectStore {
    /// `https://` and the host the store answers at.
    pub address: String,
    /// The forge org, or `org/team`, a team store admits. **Absent for a store of his own.**
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
    /// The Worker's name on the Cloudflare account it was deployed to. Absent for a store joined by its
    /// address alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worker: Option<String>,
    /// When it was last deployed, RFC 3339. Absent where no Mac of his deployed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deployed: Option<String>,
    /// True where it was deployed without the rate limit on joins, because Cloudflare refused it on the
    /// account's plan. Absent while false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub joins_unlimited: bool,
    /// The login that joins it and that the project's repositories claim as, by the profile's numeric account
    /// id. **Absent is none picked: its Jobs send nothing.** Since 19 Nov 2026.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_id: Option<u64>,
}

/// A member of a project: a whole repository, or any folder of it, which needs no `armada.yml` of its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectMember {
    pub manifest_id: ManifestId,
    /// A path inside the repository, `/`-separated, with no leading or trailing `/`. Absent for the whole of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
}

/// Where a project's file is kept, as `set_run_memory_place` takes a repository's: `synced_folder` is
/// required for `synced` and `cloud` for `cloud`. **`repository` is refused** with
/// `fleet.project_place_refused`: a project is not kept in one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectPlace {
    pub place: RunPlace,
    /// The folder `synced` writes under.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub synced_folder: Option<String>,
    /// Where `cloud` keeps it: `{"store":{}}` or `{"bucket":"s3://b/prefix"}`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloud: Option<RunCloud>,
}

/// A project file Fleet could not read, or could not take away.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectLeftOut {
    pub place: RunPlace,
    /// The file, or the object a bucket holds it as.
    pub path: String,
    /// The sentence a person reads, naming the key or the id at fault.
    pub why: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProjectRow {
    /// A task he wrote, with its own state. `notes` is empty for none. `held_by` is present while the
    /// state is `held`, or `asked` by a Job; an `asked` task a linked pull request's merge asked about has none.
    /// **A subtask is a task with a `parent`**, the id of a
    /// top-level task of the same project; rows are flat, and a parent is followed by its subtasks. `issues`
    /// are the issues linked to it, in the order linked, each with what the tracker says of it now. `pulls` are the
    /// pull requests linked to it, in the order linked, each with what the forge says of it now.
    ///
    /// **A task is an idea**, and the fields after `pulls` are the idea's: all absent for a task that has none of them.
    /// `stage` is the truth, and `state` is what Fleet derives from it for a client that reads only that, as
    /// `IdeaStage::state` says. `docs/practices/protocol/projects.md`, *Ideas*.
    Task {
        id: String,
        /// The repository the task is in. Moving it between projects keeps it.
        manifest_id: ManifestId,
        title: String,
        notes: String,
        state: ProjectTaskState,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        held_by: Option<ProjectHolder>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parent: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        issues: Vec<TaskIssue>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pulls: Vec<TaskPull>,
        /// Absent is `idea`.
        #[serde(default, skip_serializing_if = "IdeaStage::is_idea")]
        stage: IdeaStage,
        /// A Job's move, not yet confirmed. The idea is still at `stage`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        proposed: Option<IdeaProposal>,
        /// The newest move. `get_idea_moves` reads the whole record.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        last_move: Option<IdeaMove>,
        /// Features, designs, Jobs and test cases it links to, in the order linked.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        links: Vec<IdeaLink>,
        /// **Room only.** Fleet leaves it absent until UAT rounds exist (epic `armada-90r5`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        test: Option<IdeaTest>,
        /// The slugs of the features a `done` idea folded into. It stays as history.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        folded_into: Vec<String>,
        /// Whether it has a page. The page's id is the row's.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        page: bool,
        /// The Job that added it from his words. Absent where he added it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        added_by: Option<ProjectHolder>,
    },
    /// A linked issue: the tracker's reference (`7`, `ABC-12`, `armada-3fz`), with what the tracker
    /// says of it now.
    Issue {
        id: String,
        /// The repository the issue is in.
        manifest_id: ManifestId,
        issue: String,
        /// The tracker's title. Absent where it could not be read.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        /// Open or closed, the tracker's. Absent where it could not be read.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        state: Option<IssueState>,
    },
}

/// An issue linked to a task: the tracker's reference, with what the tracker says of it now. **It keeps
/// no state**: `title` and `state` are read when the rows are, and are absent where it could not say.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskIssue {
    pub issue: String,
    /// The repository it was linked in: the task's own unless the task moved since. Absent reads as the task's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest_id: Option<ManifestId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<IssueState>,
}

/// A pull request linked to a task, by its number. **It keeps no state**: `title` and `state` are the forge's,
/// read when the rows are, and are absent where it could not say.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskPull {
    pub number: u64,
    /// The repository it was linked in: the task's own unless the task moved since. Absent reads as the task's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest_id: Option<ManifestId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<TaskPullState>,
}

/// Where a linked pull request stands. A draft is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskPullState {
    Open,
    Merged,
    Closed,
}

/// The Job holding a task.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectHolder {
    pub session_id: String,
    /// The Job's title. Absent where it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// A written task's own state. **More may come**, so a client treats one it does not know as open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectTaskState {
    Open,
    Done,
    /// A Job started with it and has not finished.
    Held,
    /// Whether the task is done is yet to be said: its Job finished, or a pull request linked to it merged.
    /// It outlives the Job.
    Asked,
}

/// One row a Job starts with: the task, or the linked issue its brief should carry. Row ids are
/// unique across projects and the loose rows, so the row is the whole address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectRowRef {
    pub row: String,
}

/// `add_project`: the project's name, trimmed, and what it starts with. **Absent `members` is none**,
/// and absent `place` is this Mac.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewProject {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub members: Option<Vec<ProjectMember>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<ProjectPlace>,
    /// The values it starts with. Absent sets none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<crate::ValuesSet>,
}

/// `edit_project`: what changes, and only that. **Absent leaves it**: `members` present replaces the
/// whole list, `[]` clearing it, `place` moves the file and `values` replaces the whole block, `{}`
/// taking every value back.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditProject {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub members: Option<Vec<ProjectMember>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<ProjectPlace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<crate::ValuesSet>,
    /// Turns sharing with his other Macs on or off. Absent leaves it as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_with_macs: Option<bool>,
}

/// `edit_project_task` and `add_project_subtask`: a task's title and notes, whole.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectTask {
    pub title: String,
    #[serde(default)]
    pub notes: String,
}

/// `add_project_task`: a task in the repository `manifest_id`, in the project `project` or, absent, in none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewProjectTask {
    pub manifest_id: ManifestId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    pub title: String,
    #[serde(default)]
    pub notes: String,
}

/// `link_project_issue`: an issue of the repository `manifest_id`, by the tracker's reference, `#7` or
/// `7`, `ABC-12`, `armada-3fz`, as a row of the project `project` or, absent, of none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewProjectIssue {
    pub manifest_id: ManifestId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    pub issue: String,
}

/// `link_task_issue` and `unlink_task_issue`: an issue by the tracker's reference, `#7` or `7`, `ABC-12`, `armada-3fz`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkProjectIssue {
    pub issue: String,
}

/// `move_project_row`: where the row goes, counted from 0 among the rows of the parent it ends up
/// under. Past the end is the end. `project` is the project it goes to, `""` for none, and absent to
/// leave it in the one it is in. `parent` is the task to make it a subtask of, `""` to take it to
/// the top level, and absent to leave it under the parent it has, or at the top level where the
/// project changes. The row keeps its repository: `move_project_task_repository` is what changes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveProjectRow {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    pub position: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
}

/// `move_project_task_repository`: the repository `manifest_id`, which Fleet serves, that a top-level task goes to with its
/// subtasks. It keeps its project and its place, and its issues and pull requests keep the repository each was linked in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveProjectTaskRepository {
    pub manifest_id: ManifestId,
}

/// `tick_project_task`: done, or open again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TickProjectTask {
    pub done: bool,
}

/// `link_task_job`: a running Job to hold the task, as if it had been started with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkTaskJob {
    pub session_id: SessionId,
}

/// `link_task_pull` and `unlink_task_pull`: a pull request of the repository, by number.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkTaskPull {
    pub number: u64,
}

/// An act on a project another Mac holds, or on one of its tasks, sent to that Mac to be run there with its normal code.
/// **One variant for each act a copy may make**; the rest a copy refuses. Tagged by `kind`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProjectAct {
    /// `id` is the row's id where the Mac that made the act minted it, as it does for a task added while the
    /// holder was asleep; the holder keeps the row under it, and an act for an id it already has changes nothing.
    AddProjectTask {
        task: NewProjectTask,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
    },
    AddProjectSubtask {
        row: String,
        task: ProjectTask,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
    },
    /// `fields` says which of the two the person changed, so an edit of the notes does not send the title it
    /// left as it was over a title changed at the holder since. Absent reads as both.
    EditProjectTask {
        row: String,
        task: ProjectTask,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fields: Option<EditedTaskFields>,
    },
    TickProjectTask { row: String, tick: TickProjectTask },
    LinkTaskIssue { row: String, link: LinkProjectIssue },
    UnlinkTaskIssue { row: String, link: LinkProjectIssue },
    LinkTaskPull { row: String, link: LinkTaskPull },
    UnlinkTaskPull { row: String, link: LinkTaskPull },
    LinkProjectIssue { link: NewProjectIssue },
    /// Only within the projects of the Mac that holds the row.
    MoveProjectRow { row: String, to: MoveProjectRow },
    RemoveProjectRow { row: String },
    /// A merge, on the Mac that holds the project to keep: `kept` takes `gone`'s tasks under their own ids, its
    /// members, and the values it sets, `from_gone` naming the keys where `gone`'s value wins over a different one
    /// of `kept`'s. **Running it again adds nothing.** Only `gone`'s id, name, members, values and rows are read.
    Absorb { kept: String, gone: Project, from_gone: Vec<String> },
    /// A merge, on the Mac that holds the project that goes: its Jobs move into `into`, every row not in `absorbed`
    /// is sent to the Mac that holds `into`, and the project, its file and its tasks are deleted.
    GiveUp { gone: String, into: String, absorbed: Vec<String> },
    /// The project's own name, members, values or share switch, as `edit_project` takes them. **Never `place`**: where
    /// the file is kept is only the holding Mac's to choose, and a copy refuses an edit that carries one.
    EditProject { project: String, edit: EditProject },
    DeleteProject { project: String },
    /// The project's first mate contract, kept whole as `save_first_mate` keeps it, on the Mac whose first mate runs it.
    /// **One contract per project**, so a save made on the copy is the one the home Mac's first mate reads. Since 3 Dec 2026.
    SaveFirstMate { project: String, contract: Box<crate::FirstMateContract> },
    /// `move_idea`, as he makes it. Run on the holder as a move by him.
    MoveIdea { row: String, to: MoveIdea },
    /// `confirm_idea_proposal`.
    ConfirmIdeaProposal { row: String },
    /// `undo_idea_move`.
    UndoIdeaMove { row: String, undo: UndoIdeaMove },
    /// `link_idea`.
    LinkIdea { row: String, link: LinkIdea },
    /// `unlink_idea`.
    UnlinkIdea { row: String, link: LinkIdea },
    /// `write_project_page`, on the page `page` of `project`. `base` is the revision the copy showed, so a copy's edit made on
    /// a page that moved on at the holder is refused as `fleet.page_moved_on` rather than written over it.
    WriteProjectPage { project: String, page: String, write: WriteProjectPage },
    /// `add_project_note`. `id` is the page's id where the Mac that made the act minted it, and the holder keeps the page under
    /// it, as it does for a task.
    AddProjectNote {
        note: NewProjectNote,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
    },
    /// `remove_project_page`, a note's or a sub project's. An idea's page goes with its row, by `remove_project_row`.
    RemoveProjectPage { project: String, page: String },
    /// `set_sub_project_release`, a sub project's date set on a copy of the project that holds it. The sub project is kept
    /// only where its project is, so the Mac that holds the project keeps the date.
    SetSubProjectRelease { id: String, set: SetSubProjectRelease },
}

/// `merge_projects`: two projects of one name, one this Mac's own and one a copy of another Mac's, made one. `kept`
/// stays, whichever of the two it is, and `gone` goes. `from_gone` names the value keys (`ValuesSet`'s field names)
/// where `gone`'s value wins; a key both set differently and not named keeps `kept`'s.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergeProjects {
    pub kept: String,
    pub gone: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from_gone: Vec<String>,
}

/// Which fields of a task an edit changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditedTaskFields {
    #[serde(default)]
    pub title: bool,
    #[serde(default)]
    pub notes: bool,
}

/// `POST /other_mac/project_act`: `act`, and when its person made it, in the sending Mac's milliseconds since
/// the epoch. **Where `at` is older than when a field of the task was last edited here, that field is left as
/// it is**; absent reads as now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectActFromMac {
    pub act: ProjectAct,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<i64>,
}
