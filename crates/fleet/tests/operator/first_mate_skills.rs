//! A project's first mate is given the skills of its project's repositories at each start. **Claude Code reads a project's
//! skills from `.claude/skills/` in the folder it runs in**, and a first mate's folder is its own, so each member's skills
//! are linked there. `fleet::project_session::skills`.

use std::fs;
use std::path::{Path, PathBuf};

use fleet_support::session_host::rig_placing;

use crate::project_gate::{project_holding, session_of};

fn skill(root: &str, name: &str) {
    let dir = Path::new(root).join(".claude/skills").join(name);
    fs::create_dir_all(&dir).expect("made");
    fs::write(dir.join("SKILL.md"), format!("---\nname: {name}\ndescription: A skill.\n---\n")).expect("written");
}

fn names(skills: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(skills).expect("read").map(|one| one.expect("an entry").file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[tokio::test]
async fn a_first_mate_is_given_its_projects_skills_at_each_start() {
    let rig = rig_placing(None);
    skill(&rig.root, "asking-a-person");
    skill(&rig.root, "work-issue");
    fs::create_dir_all(Path::new(&rig.root).join(".claude/skills/no-skill-file")).expect("made");
    let project = project_holding(&rig, "Alpha", &[&rig.manifest]).await;
    session_of(&rig, &project).await;

    let skills: PathBuf = rig.fleet.operator_dir().join(&project).join(".claude/skills");
    assert_eq!(names(&skills), vec!["asking-a-person", "work-issue"], "a folder with no SKILL.md is no skill");
    let linked = fs::read_link(skills.join("asking-a-person")).expect("a link");
    assert_eq!(linked, Path::new(&rig.root).join(".claude/skills/asking-a-person"));
    assert!(skills.join("work-issue/SKILL.md").is_file(), "read through the link");

    // At the next start a skill the repository removed goes, a new one comes, and a folder that is no link stays.
    fs::create_dir_all(skills.join("its-own")).expect("made");
    fs::remove_dir_all(Path::new(&rig.root).join(".claude/skills/work-issue")).expect("removed");
    skill(&rig.root, "armada-voice");
    rig.fleet.first_mate_skills_kept(&project).await;
    assert_eq!(names(&skills), vec!["armada-voice", "asking-a-person", "its-own"]);
}
