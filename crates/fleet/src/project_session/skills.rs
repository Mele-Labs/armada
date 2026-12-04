//! The skills of a project's repositories, made its first mate's at each start. **Claude Code reads a project's skills
//! from `.claude/skills/` in the folder it runs in**, and a first mate runs in a folder of its own, not in a checkout, so
//! each member's skills are linked there: how to ask him, how to brief a Job, how to run a milestone.

use std::path::Path;

use crate::daemon::Fleet;

/// Link each skill under `<root>/.claude/skills/` of every root in `roots` into `<folder>/.claude/skills/`, the first
/// root's where two name one skill. **Every link made before is dropped first**, so a skill a repository removed goes,
/// and a folder there that is no link is kept and wins. Answers the skills linked, by name.
pub fn skills_linked(folder: &Path, roots: &[String]) -> std::io::Result<Vec<String>> {
    let skills = folder.join(".claude").join("skills");
    std::fs::create_dir_all(&skills)?;
    for entry in std::fs::read_dir(&skills)? {
        let entry = entry?;
        if entry.file_type()?.is_symlink() {
            std::fs::remove_file(entry.path())?;
        }
    }
    let mut linked = Vec::new();
    for root in roots {
        let Ok(found) = std::fs::read_dir(Path::new(root).join(".claude").join("skills")) else { continue };
        let mut found: Vec<_> = found.filter_map(Result::ok).filter(|one| one.path().join("SKILL.md").is_file()).collect();
        found.sort_by_key(|one| one.file_name());
        for skill in found {
            let at = skills.join(skill.file_name());
            if at.symlink_metadata().is_ok() {
                continue;
            }
            std::os::unix::fs::symlink(skill.path(), &at)?;
            linked.push(skill.file_name().to_string_lossy().into_owned());
        }
    }
    Ok(linked)
}

impl Fleet {
    /// `project`'s first mate's folder given the skills of the repositories it holds, as [`skills_linked`] does. Read at
    /// each start of its process. One that will not link is warned, and the first mate starts without it.
    pub async fn first_mate_skills_kept(&self, project: &str) {
        if project.is_empty() {
            return;
        }
        let Ok(held) = self.project_held(project).await else { return };
        let roots = self.project_roots(&held);
        if let Err(why) = skills_linked(&self.operator_dir().join(project), &roots) {
            self.warned("a first mate's skills were not linked", format!("{project}: {why}"));
        }
    }
}
