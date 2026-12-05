//! Projects, as the fake answers them: one project named for the call that reached it, so a route
//! test reads what arrived. What Fleet keeps and reads is `fleet::projects`', against a real store.

use ipc::{
    AddIdea, EditProject, IdeaMoves, IssueState, LinkIdea, LinkProjectIssue, LinkTaskJob, LinkTaskPull, ManifestId, MoveIdea, MoveProjectRow, MoveProjectTaskRepository, NewProject,
    NewProjectIssue, NewProjectNote, NewProjectTask, Project, ProjectMember, ProjectPage, ProjectPageKind, ProjectPageRef, ProjectPlace, ProjectRow, ProjectTask,
    ProjectTaskState, ProposeIdeaStage, RunPlace, TickProjectTask, UndoIdeaMove, WireError, WriteProjectPage,
};

use std::sync::Arc;

use super::FakeDaemon;
use crate::{Caller, Projects, Refusal};

/// The answer to every call: one project, `project`, named `said`, with a task and an issue row, and a loose task.
fn store_state(project: &str, store: Option<ipc::ProjectStore>) -> ipc::ProjectStoreState {
    ipc::ProjectStoreState {
        project: project.to_string(),
        store,
        macs: Vec::new(),
        macs_unread: None,
        joined_here: false,
        deploy: ipc::StoreDeploy::TryTunnel,
        join: ipc::StoreJoin::Ready,
        token_page: "https://dash.example/tokens".to_string(),
    }
}

fn echoed(project: &str, said: String) -> ipc::Projects {
    let task = |id: &str, title: &str| ProjectRow::Task {
        id: id.to_string(),
        manifest_id: ManifestId::carried("armada"),
        title: title.to_string(),
        notes: String::new(),
        state: ProjectTaskState::Open,
        held_by: None,
        parent: None,
        issues: Vec::new(),
        pulls: Vec::new(),
        stage: Default::default(),
        proposed: None,
        last_move: None,
        links: Vec::new(),
        test: None,
        folded_into: Vec::new(),
        page: false,
        added_by: None,
    };
    ipc::Projects {
        projects: vec![Project {
            id: project.to_string(),
            name: said,
            members: vec![ProjectMember { manifest_id: ManifestId::carried("armada"), folder: None }],
            place: ProjectPlace { place: RunPlace::ThisMac, synced_folder: None, cloud: None },
            unread: None,
            values: None,
            shared_with_macs: false,
            store: None,
            mac: None,
            first_mate: None,
            pages: Vec::new(),
            rows: vec![
                task("r1", "Write the page"),
                ProjectRow::Issue {
                    id: "r2".to_string(),
                    manifest_id: ManifestId::carried("site"),
                    issue: "214".to_string(),
                    title: Some("Open issue".to_string()),
                    state: Some(IssueState::Open),
                },
            ],
        }],
        loose: vec![task("r9", "Not in a project")],
        left_out: Vec::new(),
        left_behind: Vec::new(),
    }
}

fn raised(code: &str, said: &str) -> WireError {
    WireError::raised(code, said, crate::tests::shapes::run_id())
}

/// Only `nope` is missing, so the route table's walk, which calls with `:project` as written, finds it routed.
fn held(project: &str) -> Result<(), Refusal> {
    match project {
        "nope" => Err(Refusal::NotFound(raised("fleet.no_such_project", "there is no project nope"))),
        _ => Ok(()),
    }
}

/// `r2` is the fake's issue row and `nope` no row.
fn idea_row(row: &str) -> Result<(), Refusal> {
    match row {
        "r2" => Err(Refusal::Unacceptable(raised("fleet.project_row_not_a_task", "an issue is not an idea"))),
        "nope" => Err(Refusal::NotFound(raised("fleet.no_such_project_row", "there is no row nope"))),
        _ => Ok(()),
    }
}

