//! Sub projects: the Jobs the owner picked in the Jobs list, kept under a name and his goal with the features they worked
//! in at the press, and the orchestrator, an ordinary Job that coordinates them. Fleet keeps only what he picked; the Jobs
//! list adds the live Jobs that join from `list_features`. `docs/concepts/feature-catalog.md`, *Sub projects*.
//!
//! **The Goal met? card is derived on every read** of the orchestrator's list, from the sub project and its Jobs, so a
//! restart keeps it. It stands once the orchestrator's `all_done` stands or every Job of it merged or ended. Agree folds
//! the sub project away and Not yet holds the card back until the orchestrator next calls `all_done`.


use api::Refusal;
use ipc::{
    GoalMet, Instant, LandedPull, SessionId, SetSubProjectRelease, SubProject, UngroupSubProject, WaitingAct, WaitingActKind,
    WaitingItem, WaitingOption, WaitingSource, WireError,
};
use store::{KeptSubProject, Store};

use crate::Library;

pub const NO_NAME: &str = "fleet.sub_project_no_name";
pub const NO_GOAL: &str = "fleet.sub_project_no_goal";
pub const NO_JOBS: &str = "fleet.sub_project_no_jobs";
/// A picked Job is filed in no project, or in another one than the sub project's.
pub const ACROSS_PROJECTS: &str = "fleet.sub_project_across_projects";
pub const NO_SUCH_SUB_PROJECT: &str = "fleet.no_such_sub_project";
/// A release date is not `YYYY-MM-DD`. A 422.
pub const NOT_A_DATE: &str = "fleet.release_not_a_date";
/// A lead's project holds no repository Fleet serves, or not the one named.
pub const NO_REPOSITORY: &str = "fleet.sub_project_no_repository";
/// The Job to turn has ended, is not Fleet's to host, or orchestrates a sub project already.
pub const NOT_TURNABLE: &str = "fleet.sub_project_not_turnable";

/// The id of the Goal met? item: `goal_met:<sub project id>`.
pub const GOAL_MET: &str = "goal_met:";
/// Choice 0 folds the sub project away.
pub const AGREE: u32 = 0;
/// Choice 1 keeps it open.
pub const NOT_YET: u32 = 1;

pub fn wire_of(kept: KeptSubProject) -> SubProject {
    SubProject {
        id: kept.id,
        project: kept.project,
        name: kept.name,
        goal: kept.goal,
        jobs: kept.jobs.iter().map(SessionId::carried).collect(),
        features: kept.features,
        orchestrator: kept.orchestrator.map(SessionId::carried),
        started_at: Instant::carried(kept.started_at),
        ended_at: kept.ended_at.map(Instant::carried),
        release: kept.release,
    }
}

/// What the orchestrator is told it is: its sub project, the goal and the Jobs, by title and id.
pub fn orchestrator_brief(kept: &KeptSubProject, jobs: &[(String, String)]) -> String {
    let mut brief = format!(
        "You are the orchestrator of the sub project \"{}\" in project {}. The owner talks to you here as he talks to any Job.\n\nGoal: {}\n\nIts Jobs:\n",
        kept.name, kept.project, kept.goal
    );
    for (title, id) in jobs {
        brief.push_str(&format!("- {title} ({id})\n"));
    }
    if jobs.is_empty() {
        brief.push_str("None yet: plan the goal, then start them.\n");
    }
    brief.push_str(
        "\nCoordinate these Jobs toward the goal: read where each stands, tell a Job what it needs, and start another Job \
         with start_another_job where the goal needs one. The Jobs write the code. Call all_done once the goal is met, \
         and the owner answers Goal met? on your card.\n\nYou are this sub project's lead. You never land work of your own, so \
         you hold no slot: your commands and your pages under .armada/documents run where you stand, and any change to \
         code goes to one of your Jobs. Your starts go through the project's first mate like any Job's, and two of your \
         Jobs run at a time. Your Jobs ask you first: settle what your plan covers and pass up the rest, which goes to \
         the first mate and then to the owner. When the owner tells you one thing and the first mate another, do \
         neither: tell the first mate, which brings him the clash.",
    );
    brief
}

/// What Fleet reads for the Goal met? card of the sub project a Job orchestrates.
#[derive(Clone, Debug)]
pub struct GoalAsk {
    pub kept: KeptSubProject,
    /// Every Job of it merged a pull request or ended.
    pub members_done: bool,
    pub landed: Vec<LandedPull>,
}

/// The Goal met? item, where it stands: the orchestrator's `done` since `done`, after his last Not yet, or every Job of
/// the sub project done before he said Not yet at all.
pub fn goal_met_item(ask: &GoalAsk, done: Option<&str>) -> Option<WaitingItem> {
    let not_yet = ask.kept.not_yet_at.as_deref();
    let by_done = done.filter(|done| not_yet.is_none_or(|said| *done > said));
    let by_jobs = (ask.members_done && not_yet.is_none()).then_some(ask.kept.started_at.as_str());
    let since = by_done.or(by_jobs)?;
    let option = |label: &str| WaitingOption { label: label.to_string(), description: None, picture: None };
    let id = format!("{GOAL_MET}{}", ask.kept.id);
    Some(WaitingItem {
        order: 0,
        why: String::new(),
        approves: false,
        act: Some(WaitingAct { kind: WaitingActKind::Answer, target: id.clone(), on: None }),
        id,
        text: String::from("Goal met?"),
        since: Instant::carried(since),
        source: WaitingSource::GoalMet,
        options: vec![option("Agree"), option("Not yet")],
        steps: Vec::new(),
        place: None,
        confirmed: false,
        holders: Vec::new(),
        creating_since: None,
        create_refused: None,
        artifact: None,
        goal_met: Some(GoalMet { sub_project: ask.kept.id.clone(), goal: ask.kept.goal.clone(), landed: ask.landed.clone() }),
        done: None,
        quiz: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
        check_leftovers: None,
        check_ask: None,
        first_mate: None,
    })
}

