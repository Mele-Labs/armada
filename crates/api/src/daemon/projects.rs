//! His projects, across repositories, and the tasks in none: tasks a person wrote and issues he linked, in order,
//! kept on this Mac. Its own surface, for [`Issues`](super::Issues)' reason: a handler taking only this cannot reach
//! for a Job. `docs/practices/protocol/projects.md`.
//!
//! **Every write answers his projects and the loose tasks whole**, as `list_projects` does, and publishes
//! them as `projects.changed`. A row id is unique, so a row is named by it alone.

use std::future::Future;
use std::sync::Arc;

use ipc::{
    AddIdea, EditProject, IdeaMoves, LinkIdea, LinkProjectIssue, LinkTaskJob, LinkTaskPull, MoveIdea, MoveProjectRow, MoveProjectTaskRepository, NewProject,
    NewProjectIssue, NewProjectNote, NewProjectTask, ProjectPage, ProjectPageRef, ProjectTask, ProposeIdeaStage, TickProjectTask, UndoIdeaMove, WriteProjectPage,
};

use crate::daemon::Refusal;
use crate::Caller;

#[api_twin::twin]
pub trait Projects: Send + Sync + 'static {
    /// `list_projects` — each project in order with its rows, and the loose rows, an issue row's state and title read
    /// from its repository's tracker. A tracker that cannot be read leaves them absent and refuses nothing.
    fn list_projects(&self) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `list_holding_projects` — the projects whose members include the repository `manifest_id`, or the one Fleet
    /// started in where absent, each without rows. [`Refusal::Unacceptable`] where Fleet serves no repository by that id.
    fn list_holding_projects(&self, manifest_id: Option<ipc::ManifestId>) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `add_project` — a new project at the end of the list, its file written at the place chosen.
    fn add_project(&self, project: NewProject) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `edit_project` — its name, its members or where its file is kept; what is absent stays.
    fn edit_project(&self, project: String, edit: EditProject) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `get_values` — every key resolved for the project and the repository, each with the layer it came from.
    /// Either may be absent. [`Refusal::NotFound`] for a project he has none of, [`Refusal::Unacceptable`] for a project
    /// whose file did not read, one that does not hold the repository, or a repository Fleet does not serve.
    fn get_values(
        &self,
        project: Option<String>,
        manifest_id: Option<ipc::ManifestId>,
    ) -> impl Future<Output = Result<ipc::ResolvedValues, Refusal>> + Send;

    /// `list_project_issues` — the open issues of the tracker the project names, held five minutes unless `refresh`.
    /// [`Refusal::NotFound`] for a project he has none of, [`Refusal::Unacceptable`] for a project whose file did not read
    /// or that names no tracker (`fleet.project_no_tracker`), and [`Refusal::Fault`] where the tracker would not answer and
    /// nothing is held.
    fn list_project_issues(&self, project: String, refresh: bool) -> impl Future<Output = Result<ipc::ProjectIssueList, Refusal>> + Send;

    /// `set_project_workflow` — one workflow switched off for the project, or back on, and nothing else of its values
    /// changed. [`Refusal::NotFound`] for a project he has none of, [`Refusal::Unacceptable`] for a blank workflow.
    fn set_project_workflow(&self, project: String, set: ipc::SetProjectWorkflow) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `get_project_board` — the board layout the project keeps with its look values, absent where it saved none.
    /// [`Refusal::NotFound`] for a project he has none of, [`Refusal::Unacceptable`] for one whose file did not read.
    fn get_project_board(&self, project: String) -> impl Future<Output = Result<ipc::ProjectBoard, Refusal>> + Send;

    /// `save_project_board` — the layout kept whole, or forgotten where absent, and nothing else of the project's values
    /// changed. [`Refusal::NotFound`] for a project he has none of, [`Refusal::Unacceptable`] for a block with no kind or
    /// no view, or a project whose file did not read.
    fn save_project_board(&self, project: String, save: ipc::SaveProjectBoard) -> impl Future<Output = Result<ipc::ProjectBoard, Refusal>> + Send;

    /// `get_first_mate` — the project's first mate contract, or the default, off, where none was saved.
    /// [`Refusal::NotFound`] for a project he has none of.
    fn get_first_mate(&self, project: String) -> impl Future<Output = Result<ipc::FirstMateContract, Refusal>> + Send;

    /// `save_first_mate` — the contract kept whole, and the project's session started or ended on the next tick.
    /// [`Refusal::NotFound`] for a project he has none of, [`Refusal::Unacceptable`] for a blank rule or line, or a cap of 0.
    /// **The person's alone**: `crate::callers::THE_PERSONS_OWN` refuses it to anything inside a Job or the first mate.
    fn save_first_mate(&self, project: String, contract: ipc::FirstMateContract) -> impl Future<Output = Result<ipc::FirstMateContract, Refusal>> + Send;

    /// `list_brings_examples` — the first mate's examples for the lines of its contract now, in the contract's order.
    /// [`Refusal::NotFound`] for a project he has none of.
    fn list_brings_examples(&self, project: String) -> impl Future<Output = Result<ipc::BringsExamples, Refusal>> + Send;

    /// `write_brings_example` — the examples under one `brings` line of the contract kept, replacing the ones it had.
    /// [`Refusal::NotFound`] for a project he has none of, [`Refusal::Unacceptable`] (`fleet.brings_example_refused`) for
    /// a line the contract does not have or a blank field. **Not part of the contract**, which only he writes.
    fn write_brings_example(&self, project: String, write: ipc::WriteBringsExample) -> impl Future<Output = Result<ipc::BringsExample, Refusal>> + Send;

    /// `list_errands` — the project's errands, the open ones first, then the ended ones, the newest first.
    /// [`Refusal::NotFound`] for a project he has none of.
    fn list_errands(&self, project: String) -> impl Future<Output = Result<ipc::Errands, Refusal>> + Send;

    /// `set_errand` — an errand he handed the first mate, kept. [`Refusal::NotFound`] for a project he has none of,
    /// [`Refusal::Unacceptable`] (`fleet.errand_refused`) for blank words.
    fn set_errand(&self, project: String, set: ipc::SetErrand) -> impl Future<Output = Result<ipc::Errand, Refusal>> + Send;

    /// `end_errand` — an errand ended, with why. [`Refusal::NotFound`] for a project he has none of or an errand it does
    /// not keep, [`Refusal::IllegalMove`] (`fleet.errand_ended`) for one already ended, [`Refusal::Unacceptable`]
    /// (`fleet.errand_refused`) for a blank why.
    fn end_errand(&self, project: String, errand: String, end: ipc::EndErrand) -> impl Future<Output = Result<ipc::Errand, Refusal>> + Send;

    /// `read_item` — the first mate's reading of one open ask of a Job of the project, kept beside the Job's own, and
    /// answered as kept: the Job, the ask and the reading. [`Refusal::NotFound`] for a project he has none of or a Job not of it
    /// (`fleet.item_reading_elsewhere`), [`Refusal::Unacceptable`] for an ask not open (`fleet.item_reading_closed`), a
    /// reading that names no ask or says nothing (`fleet.item_reading_refused`), or a Job in `about_jobs` Fleet does not
    /// know (`fleet.session_waiting_job`).
    fn read_item(&self, project: String, read: ipc::ReadItem) -> impl Future<Output = Result<ipc::ItemRead, Refusal>> + Send;

    /// `list_holds` — the holds on the project, the oldest first. [`Refusal::NotFound`] for a project he has none of.
    fn list_holds(&self, project: String) -> impl Future<Output = Result<ipc::ProjectHolds, Refusal>> + Send;

    /// `set_hold` — a rule every Job of the project follows until it is lifted, kept and told to the Jobs running.
    /// [`Refusal::NotFound`] for a project he has none of, [`Refusal::Unacceptable`] (`fleet.hold_refused`) for a blank rule.
    /// The first mate sets one on his word only, and on its own project, which the door holds it to.
    fn set_hold(&self, project: String, set: ipc::SetHold) -> impl Future<Output = Result<ipc::ProjectHold, Refusal>> + Send;

    /// `lift_hold` — a hold dropped, and the holds the project keeps now answered. [`Refusal::NotFound`] for a project he
    /// has none of, or a hold it does not keep.
    fn lift_hold(&self, project: String, hold: String) -> impl Future<Output = Result<ipc::ProjectHolds, Refusal>> + Send;

    /// `list_reminders` — the reminders the project's first mate asked Fleet to wake it with, the soonest first.
    /// [`Refusal::NotFound`] for a project he has none of.
    fn list_reminders(&self, project: String) -> impl Future<Output = Result<ipc::FirstMateReminders, Refusal>> + Send;

    /// `set_reminder` — a time to wake the first mate at, once or daily, with its own words. [`Refusal::NotFound`] for a
    /// project he has none of, [`Refusal::Unacceptable`] (`fleet.reminder_refused`) for blank words, neither or both times,
    /// or a time that does not read or is not in the future. The first mate sets one on its own project, which the door holds it to.
    fn set_reminder(&self, project: String, set: ipc::SetReminder) -> impl Future<Output = Result<ipc::FirstMateReminder, Refusal>> + Send;

    /// `drop_reminder` — a reminder dropped, and the reminders the project keeps now answered. [`Refusal::NotFound`] for a
    /// project he has none of, or a reminder it does not keep.
    fn drop_reminder(&self, project: String, reminder: String) -> impl Future<Output = Result<ipc::FirstMateReminders, Refusal>> + Send;

    /// A `set_hold` or `lift_hold` was answered: `rule` is now held on `project`, or no longer. **Takes the `Arc`**
    /// because the project's running Jobs are told, which starts turns on tasks of their own. Nothing to do by default.
    fn hold_changed(self: Arc<Self>, _project: String, _rule: String, _held: bool) -> impl Future<Output = ()> + Send {
        async {}
    }

    /// `list_first_mate_acts` — the acts of the project's first mate, the oldest first, those after `since` where it is
    /// given. [`Refusal::NotFound`] for a project he has none of.
    fn list_first_mate_acts(&self, project: String, since: Option<String>) -> impl Future<Output = Result<ipc::FirstMateActs, Refusal>> + Send;

    /// `undo_first_mate_act` — one act of the first mate reversed, or its Job sent his real answer, and the act answered
    /// marked undone. **Takes the `Arc`** because the Job is told, which starts a turn on a task of its own.
    /// [`Refusal::NotFound`] for a project he has none of or an act it does not keep, [`Refusal::Unacceptable`]
    /// (`fleet.first_mate_act_not_undone`) where the act cannot be undone. **The person's alone**:
    /// `crate::callers::THE_PERSONS_OWN` refuses it to anything inside a Job or the first mate.
    fn undo_first_mate_act(
        self: Arc<Self>,
        project: String,
        act: String,
        undo: ipc::UndoFirstMateAct,
    ) -> impl Future<Output = Result<ipc::FirstMateAct, Refusal>> + Send;

    /// `start_lead` — the project's first mate makes a goal a lead: a sub project with no Jobs yet and its orchestrator
    /// Job, started before the sub project is kept. **Takes the `Arc`** because the lead is sent its brief.
    /// [`Refusal::Unacceptable`] for a blank goal (`fleet.sub_project_no_goal`) or no repository of the project
    /// (`fleet.sub_project_no_repository`), [`Refusal::NotFound`] for a project he has none of.
    fn start_lead(self: Arc<Self>, project: String, start: ipc::StartLead) -> impl Future<Output = Result<ipc::SubProject, Refusal>> + Send;

    /// `list_held_starts` — the starts the project's Jobs asked for that went to its first mate, the oldest first.
    /// [`Refusal::NotFound`] for a project he has none of.
    fn list_held_starts(&self, project: String) -> impl Future<Output = Result<ipc::HeldStarts, Refusal>> + Send;

    /// `settle_start` — what the first mate did with a start a Job asked for, kept, and the Job told. **Takes the `Arc`**
    /// because the Job is told, which starts a turn on a task of its own. [`Refusal::NotFound`] for a project he has none of
    /// or a start it does not keep, [`Refusal::Unacceptable`] (`fleet.start_refused`) for a blank field or a Job Fleet does
    /// not know, [`Refusal::IllegalMove`] (`fleet.start_settled`) for a start settled or lapsed already.
    fn settle_start(self: Arc<Self>, project: String, start: String, settle: ipc::SettleStart) -> impl Future<Output = Result<ipc::HeldStart, Refusal>> + Send;

    /// `list_notes` — the notes and bug reports about Armada held for Armada's first mate that it has not settled, the oldest
    /// first. The first mate is the one placed on the call. [`Refusal::Unacceptable`] (`fleet.not_the_operator`) for a
    /// caller that is not a first mate.
    fn list_notes(&self) -> impl Future<Output = Result<ipc::FirstMateNotes, Refusal>> + Send;

    /// `settle_note` — what Armada's first mate did with a note held for it, kept on the note. [`Refusal::NotFound`] for a
    /// note never held, [`Refusal::Unacceptable`] for a caller that is not that note's first mate or an outcome missing
    /// what it names.
    fn settle_note(&self, note: String, settle: ipc::SettleNote) -> impl Future<Output = Result<ipc::FirstMateNote, Refusal>> + Send;

    /// `read_metrics` — a reading for each live metric recipe the project keeps, each fetched only where its last attempt is
    /// older than its interval. [`Refusal::NotFound`] for a project he has none of.
    fn read_metrics(&self, project: String) -> impl Future<Output = Result<ipc::MetricReadings, Refusal>> + Send;

    /// `try_metric` — a recipe run once, nothing kept.
    fn try_metric(&self, project: String, ask: ipc::TryMetric) -> impl Future<Output = Result<ipc::MetricReading, Refusal>> + Send;

    /// `save_metric` — a recipe tried and kept where it read, or where only this Mac's token is missing. [`Refusal::Unacceptable`]
    /// (`fleet.metric_unreadable`) for one that cannot read, and nothing is kept.
    fn save_metric(&self, project: String, ask: ipc::TryMetric) -> impl Future<Output = Result<ipc::MetricSaved, Refusal>> + Send;

    /// `remove_metric` — the recipe and its block on the board go. Removing one that is not kept is not an error.
    fn remove_metric(&self, project: String, id: String) -> impl Future<Output = Result<ipc::MetricReadings, Refusal>> + Send;

    /// `save_metric_token` — a token into this Mac's keychain under the credential's name, and the project read again.
    /// [`Refusal::Unacceptable`] (`fleet.metric_token_refused`) for a token the keychain will not take.
    fn save_metric_token(&self, project: String, save: ipc::SaveMetricToken) -> impl Future<Output = Result<ipc::MetricReadings, Refusal>> + Send;

    /// `list_ranked_issues` — the project's open, unassigned issues and other people's open pull requests, each named
    /// for the features it matched and ranked by the Jobs on them lately. Asks no forge beyond the issue lists Fleet holds.
    /// [`Refusal::NotFound`] for a project he has none of.
    fn list_ranked_issues(&self, project: String) -> impl Future<Output = Result<ipc::RankedIssues, Refusal>> + Send;

    /// `get_system_map` — one level of the project's system map: level one with neither `part` nor `feature`, level two
    /// with `part`, level three with `feature`, and level one with `lit`'s feature lit. Read from the project's files, no
    /// model. [`Refusal::NotFound`] for a project he has none of, a part or a feature it holds none of.
    fn get_system_map(&self, project: String, part: Option<String>, feature: Option<String>, lit: Option<String>) -> impl Future<Output = Result<ipc::SystemMap, Refusal>> + Send;

    /// `get_system_part` — what Fleet knows of one part, one feature, or neither for the whole project, in nine sections.
    /// [`Refusal::NotFound`] for a project, part or feature it holds none of.
    fn get_system_part(&self, project: String, part: Option<String>, feature: Option<String>) -> impl Future<Output = Result<ipc::SystemPartAnswers, Refusal>> + Send;

    /// `list_system_folder` — the names in one folder at the checkout's `HEAD`, folders first. [`Refusal::NotFound`] for a project
    /// or folder it holds none of.
    fn list_system_folder(&self, project: String, path: String) -> impl Future<Output = Result<ipc::SystemFolder, Refusal>> + Send;

    /// `map_system_with_librarian` — on his press, the librarian adds the parts detection missed; level one answers with them.
    fn map_system_with_librarian(&self, project: String) -> impl Future<Output = Result<ipc::SystemMap, Refusal>> + Send;

    /// `answer_system_addition` — keep, rework or remove one part the librarian added; level one answers.
    fn answer_system_addition(&self, project: String, answer: ipc::AnswerSystemAddition) -> impl Future<Output = Result<ipc::SystemMap, Refusal>> + Send;

    /// `get_project_store` — the claims store project `project` names, the Macs signed in to it, and whether a
    /// deploy or a join can run now. [`Refusal::NotFound`] for a project he has none of.
    fn get_project_store(&self, project: String) -> impl Future<Output = Result<ipc::ProjectStoreState, Refusal>> + Send;

    /// `get_project_claims` — every live claim in the store project `project` names, grouped by who holds it,
    /// named where this Mac can match the hash. [`Refusal::NotFound`] for a project he has none of.
    fn get_project_claims(&self, project: String) -> impl Future<Output = Result<ipc::ProjectClaims, Refusal>> + Send;

    /// `set_project_store` — join the project to a store by its address, or set it to none. Joining enrols every
    /// profile its repositories are bound to before the file names the store. [`Refusal::NotFound`] for a project he
    /// has none of, [`Refusal::Unacceptable`] for an address, a team or a profile that will not do, or a store that
    /// refused, and [`Refusal::Fault`] where the store did not answer.
    fn set_project_store(&self, project: String, set: ipc::SetProjectStore) -> impl Future<Output = Result<ipc::ProjectStoreState, Refusal>> + Send;

    /// `deploy_project_store` — put the project's store on his own Cloudflare account and join this Mac to it, or answer
    /// that a pasted token is needed. [`Refusal::NotFound`] for a project he has none of, [`Refusal::Unacceptable`] for a
    /// team that will not do or an account Cloudflare refused, and [`Refusal::Fault`] where Cloudflare did not answer.
    fn deploy_project_store(&self, project: String, deploy: ipc::DeployProjectStore) -> impl Future<Output = Result<ipc::StoreDeployed, Refusal>> + Send;

    /// `save_kit_values` — Kit's `values.yml`, whole. [`Refusal::Unacceptable`] for a word its key does not take.
    fn save_kit_values(&self, save: ipc::SaveKitValues) -> impl Future<Output = Result<ipc::KitValuesSaved, Refusal>> + Send;

    /// `merge_projects` — a project of this Mac's and a copy of another Mac's, of one name, made one. [`Refusal::NotFound`]
    /// for an id he has none of, [`Refusal::Unacceptable`] for names that differ, two of this Mac's or two copies, and a
    /// kept project that is not shared with his other Macs.
    fn merge_projects(&self, merge: ipc::MergeProjects) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `delete_project` — the project and its rows, and its file where Fleet keeps it itself.
    fn delete_project(&self, project: String) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `add_project_task` — a task he wrote, open, in a repository, at the end of a project or of the loose tasks.
    fn add_project_task(&self, task: NewProjectTask) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `add_project_subtask` — a task under a top-level task, open, at the end of its subtasks, in its repository and
    /// project. [`Refusal::Unacceptable`] for a parent that is an issue row or itself a subtask.
    fn add_project_subtask(&self, row: String, task: ProjectTask) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `link_task_issue` — an issue, by the tracker's reference, on a task. [`Refusal::Unacceptable`]
    /// for an issue row.
    fn link_task_issue(&self, row: String, link: LinkProjectIssue) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `unlink_task_issue` — takes an issue off a task; one it did not have changes nothing.
    fn unlink_task_issue(&self, row: String, link: LinkProjectIssue) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `link_task_job` — a running Job of the task's repository holds the task, and its subtasks, as if it had been started
    /// with it; a Job holding it already is replaced. [`Refusal::Unacceptable`] for an issue row, a Job of another repository
    /// or one that ended; [`Refusal::NotFound`] for a Job nobody knows.
    fn link_task_job(&self, row: String, link: LinkTaskJob) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `unlink_task_job` — lets a held task go to open, and the subtasks the same Job held; any other state changes nothing.
    fn unlink_task_job(&self, row: String) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `link_task_pull` — a pull request, by number, on a task. [`Refusal::Unacceptable`] for an issue row.
    fn link_task_pull(&self, row: String, link: LinkTaskPull) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `unlink_task_pull` — takes a pull request off a task; one it did not have changes nothing.
    fn unlink_task_pull(&self, row: String, link: LinkTaskPull) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `edit_project_task` — a task's title and notes, whole. [`Refusal::Unacceptable`] for an issue row.
    fn edit_project_task(&self, row: String, task: ProjectTask) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `link_project_issue` — an issue of a repository by the tracker's reference, at the end of a project or of the loose rows.
    fn link_project_issue(&self, link: NewProjectIssue) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `remove_project_row` — a task or a linked issue, either.
    fn remove_project_row(&self, row: String) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `move_project_row` — to a position among the rows of one parent of one project, either of which it may change.
    fn move_project_row(&self, row: String, to: MoveProjectRow) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `move_project_task_repository` — a top-level task and its subtasks to another repository Fleet serves; its links keep
    /// the repository each was linked in. [`Refusal::Unacceptable`] for a subtask, an issue row or a repository not served;
    /// [`Refusal::NotFound`] for a row nobody knows.
    fn move_project_task_repository(
        &self,
        row: String,
        to: MoveProjectTaskRepository,
    ) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `tick_project_task` — done, or open again. [`Refusal::Unacceptable`] for an issue row, whose
    /// state is the tracker's.
    fn tick_project_task(&self, row: String, tick: TickProjectTask) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `move_idea` — an idea to a stage, as a move by him; it clears a stage a Job proposed. [`Refusal::NotFound`] for a row
    /// nobody knows, [`Refusal::Unacceptable`] for an issue row.
    fn move_idea(&self, row: String, to: MoveIdea) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `confirm_idea_proposal` — the idea moves to the stage a Job proposed, as that Job's move. [`Refusal::Unacceptable`]
    /// where none is proposed.
    fn confirm_idea_proposal(&self, row: String) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `undo_idea_move` — takes a move back; it stays in the record as undone. [`Refusal::NotFound`] for a move the idea has not.
    fn undo_idea_move(&self, row: String, undo: UndoIdeaMove) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `get_idea_moves` — the idea's whole record of moves, oldest first.
    fn get_idea_moves(&self, row: String) -> impl Future<Output = Result<IdeaMoves, Refusal>> + Send;

    /// `link_idea` — what an idea became: a feature, a design, a Job or a test case. One already linked changes nothing.
    fn link_idea(&self, row: String, link: LinkIdea) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `unlink_idea` — takes a link off an idea; one it did not have changes nothing.
    fn unlink_idea(&self, row: String, link: LinkIdea) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `get_project_page` — a page and its newest revision. [`Refusal::NotFound`] for a project or a page there is none of.
    fn get_project_page(&self, project: String, page: String) -> impl Future<Output = Result<ProjectPage, Refusal>> + Send;

    /// `add_idea` — a Job writes an idea down, at stage `idea`, added by the Job `caller`'s connection is held by.
    /// [`Refusal::Unacceptable`] for a caller that is no Job, a blank title, and a title he removed from the project
    /// (`fleet.idea_removed_by_him`); [`Refusal::NotFound`] for a project he has none of.
    fn add_idea(&self, caller: Option<Caller>, idea: AddIdea) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `propose_idea_stage` — the stage a Job thinks the idea is at, kept as its one proposal. **The idea does not move.**
    /// [`Refusal::Unacceptable`] for a caller that is no Job or an issue row, [`Refusal::NotFound`] for a row nobody knows.
    fn propose_idea_stage(&self, caller: Option<Caller>, row: String, to: ProposeIdeaStage) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;

    /// `write_project_page` — a page's title or document, on the revision the edit was made on, by `caller`: a Job's, where its
    /// connection is held by one, else his. [`Refusal::IllegalMove`] for a page that moved on, [`Refusal::Unacceptable`] for a
    /// document that breaks a rule and for a Job writing a sub project's page it does not lead.
    fn write_project_page(
        &self,
        caller: Option<Caller>,
        project: String,
        page: String,
        write: WriteProjectPage,
    ) -> impl Future<Output = Result<ProjectPageRef, Refusal>> + Send;

    /// `add_project_note` — an empty note page at the end of a project's pages.
    fn add_project_note(&self, note: NewProjectNote) -> impl Future<Output = Result<ProjectPageRef, Refusal>> + Send;

    /// `remove_project_page` — a note's or a sub project's page. [`Refusal::Unacceptable`] for an idea's, which goes with its row.
    fn remove_project_page(&self, project: String, page: String) -> impl Future<Output = Result<ipc::Projects, Refusal>> + Send;
}