/// Only the page `gone` is missing.
fn page_held(page: &str) -> Result<(), Refusal> {
    match page {
        "gone" => Err(Refusal::NotFound(raised("fleet.no_such_page", "there is no page gone"))),
        _ => Ok(()),
    }
}

fn page_ref(id: &str, revision: u32) -> ProjectPageRef {
    ProjectPageRef {
        id: id.to_string(),
        kind: ProjectPageKind::Note,
        title: id.to_string(),
        row: None,
        sub_project: None,
        revision,
        edited_at: ipc::Instant::carried("2026-12-04T10:00:00.000Z"),
        release: None,
    }
}

fn named(name: &str) -> Result<(), Refusal> {
    match name.trim().is_empty() {
        true => Err(Refusal::Unacceptable(raised("fleet.project_blank", "a project needs a name"))),
        false => Ok(()),
    }
}

impl Projects for FakeDaemon {
    async fn list_projects(&self) -> Result<ipc::Projects, Refusal> {
        Ok(echoed("p1", "list_projects".to_string()))
    }

    async fn list_holding_projects(&self, manifest_id: Option<ManifestId>) -> Result<ipc::Projects, Refusal> {
        let held = manifest_id.as_ref().map_or("-", ManifestId::as_str);
        Ok(echoed("p1", format!("list_holding_projects {held}")))
    }

    async fn add_project(&self, project: NewProject) -> Result<ipc::Projects, Refusal> {
        named(&project.name)?;
        let members = project.members.as_ref().map_or(0, Vec::len);
        let place = project.place.as_ref().map_or(RunPlace::ThisMac, |one| one.place);
        if place == RunPlace::Repository {
            return Err(Refusal::Unacceptable(raised("fleet.project_place_refused", "a project is not kept in a repository")));
        }
        Ok(echoed("p1", format!("add_project {} {members} {place:?}", project.name)))
    }

    async fn edit_project(&self, project: String, edit: EditProject) -> Result<ipc::Projects, Refusal> {
        held(&project)?;
        if let Some(name) = &edit.name {
            named(name)?;
        }
        if edit.members.as_ref().is_some_and(|members| members.iter().any(|one| one.folder.as_deref() == Some(""))) {
            return Err(Refusal::Unacceptable(raised("fleet.project_malformed", "a folder is a path inside the repository")));
        }
        let members = edit.members.as_ref().map_or_else(|| "-".to_string(), |members| members.len().to_string());
        let place = edit.place.as_ref().map_or_else(|| "-".to_string(), |one| format!("{:?}", one.place));
        Ok(echoed(&project, format!("edit_project {} {members} {place}", edit.name.as_deref().unwrap_or("-"))))
    }

    async fn get_values(&self, project: Option<String>, manifest_id: Option<ManifestId>) -> Result<ipc::ResolvedValues, Refusal> {
        if let Some(project) = project.as_deref() {
            held(project)?;
        }
        let reached = format!("{} {}", project.as_deref().unwrap_or("-"), manifest_id.as_ref().map_or("-", ManifestId::as_str));
        let said = |value: Option<String>| ipc::ResolvedValue { value, from: ipc::ValueLayer::Default, learned: false, inherited: None, inherited_from: None };
        Ok(ipc::ResolvedValues {
            pr_mode: said(Some("ready".to_string())),
            auto_merge: said(Some("never".to_string())),
            review_model: said(Some(reached)),
            layout: said(None),
            theme: said(None),
            density: said(None),
            tracker: None,
            reviews: None,
            agent_starts: None,
            jobs_at_once: None,
            preview: None,
            versions: None,
            delivery: None,
            autonomy: Vec::new(),
            workflows: Vec::new(),
        })
    }

    async fn list_project_issues(&self, project: String, _refresh: bool) -> Result<ipc::ProjectIssueList, Refusal> {
        held(&project)?;
        Ok(ipc::ProjectIssueList { project, fetched_at: ipc::Instant::carried("2026-11-10T12:00:00Z"), issues: Vec::new(), stale: None })
    }