impl Library {
    pub fn sub_project_refused(&self, code: &'static str, why: &str) -> Refusal {
        Refusal::Unacceptable(WireError::raised(code, why, self.ctx.run_id()))
    }
}

impl Library {
    /// The slugs of the features of `project` whose `jobs_now` holds one of `jobs`.
    pub fn features_held(&self, store: &Store, project: &str, jobs: &[&str]) -> Result<Vec<String>, Refusal> {
        let on = self.jobs_on_features(store, project)?;
        Ok(store
            .features_in(project)
            .map_err(|why| self.ctx.unwritten(why))?
            .into_iter()
            .filter(|feature| on.get(&feature.id).is_some_and(|held| held.iter().any(|one| jobs.contains(&one.session_id.as_str()))))
            .map(|feature| feature.slug)
            .collect())
    }
}

impl Library {
    /// The titles and ids of `kept`'s Jobs, and the repository the first of them works in.
    pub async fn jobs_named(&self, kept: &KeptSubProject) -> Result<(Vec<(String, String)>, String), Refusal> {
        let store = self.ctx.store().lock().await;
        let mut named = Vec::new();
        let mut manifest = None;
        for job in &kept.jobs {
            let session = store.session(job).map_err(|why| self.ctx.unwritten(why))?;
            manifest = manifest.or_else(|| session.as_ref().and_then(|one| one.manifest_id.clone()));
            named.push((session.and_then(|one| one.title).unwrap_or_else(|| job.clone()), job.clone()));
        }
        Ok((named, manifest.unwrap_or_default()))
    }
}

impl Library {
    /// `ungroup_sub_project`.
    pub async fn sub_project_ungrouped(&self, ungroup: UngroupSubProject) -> Result<(), Refusal> {
        let mut store = self.ctx.store().lock().await;
        match store.drop_sub_project(&ungroup.id).map_err(|why| self.ctx.unwritten(why))? {
            true => Ok(()),
            false => Err(Refusal::NotFound(WireError::raised(NO_SUCH_SUB_PROJECT, format!("no sub project is kept under {}", ungroup.id), self.ctx.run_id()))),
        }
    }
}

/// Whether `written` is a calendar date as `YYYY-MM-DD`.
pub fn is_a_date(written: &str) -> bool {
    let parts: Vec<&str> = written.split('-').collect();
    let [year, month, day] = parts[..] else {
        return false;
    };
    let digits = |part: &str, len: usize| part.len() == len && part.bytes().all(|byte| byte.is_ascii_digit());
    if !(digits(year, 4) && digits(month, 2) && digits(day, 2)) {
        return false;
    }
    let (year, month, day): (u32, u32, u32) = (year.parse().unwrap_or(0), month.parse().unwrap_or(0), day.parse().unwrap_or(0));
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let last = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=last).contains(&day)
}

impl Library {
    /// `set_sub_project_release`: the date kept, or cleared. Answers the sub project's project and whether it is folded away,
    /// which is the list the act answers with.
    pub async fn sub_project_released(&self, id: &str, set: SetSubProjectRelease) -> Result<(String, bool), Refusal> {
        if let Some(date) = set.release.as_deref().filter(|date| !is_a_date(date)) {
            return Err(self.sub_project_refused(NOT_A_DATE, &format!("`{date}` is not a date: write it as YYYY-MM-DD")));
        }
        let mut store = self.ctx.store().lock().await;
        let missing = || Refusal::NotFound(WireError::raised(NO_SUCH_SUB_PROJECT, format!("no sub project is kept under {id}"), self.ctx.run_id()));
        let kept = store.sub_project(id).map_err(|why| self.ctx.unwritten(why))?.ok_or_else(missing)?;
        match store.set_sub_project_release(id, set.release.as_deref()).map_err(|why| self.ctx.unwritten(why))? {
            true => Ok((kept.project, kept.ended_at.is_some())),
            false => Err(missing()),
        }
    }
}

impl Library {
    /// The Jobs are filed in `project`, every one: a sub project holds the Jobs of one project.
    pub fn filed_in(&self, store: &Store, project: &str, jobs: &[&str], held: &config::Projects) -> Result<(), Refusal> {
        for job in jobs {
            if !self.projects_of_job_in(store, job, held).iter().any(|one| one == project) {
                return Err(Refusal::IllegalMove(WireError::raised(
                    ACROSS_PROJECTS,
                    format!("job {job} is not filed in project {project}: a sub project holds the Jobs of one project"),
                    self.ctx.run_id(),
                )));
            }
        }
        Ok(())
    }
}
