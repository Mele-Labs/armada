//! The skills of a project's repositories, made its first mate's at each start. **The agent reads a project's skills
//! from the folder it runs in**, and a first mate runs in a folder of its own, not in a checkout, so each member's
//! skills are linked there: how to ask him, how to brief a Job, how to run a milestone. `adapters::project_skills`.

use crate::daemon::Fleet;

impl Fleet {
    /// `project`'s first mate's folder given the skills of the repositories it holds, as
    /// `adapters::project_skills::linked_into` does. Read at each start of its process. One that will not link is
    /// warned, and the first mate starts without it.
    pub async fn first_mate_skills_kept(&self, project: &str) {
        if project.is_empty() {
            return;
        }
        let Ok(held) = self.project_held(project).await else { return };
        let roots = self.project_roots(&held);
        if let Err(why) = adapters::project_skills::linked_into(&self.operator_dir().join(project), &roots) {
            self.warned("a first mate's skills were not linked", format!("{project}: {why}"));
        }
    }
}