    async fn set_project_workflow(&self, project: String, set: ipc::SetProjectWorkflow) -> Result<ipc::Projects, Refusal> {
        held(&project)?;
        Ok(echoed(&project, format!("set_project_workflow {} {}", set.workflow, if set.on { "on" } else { "off" })))
    }

    async fn get_project_board(&self, project: String) -> Result<ipc::ProjectBoard, Refusal> {
        held(&project)?;
        Ok(ipc::ProjectBoard { project, layout: None })
    }

    async fn save_project_board(&self, project: String, save: ipc::SaveProjectBoard) -> Result<ipc::ProjectBoard, Refusal> {
        held(&project)?;
        Ok(ipc::ProjectBoard { project, layout: save.layout })
    }

    async fn get_first_mate(&self, project: String) -> Result<ipc::FirstMateContract, Refusal> {
        held(&project)?;
        Ok(ipc::FirstMateContract { project, ..ipc::FirstMateContract::default() })
    }

    async fn save_first_mate(&self, project: String, contract: ipc::FirstMateContract) -> Result<ipc::FirstMateContract, Refusal> {
        held(&project)?;
        Ok(ipc::FirstMateContract { project, ..contract })
    }

    async fn list_brings_examples(&self, project: String) -> Result<ipc::BringsExamples, Refusal> {
        held(&project)?;
        Ok(ipc::BringsExamples::default())
    }

    async fn write_brings_example(&self, project: String, write: ipc::WriteBringsExample) -> Result<ipc::BringsExample, Refusal> {
        held(&project)?;
        Ok(ipc::BringsExample { line: write.line, would_bring: write.would_bring, would_not: write.would_not, written_at: "2026-12-03T09:00:00Z".into() })
    }

    async fn list_errands(&self, project: String) -> Result<ipc::Errands, Refusal> {
        held(&project)?;
        Ok(ipc::Errands::default())
    }

    async fn set_errand(&self, project: String, set: ipc::SetErrand) -> Result<ipc::Errand, Refusal> {
        held(&project)?;
        Ok(ipc::Errand {
            id: "errand-1".into(),
            project,
            words: set.words,
            until: set.until,
            every: set.every,
            state: ipc::ErrandState::Open,
            set_at: "2026-12-03T09:10:00Z".into(),
            ended_at: None,
            ended_why: None,
        })
    }

    async fn end_errand(&self, project: String, errand: String, end: ipc::EndErrand) -> Result<ipc::Errand, Refusal> {
        held(&project)?;
        Ok(ipc::Errand {
            id: errand,
            project,
            words: "pause all Jobs".into(),
            until: None,
            every: None,
            state: ipc::ErrandState::Ended,
            set_at: "2026-12-03T09:10:00Z".into(),
            ended_at: Some("2026-12-03T10:00:00Z".into()),
            ended_why: Some(end.why),
        })
    }

    async fn read_item(&self, project: String, read: ipc::ReadItem) -> Result<ipc::ItemRead, Refusal> {
        held(&project)?;
        Err(Refusal::NotFound(raised("fleet.item_reading_elsewhere", &format!("project {project} has no Job {}", read.session_id.as_str()))))
    }

    async fn list_holds(&self, project: String) -> Result<ipc::ProjectHolds, Refusal> {
        held(&project)?;
        Ok(ipc::ProjectHolds::default())
    }

    async fn set_hold(&self, project: String, set: ipc::SetHold) -> Result<ipc::ProjectHold, Refusal> {
        held(&project)?;
        Ok(ipc::ProjectHold { id: "hold-1".into(), project, rule: set.rule, set_at: "2026-12-02T18:20:00Z".into(), set_by: ipc::HoldSetBy::FirstMate })
    }

    async fn lift_hold(&self, project: String, _hold: String) -> Result<ipc::ProjectHolds, Refusal> {
        held(&project)?;
        Ok(ipc::ProjectHolds::default())
    }

