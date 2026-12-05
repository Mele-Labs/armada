//! A Job holding the written tasks of a project it was started with. `docs/practices/protocol/projects.md`.
//!
//! **A task is held from the Job's start**, and only a written task: a linked issue row keeps no
//! state and is only named, so the Job's brief can carry it. Every move here publishes the
//! projects whole, as a person's own write does.

use api::Refusal;
use ipc::{
    Instant, ManifestId, SessionId, StageFact, TaskPullState, ProjectRowRef, SessionRecord, WaitingAct, WaitingActKind, WaitingItem,
    WaitingOption, WaitingSource,
};
use store::{KeptAsked, KeptMoveBy, KeptProjects, KeptRowItem, SessionState, Store, LOOSE_PROJECT};

use crate::daemon::Fleet;
use crate::project_ideas::{by_fact, by_person};
use crate::session_host::NO_SUCH_SESSION;

/// A Job to hold a task has ended. A 422.
const JOB_ENDED: &str = "fleet.project_job_ended";

/// The move Fleet makes on `fact`, at `at`.
fn fact_by(fact: StageFact, at: &str) -> KeptMoveBy {
    by_fact(&fact, at)
}

/// The ids of the subtasks of task `row`.
pub fn subtasks_of<'k>(kept: &'k KeptProjects, row: &'k str) -> impl Iterator<Item = String> + 'k {
    kept.projects
        .iter()
        .flat_map(|project| &project.rows)
        .chain(&kept.loose)
        .filter(move |sub| matches!(&sub.item, KeptRowItem::Task { parent: Some(of), .. } if of == row))
        .map(|sub| sub.id.clone())
}

/// The id of the ask about one project's tasks: `task_done:<project>`, and `task_done:loose` for the tasks in none.
const TASK_DONE: &str = "task_done:";
const LOOSE_ASK: &str = "loose";

/// What the person is asked about the tasks a Job finished in one project. Choice 0 and 1 are the
/// options in this order: `answer_waiting` takes the index.
pub fn task_done_item(asked: &KeptAsked) -> WaitingItem {
    let option = |label: &str| WaitingOption { label: label.to_string(), description: None, picture: None };
    let which = if asked.project_id == LOOSE_PROJECT { LOOSE_ASK } else { asked.project_id.as_str() };
    let id = format!("{TASK_DONE}{which}");
    let text = match asked.tasks.as_slice() {
        [(_, title)] => format!("Mark {title} done?"),
        _ if asked.project_id == LOOSE_PROJECT => "Mark the tasks done?".to_string(),
        _ => format!("Mark the {} tasks done?", asked.project_name),
    };
    WaitingItem {
        order: 0,
        why: String::new(),
        approves: false,
        act: Some(WaitingAct { kind: WaitingActKind::Answer, target: id.clone(), on: None }),
        id,
        text,
        since: Instant::carried(&asked.since),
        source: WaitingSource::TaskDone,
        options: vec![option("Mark done"), option("Keep open")],
        steps: Vec::new(),
        place: None,
        confirmed: false,
        holders: Vec::new(),
        creating_since: None,
        create_refused: None,
        artifact: None,
        goal_met: None,
        done: None,
        quiz: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
        check_leftovers: None,
        check_ask: None,
        first_mate: None,
    }
}

impl Fleet {
    /// The written tasks among `named`, by row id, once every row is known. **All or nothing**: one
    /// row that is missing refuses the start. A row of any repository is held, whatever the Job's
    /// own: a task keeps the repository it was filed in. An issue row passes and is not returned.
    pub async fn project_rows_checked(&self, named: &[ProjectRowRef]) -> Result<Vec<String>, Refusal> {
        let store = self.store().lock().await;
        let kept = store.projects().map_err(|why| self.ledger_fault(why))?;
        let mut tasks = Vec::new();
        for one in named {
            let (_, row) = self.row_in(&kept, &one.row)?;
            if matches!(row.item, store::KeptRowItem::Task { .. }) {
                tasks.push(one.row.clone());
            }
            // A task held with its subtasks: naming a parent names them all.
            tasks.extend(subtasks_of(&kept, &one.row));
        }
        let mut seen = std::collections::HashSet::new();
        tasks.retain(|one| seen.insert(one.clone()));
        Ok(tasks)
    }

    /// `session` may hold tasks: a Job Fleet has a record of, still running, in any repository.
    pub fn job_may_hold(&self, store: &Store, session: &str) -> Result<(), Refusal> {
        let Some(job) = store.session(session).map_err(|why| self.ledger_fault(why))? else {
            return Err(Refusal::NotFound(self.project_refusal(NO_SUCH_SESSION, format!("no job is named {session}"))));
        };
        if job.state == SessionState::Ended {
            return Err(Refusal::Unacceptable(self.project_refusal(JOB_ENDED, format!("job {session} has ended"))));
        }
        Ok(())
    }

