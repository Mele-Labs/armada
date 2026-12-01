//! `send_session_note` over a real repository holding the Usage page: the candidates are found by
//! `git grep` in the Session's checkout, the turn carries them with the state and the crop, and the
//! thread keeps only the person's words. The ranking itself is `acceptance::pinned_note`'s.
//! `send_session_notes` sends a walk's notes as one turn, numbered, each with its own lines.

use std::path::Path;
use std::sync::Arc;

use api::{HostedSessions, Refusal};
use ipc::{
    NoteCrop, NoteElement, NotePlace, NoteState, NoteTake, NoteWalk, SendSessionNote, SendSessionNotes, SessionId,
    SessionNote, SessionRow,
};

use crate::session_host::{eventually, rig_fitted, Rig};

pub const PATH: &str = "packages/components/src/compositions/UsagePage/UsagePage.tsx";
pub const USAGE_PAGE: &str = include_str!("../../../acceptance/tests/bench/pinned_note/UsagePage.tsx.txt");
pub const SAID: &str = "this row should say which commands";

pub fn git(repo: &Path, args: &[&str]) {
    let run = std::process::Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .output()
        .expect("git on PATH");
    assert!(run.status.success(), "git {args:?}: {run:?}");
}

/// The rig's root as a repository holding the page, and a test that says the row's words whole on
/// an `<li>`, which is set aside while the page's own file matches.
pub fn a_repository(rig: &Rig) {
    let root = Path::new(&rig.root);
    git(root, &["-c", "init.defaultBranch=main", "init", "--quiet"]);
    let page = root.join(PATH);
    std::fs::create_dir_all(page.parent().unwrap()).unwrap();
    std::fs::write(&page, USAGE_PAGE).unwrap();
    std::fs::create_dir_all(root.join("tests")).unwrap();
    std::fs::write(
        root.join("tests/usage.tsx"),
        "function ShareRows() {\n  return <li aria-label=\"Other commands\">of the burn</li>;\n}\n",
    )
    .unwrap();
    git(root, &["add", PATH, "tests/usage.tsx"]);
    git(root, &["commit", "--quiet", "-m", "the page"]);
}

pub fn note(id: &SessionId, label: &str, stamp: Option<&str>) -> SendSessionNote {
    SendSessionNote { session_id: id.clone(), note: SessionNote {
        said: format!("  {SAID}  "),
        address: "http://127.0.0.1:1/?walk=burnBySessionModelTool".to_string(),
        note_id: Some("n-1".to_string()),
        place: NotePlace {
            component: Some("ShareRows".to_string()),
            owners: vec!["UsagePage".to_string(), "Boundary".to_string(), "TheShell".to_string()],
            selector: "li".to_string(),
            element: NoteElement { tag: "li".to_string(), text: label.to_string(), label: Some(label.to_string()) },
            nearby: vec!["Burn by Bash command".to_string()],
            stamp: stamp.map(str::to_string),
            location: "/?walk=burnBySessionModelTool".to_string(),
            screen: None,
            layer: None,
        },
        state: NoteState {
            selected: vec![r#"tab "Bash""#.to_string(), r#"button "JobsFilterlGo to Jobsl""#.to_string()],
            walk: Some(NoteWalk { name: "burnBySessionModelTool".to_string(), step: 6, of: 9 }),
            take: Some(NoteTake { letter: "B".to_string(), name: "Needs you first".to_string() }),
            scenario: Some("usage".to_string()),
        },
        crop: Some(NoteCrop { media_type: "image/png".to_string(), data: "aGVsbG8=".to_string() }),
        job: Vec::new(),
    } }
}

pub async fn turn_of(rig: &Rig) -> String {
    eventually(|| async { rig.stand_in.starts().len() == 1 && !rig.stand_in.process(0).sent.lock().unwrap().is_empty() }).await;
    rig.stand_in.process(0).sent.lock().unwrap()[0].clone()
}

/// A note of a walk: its words, the label it pointed at, its page and its crop's bytes.
pub fn walk_note(id: &SessionId, said: &str, label: &str, address: &str, crop: &str) -> SessionNote {
    let mut one = note(id, label, None).note;
    one.said = said.to_string();
    one.address = address.to_string();
    one.note_id = Some(format!("n-{crop}"));
    one.crop = Some(NoteCrop { media_type: "image/png".to_string(), data: crop.to_string() });
    one
}