    async fn list_reminders(&self, project: String) -> Result<ipc::FirstMateReminders, Refusal> {
        held(&project)?;
        Ok(ipc::FirstMateReminders::default())
    }

    async fn set_reminder(&self, project: String, set: ipc::SetReminder) -> Result<ipc::FirstMateReminder, Refusal> {
        held(&project)?;
        Ok(ipc::FirstMateReminder {
            id: "reminder-1".into(),
            project,
            words: set.words,
            next_at: set.at.unwrap_or_default(),
            daily: set.daily_at.is_some(),
            daily_at: set.daily_at,
            set_at: "2026-12-02T18:40:00Z".into(),
            for_him: set.for_him,
        })
    }

    async fn drop_reminder(&self, project: String, _reminder: String) -> Result<ipc::FirstMateReminders, Refusal> {
        held(&project)?;
        Ok(ipc::FirstMateReminders::default())
    }

    async fn list_first_mate_acts(&self, project: String, _since: Option<String>) -> Result<ipc::FirstMateActs, Refusal> {
        held(&project)?;
        Ok(ipc::FirstMateActs::default())
    }

    async fn start_lead(self: Arc<Self>, project: String, start: ipc::StartLead) -> Result<ipc::SubProject, Refusal> {
        held(&project)?;
        Ok(ipc::SubProject {
            id: "sub-1".into(),
            name: start.name.unwrap_or_else(|| start.goal.clone()),
            project,
            goal: start.goal,
            jobs: Vec::new(),
            features: Vec::new(),
            orchestrator: Some(ipc::SessionId::carried("lead-1")),
            started_at: ipc::Instant::carried("2026-12-03T09:00:00Z"),
            ended_at: None,
            release: None,
        })
    }

    async fn list_held_starts(&self, project: String) -> Result<ipc::HeldStarts, Refusal> {
        held(&project)?;
        Ok(ipc::HeldStarts::default())
    }

    async fn settle_start(self: Arc<Self>, project: String, start: String, settle: ipc::SettleStart) -> Result<ipc::HeldStart, Refusal> {
        held(&project)?;
        Ok(ipc::HeldStart {
            id: start,
            project,
            job: "job-1".into(),
            title: "A start".into(),
            message: "Do it.".into(),
            kind: None,
            workflow: None,
            held_at: "2026-12-03T09:00:00Z".into(),
            state: ipc::HeldStartState::Settled,
            outcome: Some(settle.outcome),
            settled_at: Some("2026-12-03T09:01:00Z".into()),
        })
    }

    async fn undo_first_mate_act(self: Arc<Self>, project: String, act: String, _undo: ipc::UndoFirstMateAct) -> Result<ipc::FirstMateAct, Refusal> {
        held(&project)?;
        Ok(ipc::FirstMateAct {
            id: act,
            project,
            at: "2026-12-02T18:30:00Z".into(),
            operation: "pause_session".into(),
            job: None,
            words: String::new(),
            detail: None,
            outcome: ipc::FirstMateActOutcome::Done,
            why: None,
            undone_at: Some("2026-12-02T18:40:00Z".into()),
        })
    }

    async fn list_notes(&self) -> Result<ipc::FirstMateNotes, Refusal> {
        Ok(ipc::FirstMateNotes::default())
    }

    async fn settle_note(&self, note: String, settle: ipc::SettleNote) -> Result<ipc::FirstMateNote, Refusal> {
        Ok(ipc::FirstMateNote {
            id: note,
            kind: ipc::NoteKind::Bug,
            title: "Title".into(),
            words: "What".into(),
            session_id: "session".into(),
            job_title: String::new(),
            project: None,
            held_at: "2026-12-03T01:00:00Z".into(),
            lapsed_at: None,
            settled: Some(ipc::NoteSettled { outcome: settle.outcome, at: "2026-12-03T01:05:00Z".into(), by: "mate".into(), mac: None }),
            mac: None,
            from_mac: None,
        })
    }

