//! A project's first mate writes in its own folder and nowhere else. **It holds no repository and no slot**, so the gate
//! that leases a Job's slot at its first write would send it to Setup's refusal; its own folder is let through instead.
//! `fleet::session_host::gate`.

use ipc::{GateAnswer, SessionGate};

use fleet_support::project_session::{live, project_started};
use fleet_support::session_host::rig_placing;

fn gate(session: &str, cwd: &str, tool: &str, input: &str) -> SessionGate {
    ipc::decode("a gate", format!(r#"{{"session_id":"{session}","cwd":"{cwd}","tool_name":"{tool}","tool_input":{input}}}"#).as_bytes()).expect("a gate")
}

fn write(path: &str) -> String {
    format!(r#"{{"file_path":"{path}","content":"x"}}"#)
}

fn shell(line: &str) -> String {
    format!(r#"{{"command":"{line}"}}"#)
}

#[tokio::test]
async fn a_first_mate_writes_under_its_own_folder_and_is_refused_everywhere_else() {
    let rig = rig_placing(None);
    let project = project_started(&rig, "Home").await;
    let id = live(&rig).await.expect("started");
    let folder = rig.fleet.operator_dir().join(&project).to_string_lossy().into_owned();
    let root = rig.root.clone();
    let fleet = &rig.fleet;

    for path in [format!("{folder}/.armada/documents/plan.html"), format!("{folder}/notes.md"), "scratch/one.txt".to_string()] {
        let answer = fleet.gated(gate(&id, &folder, "Write", &write(&path))).await;
        assert_eq!(answer, GateAnswer::pass(), "{path}");
    }
    for line in ["mkdir -p .armada/documents", "echo hi > notes.md", &format!("cp notes.md {folder}/copy.md")] {
        assert_eq!(fleet.gated(gate(&id, &folder, "Bash", &shell(line))).await, GateAnswer::pass(), "{line}");
    }
    let refused = |answer: GateAnswer| matches!(answer, GateAnswer::Hold { .. });
    let (harness, skills) = (adapters::project_skills::HARNESS_DIR, adapters::project_skills::SKILLS);
    let linked = format!("{folder}/{skills}/asking-a-person/SKILL.md");
    for path in [format!("{root}/src/lib.rs"), format!("{root}/.armada/documents/plan.html"), format!("{folder}/../other/x.md"), "/tmp/x.md".to_string(), linked, format!("{folder}/{harness}/settings.json")] {
        let answer = fleet.gated(gate(&id, &folder, "Write", &write(&path))).await;
        assert!(refused(answer.clone()), "{path}: {answer:?}");
    }
    let outside = [
        format!("echo hi > {root}/x.md"),
        "touch ../x".to_string(),
        "rm -rf ~/x".to_string(),
        "echo hi > $HOME/x".to_string(),
        "python3 -c 'import os; os.remove(1)'".to_string(),
        format!("cd {root} && touch x"),
        format!("cp {root}/README.md {folder}/readme.md"),
        format!("echo x > {skills}/work-issue/SKILL.md"),
        "rm -rf .cl*".to_string(),
    ];
    for line in outside {
        let answer = fleet.gated(gate(&id, &folder, "Bash", &shell(&line))).await;
        assert!(refused(answer.clone()), "{line}: {answer:?}");
    }
    let elsewhere = fleet.gated(gate(&id, &root, "Bash", &shell("touch x"))).await;
    assert!(refused(elsewhere), "a line standing outside its folder");
    let read = fleet.gated(gate(&id, &root, "Bash", &shell("ls"))).await;
    assert_eq!(read, GateAnswer::pass(), "a read is let through wherever it stands");
}
