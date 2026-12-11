//! The holds on a project: a rule, kept in Fleet's store, that every Job of the project follows until he lifts it, such as
//! "no local builds, CI only". **A hold reaches a Job by mechanism, as the owner's Settings note does** (`crate::ways`): it is
//! in each start note of a Job in the project and in every helper's brief, and the project's running Jobs are told once
//! when one is set or lifted. A Job is never left to read a list.
//!
//! The first mate sets and lifts them on his word, and only on its own project (`gate`).

use std::sync::Arc;

use api::Refusal;
use ipc::{HoldSetBy, ProjectHold, ProjectHolds, SetHold, WireError};
use store::KeptProjectHold;

use crate::daemon::Fleet;

/// The refusal for a hold that would not keep.
pub const HOLD_REFUSED: &str = "fleet.hold_refused";

/// The refusal for a hold the project does not keep.
pub const NO_SUCH_HOLD: &str = "fleet.no_such_hold";

/// What the store keeps for a hold the first mate set, and for one he did.
const SET_BY_FIRST_MATE: &str = "first_mate";
const SET_BY_YOU: &str = "you";

fn hold_of(kept: KeptProjectHold) -> ProjectHold {
    let set_by = if kept.set_by == SET_BY_FIRST_MATE { HoldSetBy::FirstMate } else { HoldSetBy::You };
    ProjectHold { id: kept.id, project: kept.project, rule: kept.rule, set_at: kept.set_at, set_by }
}

/// The holds as a Job or a helper is told them: a heading, then a line each. None where there are none.
fn note_of(holds: &[KeptProjectHold]) -> Option<String> {
    if holds.is_empty() {
        return None;
    }
    let lines: Vec<String> = holds.iter().map(|hold| format!("- {}", hold.rule.trim())).collect();
    Some(format!("Holds on this project, set by the owner. Follow each until he lifts it:\n{}", lines.join("\n")))
}

impl Fleet {
    /// `list_holds`.
    pub async fn holds_listed(&self, project: String) -> Result<ProjectHolds, Refusal> {
        let project = self.operator_project_known(&project).await?;
        self.holds_of(&project).await
    }

    /// `set_hold`: the rule kept, by the first mate where it asks and by him otherwise. [`Self::hold_news_told`] tells the Jobs.
    pub async fn hold_set(&self, project: String, set: SetHold) -> Result<ProjectHold, Refusal> {
        let project = self.operator_project_known(&project).await?;
        let rule = set.rule.trim().to_string();
        if rule.is_empty() {
            return Err(Refusal::Unacceptable(WireError::raised(HOLD_REFUSED, "nothing was kept: a hold has a blank rule", self.run_id())));
        }
        let set_by = if self.first_mate_asking().is_some() { SET_BY_FIRST_MATE } else { SET_BY_YOU };
        let kept = KeptProjectHold {
            id: self.mint().ulid().as_str().to_lowercase(),
            project,
            rule,
            set_at: self.now().as_str().to_string(),
            set_by: set_by.to_string(),
        };
        self.store().lock().await.keep_project_hold(&kept).map_err(|why| self.ledger_fault(why))?;
        Ok(hold_of(kept))
    }

    /// `lift_hold`: the hold dropped, and the holds the project keeps now.
    pub async fn hold_lifted(&self, project: String, hold: String) -> Result<ProjectHolds, Refusal> {
        let project = self.operator_project_known(&project).await?;
        let dropped = self.store().lock().await.drop_project_hold(&project, &hold).map_err(|why| self.ledger_fault(why))?;
        if !dropped {
            return Err(Refusal::NotFound(WireError::raised(NO_SUCH_HOLD, format!("project {project} keeps no hold {hold}"), self.run_id())));
        }
        self.holds_of(&project).await
    }

    async fn holds_of(&self, project: &str) -> Result<ProjectHolds, Refusal> {
        let kept = self.store().lock().await.project_holds(project).map_err(|why| self.ledger_fault(why))?;
        Ok(ProjectHolds { holds: kept.into_iter().map(hold_of).collect() })
    }

    /// The note of `project`'s holds, for a Job's start note and a helper's brief. None where it has none, or none read.
    pub(crate) async fn holds_note(&self, project: &str) -> Option<String> {
        let kept = self.store().lock().await.project_holds(project).ok()?;
        note_of(&kept)
    }

    /// Tell each Job of `project` with a running process that `rule` is held now, or no longer, as Fleet's word. **Once**, and
    /// only a Job running: one that is not reads the holds as it starts. The project's own session is not a Job, and is
    /// not told.
    pub async fn hold_news_told(self: &Arc<Self>, project: &str, rule: &str, held: bool) {
        let said = match held {
            true => format!("He set a hold on this project: {}. Follow it until he lifts it.", rule.trim()),
            false => format!("He lifted a hold on this project: {}. It no longer holds.", rule.trim()),
        };
        let live = self.store().lock().await.live_session_ids().unwrap_or_default();
        for id in live {
            let (running, operator) = {
                let host = self.hosts().of(&id);
                let state = host.state();
                (state.process.is_some(), state.operator)
            };
            if !running || operator || self.project_of_job(&id).await.as_deref() != Some(project) {
                continue;
            }
            let _ = self.told_informing_by_fleet(&id, &said, ipc::Notice::Taught).await;
        }
    }
}