    async fn read_metrics(&self, project: String) -> Result<ipc::MetricReadings, Refusal> {
        held(&project)?;
        Ok(ipc::MetricReadings { project, readings: Vec::new() })
    }

    async fn try_metric(&self, project: String, ask: ipc::TryMetric) -> Result<ipc::MetricReading, Refusal> {
        held(&project)?;
        Ok(ipc::MetricReading { id: ask.recipe.id, title: ask.recipe.title, state: ipc::MetricState::Read, answer: None, read_at: None, kept: Vec::new() })
    }

    async fn save_metric(&self, project: String, ask: ipc::TryMetric) -> Result<ipc::MetricSaved, Refusal> {
        held(&project)?;
        let reading = ipc::MetricReading { id: ask.recipe.id.clone(), title: ask.recipe.title.clone(), state: ipc::MetricState::Read, answer: None, read_at: None, kept: Vec::new() };
        Ok(ipc::MetricSaved { project, recipe: ask.recipe, reading })
    }

    async fn remove_metric(&self, project: String, _id: String) -> Result<ipc::MetricReadings, Refusal> {
        held(&project)?;
        Ok(ipc::MetricReadings { project, readings: Vec::new() })
    }

    async fn save_metric_token(&self, project: String, _save: ipc::SaveMetricToken) -> Result<ipc::MetricReadings, Refusal> {
        held(&project)?;
        Ok(ipc::MetricReadings { project, readings: Vec::new() })
    }

    async fn list_ranked_issues(&self, project: String) -> Result<ipc::RankedIssues, Refusal> {
        held(&project)?;
        Ok(ipc::RankedIssues { project, days: 30, fetched_at: None, might_pick_up: Vec::new(), might_be_interested: Vec::new(), by_librarian: None })
    }

    async fn get_system_map(&self, project: String, part: Option<String>, feature: Option<String>, _lit: Option<String>) -> Result<ipc::SystemMap, Refusal> {
        held(&project)?;
        Ok(ipc::SystemMap { project, part, feature, parts: Vec::new(), links: Vec::new(), features: Vec::new(), stops: Vec::new(), librarian_at: None, lit: None })
    }

    async fn get_system_part(&self, project: String, part: Option<String>, feature: Option<String>) -> Result<ipc::SystemPartAnswers, Refusal> {
        held(&project)?;
        Ok(ipc::SystemPartAnswers {
            project,
            part: part.unwrap_or_default(),
            feature,
            features: Vec::new(),
            code: Vec::new(),
            working: Vec::new(),
            owners: Vec::new(),
            owner_days: 30,
            looks: None,
            has_screen: false,
            docs: Vec::new(),
            monitor: Vec::new(),
            issues: Vec::new(),
            tracker: false,
            pulls: Vec::new(),
        })
    }

    async fn list_system_folder(&self, project: String, path: String) -> Result<ipc::SystemFolder, Refusal> {
        held(&project)?;
        Ok(ipc::SystemFolder { project, path, entries: Vec::new() })
    }

    async fn map_system_with_librarian(&self, project: String) -> Result<ipc::SystemMap, Refusal> {
        self.get_system_map(project, None, None, None).await
    }

    async fn answer_system_addition(&self, project: String, _answer: ipc::AnswerSystemAddition) -> Result<ipc::SystemMap, Refusal> {
        self.get_system_map(project, None, None, None).await
    }

    async fn get_project_store(&self, project: String) -> Result<ipc::ProjectStoreState, Refusal> {
        held(&project)?;
        Ok(store_state(&project, None))
    }

    async fn get_project_claims(&self, project: String) -> Result<ipc::ProjectClaims, Refusal> {
        held(&project)?;
        Ok(ipc::ProjectClaims { project, store: false, unread: None, holders: Vec::new() })
    }