    /// `session` holds `tasks`, by row id, from now, and his projects are published.
    pub async fn project_tasks_held(&self, session: &str, tasks: &[String]) {
        let by = fact_by(StageFact::JobStarted { session_id: SessionId::carried(session) }, self.now().as_str());
        let held = self.store().lock().await.hold_project_tasks(session, tasks, &by);
        if let Err(why) = held {
            self.session_warned(session, "a job's project tasks were not held", format!("{why:?}"));
            return;
        }
        self.projects_published().await;
    }

    /// His projects as they stand, published as `projects.changed`.
    pub async fn projects_published(&self) {
        let kept = self.store().lock().await.projects();
        let Ok(kept) = kept else {
            return;
        };
        let projects = self.projects_on_the_wire(kept).await;
        self.publish(ipc::Event::ProjectsChanged(projects));
    }

    /// `answer_waiting` on a `task_done` item: choice 0 marks what the Job asked about in that
    /// project done, 1 opens it again. The agent is told nothing: it finished, and the Job may be gone.
    pub async fn task_done_chosen(
        &self,
        session: &str,
        item: &str,
        choice: Option<u32>,
    ) -> Result<SessionRecord, Refusal> {
        let done = match choice {
            Some(0) => true,
            Some(1) => false,
            _ => {
                return Err(self.hosted_refusal(
                    "fleet.session_waiting_empty",
                    "whether the tasks are done is answered by choosing Mark done or Keep open",
                ))
            }
        };
        let project = item.strip_prefix(TASK_DONE).unwrap_or(item);
        let project = if project == LOOSE_ASK { LOOSE_PROJECT } else { project };
        let record = {
            let mut store = self.store().lock().await;
            let kept = store.session(session).map_err(|why| self.ledger_fault(why))?;
            let kept = kept.ok_or_else(|| self.settled_already())?;
            let by = by_person(self.now().as_str());
            let changed = store.settle_asked_project_tasks(session, project, done, &by).map_err(|why| self.ledger_fault(why))?;
            if changed == 0 {
                return Err(self.settled_already());
            }
            self.ledger_row(&store, &kept)?
        };
        self.publish(ipc::Event::SessionChanged(record.clone()));
        self.projects_published().await;
        Ok(record)
    }

    /// `session` said it is done, or its pull request merged: what it holds is asked about, and
    /// the Job and the projects are published. Nothing happens for a Job holding no task.
    pub async fn project_tasks_asked(&self, session: &str) {
        self.project_tasks_asked_on(session, StageFact::JobFinished { session_id: SessionId::carried(session) }).await;
    }

    /// [`Fleet::project_tasks_asked`], the move kept as made on `fact`.
    async fn project_tasks_asked_on(&self, session: &str, fact: StageFact) {
        let at = self.now().as_str().to_string();
        let by = fact_by(fact, &at);
        match self.store().lock().await.ask_held_project_tasks(session, &at, &by) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        let _ = self.published_hosted(session).await;
        self.projects_published().await;
    }

    /// Pull request `number` merged: every Job that held it is asked about its held tasks. **Held, not
    /// standing**, as a merge reads it, and idempotent: a task already asked is not asked again.
    pub async fn tasks_asked_by_merge(&self, served: &crate::repositories::Served, number: u64) {
        let manifest = served.manifest().id().as_str().to_string();
        let holders: Vec<String> = self
            .store()
            .lock()
            .await
            .attachments_at("pr", &number.to_string(), Some(&manifest))
            .unwrap_or_default()
            .into_iter()
            .filter(|row| row.holder.kind == store::HolderKind::Session)
            .map(|row| row.holder.id)
            .collect();
        for session in holders {
            self.project_tasks_asked_on(&session, StageFact::Merged { number, manifest_id: ManifestId::carried(manifest.clone()) }).await;
        }
    }

    /// Pull request `number` merged: each task linked to it that is open, or held, is asked about, once.
    /// **Whoever opened it**: a person linked it, and nobody's Job need have. A Job holding a task keeps its
    /// ask on its list; a task with none is asked on the rows alone. The forge's answer for it is kept as
    /// merged. Whether any task was asked, in which case the projects are published.
    pub async fn tasks_asked_by_linked_pull(&self, manifest: &str, number: u64, title: &str) -> bool {
        self.tracking().pulls.keep(manifest, number, self.now(), (TaskPullState::Merged, title.to_string()));
        let at = self.now().as_str().to_string();
        let by = fact_by(StageFact::Merged { number, manifest_id: ManifestId::carried(manifest) }, &at);
        let asked = self.store().lock().await.ask_pulled_project_tasks(manifest, number, &at, &by);
        let Ok(asked) = asked else {
            return false;
        };
        if asked.is_empty() {
            return false;
        }
        let mut jobs: Vec<&String> = asked.iter().filter(|one| !one.is_empty()).collect();
        jobs.sort_unstable();
        jobs.dedup();
        for session in jobs {
            let _ = self.published_hosted(session).await;
        }
        self.projects_published().await;
        true
    }

    /// `session` is over: what it held and did not finish is open again. What it asked about stays asked.
    pub async fn project_tasks_freed(&self, session: &str) {
        let by = fact_by(StageFact::JobLetGo { session_id: SessionId::carried(session) }, self.now().as_str());
        match self.store().lock().await.free_held_project_tasks(session, &by) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        self.projects_published().await;
    }
}
