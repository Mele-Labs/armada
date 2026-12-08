//! A project's skills, linked into a folder an agent runs in that is no checkout. **Claude Code reads a project's
//! skills from `.claude/skills/` in the folder it runs in**, a symlinked skill as well as a copied one (Claude Code
//! 2.1.325, read off the `skills` of its `init` line, 3 Dec 2026), so a skill linked there is offered by the Skill tool.

use std::path::Path;

/// The CLI's own folder in a working folder: its settings and its skills.
pub const HARNESS_DIR: &str = ".claude";

/// Where a working folder keeps its skills, one folder each holding a `SKILL.md`.
pub const SKILLS: &str = ".claude/skills";

/// Link each skill under `<root>/.claude/skills/` of every root in `roots` into `<folder>/.claude/skills/`, the first
/// root's where two name one skill. **Every link made before is dropped first**, so a skill a repository removed goes,
/// and a folder there that is no link is kept and wins. Answers the skills linked, by name.
pub fn linked_into(folder: &Path, roots: &[String]) -> std::io::Result<Vec<String>> {
    let skills = folder.join(SKILLS);
    std::fs::create_dir_all(&skills)?;
    for entry in std::fs::read_dir(&skills)? {
        let entry = entry?;
        if entry.file_type()?.is_symlink() {
            std::fs::remove_file(entry.path())?;
        }
    }
    let mut linked = Vec::new();
    for root in roots {
        let Ok(found) = std::fs::read_dir(Path::new(root).join(SKILLS)) else { continue };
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