    async fn set_project_store(&self, project: String, set: ipc::SetProjectStore) -> Result<ipc::ProjectStoreState, Refusal> {
        held(&project)?;
        let store = set.store.map(|join| ipc::ProjectStore { address: join.address, team: join.team, worker: None, deployed: None, joins_unlimited: false, account_id: join.account_id });
        Ok(store_state(&project, store))
    }

    async fn deploy_project_store(&self, project: String, deploy: ipc::DeployProjectStore) -> Result<ipc::StoreDeployed, Refusal> {
        held(&project)?;
        if deploy.cloudflare_token.is_none() {
            return Ok(ipc::StoreDeployed::NeedsToken { page: "https://dash.example/tokens".to_string(), said: "refused".to_string() });
        }
        let store = ipc::ProjectStore {
            address: "https://armada-store.person.workers.dev".to_string(),
            team: deploy.team,
            worker: Some("armada-store".to_string()),
            deployed: Some("2026-11-14T10:00:00.000Z".to_string()),
            joins_unlimited: false,
            account_id: None,
        };
        Ok(ipc::StoreDeployed::Deployed { state: store_state(&project, Some(store)), join_said: None })
    }

    async fn save_kit_values(&self, save: ipc::SaveKitValues) -> Result<ipc::KitValuesSaved, Refusal> {
        if save.values.auto_merge.as_deref() == Some("sometimes") {
            return Err(Refusal::Unacceptable(raised("fleet.project_values_refused", "not an auto merge")));
        }
        Ok(ipc::KitValuesSaved { file: "kit/values.yml".to_string(), values: save.values })
    }

    async fn merge_projects(&self, merge: ipc::MergeProjects) -> Result<ipc::Projects, Refusal> {
        held(&merge.kept)?;
        held(&merge.gone)?;
        Ok(echoed(&merge.kept, format!("merge_projects {} {} {}", merge.kept, merge.gone, merge.from_gone.join(","))))
    }

    async fn delete_project(&self, project: String) -> Result<ipc::Projects, Refusal> {
        held(&project)?;
        Ok(echoed(&project, "delete_project".to_string()))
    }

    async fn add_project_task(&self, task: NewProjectTask) -> Result<ipc::Projects, Refusal> {
        let project = task.project.as_deref().unwrap_or("-");
        held(project)?;
        Ok(echoed("p1", format!("add_project_task {} {project} {} / {}", task.manifest_id.as_str(), task.title, task.notes)))
    }

    async fn add_project_subtask(&self, row: String, task: ProjectTask) -> Result<ipc::Projects, Refusal> {
        if row == "r3" {
            return Err(Refusal::Unacceptable(raised("fleet.project_subtask_too_deep", "a subtask has no subtasks")));
        }
        Ok(echoed("p1", format!("add_project_subtask {row} {} / {}", task.title, task.notes)))
    }

    async fn link_task_issue(&self, row: String, link: LinkProjectIssue) -> Result<ipc::Projects, Refusal> {
        Ok(echoed("p1", format!("link_task_issue {row} {}", link.issue)))
    }

    async fn unlink_task_issue(&self, row: String, link: LinkProjectIssue) -> Result<ipc::Projects, Refusal> {
        Ok(echoed("p1", format!("unlink_task_issue {row} {}", link.issue)))
    }

    async fn link_task_job(&self, row: String, link: LinkTaskJob) -> Result<ipc::Projects, Refusal> {
        Ok(echoed("p1", format!("link_task_job {row} {}", link.session_id.as_str())))
    }

    async fn unlink_task_job(&self, row: String) -> Result<ipc::Projects, Refusal> {
        Ok(echoed("p1", format!("unlink_task_job {row}")))
    }

    async fn link_task_pull(&self, row: String, link: LinkTaskPull) -> Result<ipc::Projects, Refusal> {
        Ok(echoed("p1", format!("link_task_pull {row} {}", link.number)))
    }

    async fn unlink_task_pull(&self, row: String, link: LinkTaskPull) -> Result<ipc::Projects, Refusal> {
        Ok(echoed("p1", format!("unlink_task_pull {row} {}", link.number)))
    }

    async fn edit_project_task(&self, row: String, task: ProjectTask) -> Result<ipc::Projects, Refusal> {
        Ok(echoed("p1", format!("edit_project_task {row} {} / {}", task.title, task.notes)))
    }

    async fn link_project_issue(&self, link: NewProjectIssue) -> Result<ipc::Projects, Refusal> {
        let project = link.project.as_deref().unwrap_or("-");
        held(project)?;
        Ok(echoed("p1", format!("link_project_issue {} {project} {}", link.manifest_id.as_str(), link.issue)))
    }

    async fn remove_project_row(&self, row: String) -> Result<ipc::Projects, Refusal> {
        Ok(echoed("p1", format!("remove_project_row {row}")))
    }

    async fn move_project_row(&self, row: String, to: MoveProjectRow) -> Result<ipc::Projects, Refusal> {
        held(to.project.as_deref().unwrap_or("-"))?;
        Ok(echoed(
            "p1",
            format!(
                "move_project_row {row} {} {} {}",
                to.project.as_deref().unwrap_or("-"),
                to.position,
                to.parent.as_deref().unwrap_or("-")
            ),
        ))
    }

    /// `r2` is the fake's issue row, `r3` a subtask and `nope` no row, each refused as Fleet refuses it.
    async fn move_project_task_repository(&self, row: String, to: MoveProjectTaskRepository) -> Result<ipc::Projects, Refusal> {
        match row.as_str() {
            "r2" => Err(Refusal::Unacceptable(raised("fleet.project_row_not_a_task", "an issue row keeps its tracker's repository"))),
            "r3" => Err(Refusal::Unacceptable(raised("fleet.project_subtask_too_deep", "a subtask moves with its task"))),
            "nope" => Err(Refusal::NotFound(raised("fleet.no_such_project_row", "there is no row nope"))),
            _ => Ok(echoed("p1", format!("move_project_task_repository {row} {}", to.manifest_id.as_str()))),
        }
    }

    /// `r2` is the fake's issue row, and ticking it is refused as Fleet refuses it.
    async fn tick_project_task(&self, row: String, tick: TickProjectTask) -> Result<ipc::Projects, Refusal> {
        if row == "r2" {
            return Err(Refusal::Unacceptable(raised(
                "fleet.project_row_not_a_task",
                "an issue's state is its tracker's",
            )));
        }
        Ok(echoed("p1", format!("tick_project_task {row} {}", tick.done)))
    }

    /// `r2` is the fake's issue row and `nope` no row, each refused as Fleet refuses it.
    async fn move_idea(&self, row: String, to: MoveIdea) -> Result<ipc::Projects, Refusal> {
        idea_row(&row)?;
        Ok(echoed("p1", format!("move_idea {row} {:?}", to.stage)))
    }

    /// `r1` has nothing proposed.
    async fn confirm_idea_proposal(&self, row: String) -> Result<ipc::Projects, Refusal> {
        idea_row(&row)?;
        if row == "r1" {
            return Err(Refusal::Unacceptable(raised("fleet.idea_nothing_proposed", "no Job has proposed a stage")));
        }
        Ok(echoed("p1", format!("confirm_idea_proposal {row}")))
    }

    /// `m404` is a move the idea has not.
    async fn undo_idea_move(&self, row: String, undo: UndoIdeaMove) -> Result<ipc::Projects, Refusal> {
        idea_row(&row)?;
        if undo.move_id == "m404" {
            return Err(Refusal::NotFound(raised("fleet.no_such_idea_move", "the idea has no such move")));
        }
        Ok(echoed("p1", format!("undo_idea_move {row} {}", undo.move_id)))
    }

    async fn get_idea_moves(&self, row: String) -> Result<IdeaMoves, Refusal> {
        idea_row(&row)?;
        Ok(IdeaMoves { moves: Vec::new() })
    }

    async fn link_idea(&self, row: String, link: LinkIdea) -> Result<ipc::Projects, Refusal> {
        idea_row(&row)?;
        Ok(echoed("p1", format!("link_idea {row} {}", ipc::encode(&link.link).unwrap_or_default())))
    }

    async fn unlink_idea(&self, row: String, link: LinkIdea) -> Result<ipc::Projects, Refusal> {
        idea_row(&row)?;
        Ok(echoed("p1", format!("unlink_idea {row} {}", ipc::encode(&link.link).unwrap_or_default())))
    }

    async fn get_project_page(&self, project: String, page: String) -> Result<ProjectPage, Refusal> {
        held(&project)?;
        page_held(&page)?;
        let document = ipc::blocks::BlockDocument {
            title: page.clone(),
            kind: "note".to_string(),
            theme: Default::default(),
            changes: Vec::new(),
            blocks: Vec::new(),
        };
        Ok(ProjectPage { page: page_ref(&page, 1), document })
    }

    /// A Job's act: a call placed to no Job is refused as Fleet refuses it, and `removed` is a title he took out.
    async fn add_idea(&self, caller: Option<Caller>, idea: AddIdea) -> Result<ipc::Projects, Refusal> {
        if caller.is_none() {
            return Err(Refusal::Unacceptable(raised("fleet.idea_act_not_a_jobs", "only a Job Fleet holds may call this")));
        }
        if idea.title.trim().is_empty() {
            return Err(Refusal::Unacceptable(raised("fleet.project_blank", "an idea needs a title")));
        }
        if idea.title.trim() == "removed" {
            return Err(Refusal::Unacceptable(raised("fleet.idea_removed_by_him", "he removed it from this project")));
        }
        Ok(echoed("p1", format!("add_idea {} {}", idea.project.as_deref().unwrap_or("-"), idea.title.trim())))
    }

    /// A Job's act, on `r1` and not on `r2`, the fake's issue row.
    async fn propose_idea_stage(&self, caller: Option<Caller>, row: String, to: ProposeIdeaStage) -> Result<ipc::Projects, Refusal> {
        if caller.is_none() {
            return Err(Refusal::Unacceptable(raised("fleet.idea_act_not_a_jobs", "only a Job Fleet holds may call this")));
        }
        idea_row(&row)?;
        Ok(echoed("p1", format!("propose_idea_stage {row} {:?}", to.stage)))
    }

    /// `old` is a page that moved on, so a save made on revision 1 is refused as Fleet refuses it.
    async fn write_project_page(&self, _caller: Option<Caller>, project: String, page: String, write: WriteProjectPage) -> Result<ProjectPageRef, Refusal> {
        held(&project)?;
        page_held(&page)?;
        if page == "old" && write.base.is_some_and(|base| base < 2) {
            return Err(Refusal::IllegalMove(raised("fleet.page_moved_on", "the page is at revision 2")));
        }
        Ok(page_ref(&page, write.base.map_or(1, |base| base + 1)))
    }

    async fn add_project_note(&self, note: NewProjectNote) -> Result<ProjectPageRef, Refusal> {
        held(&note.project)?;
        if note.title.trim().is_empty() {
            return Err(Refusal::Unacceptable(raised("fleet.project_blank", "a note needs a title")));
        }
        Ok(ProjectPageRef { title: note.title.trim().to_string(), ..page_ref("n1", 1) })
    }

    /// `idea` is an idea's page, which goes with its row.
    async fn remove_project_page(&self, project: String, page: String) -> Result<ipc::Projects, Refusal> {
        held(&project)?;
        page_held(&page)?;
        if page == "idea" {
            return Err(Refusal::Unacceptable(raised("fleet.page_of_an_idea", "an idea's page goes with its row")));
        }
        Ok(echoed("p1", format!("remove_project_page {project} {page}")))
    }
}
