//! The claim, written before the code: **the Design place reads a project's components off
//! `.armada/catalogue/components.toml` on main, with the merged pull requests that changed each; a Job proposes one with
//! `propose_component` and it waits on him as `Approve the <name> component?`, a second proposal of the name replacing
//! the first, its row opening the component's page in the Design place, an act an agent cannot raise; his Approve or his
//! words asking for changes reach the Job as his message; and an approved proposal is dropped once main's file holds its
//! name.** `crates/ipc/operations/propose_component.toml`, `answer_component.toml`,
//! `get_design_library.toml`.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use api::{HostedSessions, Projects, Refusal, Sessions};
use ipc::{
    AnswerComponent, ComponentEntry, ComponentFile, ComponentKind, ComponentStanding, ComponentState, ComponentVerdict, NewProject, ProjectMember,
    NeedsYouAct, ProposeComponent, SessionId, SessionRow, SessionVoice, SetWaitingFor, WaitingAct, WaitingActKind, WaitingInput, WaitingSource,
};

use fleet::session_host::design_library::{merges_touching, Merged};
use fleet::session_host::needs_you::needs_you_of;
use fleet::session_host::styling::catalogue::library::entries_in;
use fleet::test_support::tmp::TempDir;
use fleet_support::session_host::{rig_placing, Rig};

const LIBRARY: &str = r#"
[[component]]
name = "Chip"
kind = "part"
tokens = ["step-advanced", "text-2xs"]
used_in = ["reviews"]

[[component.files]]
path = "src/chip.rs"
holds = "The pill"

[[component.states]]
label = "Merged"
specimen = "chip:merged"

[[component]]
name = "Table"
kind = "block"
"#;

fn rank(tokens: &[&str]) -> ComponentEntry {
    ComponentEntry {
        name: "Rank".into(),
        kind: ComponentKind::Block,
        files: vec![ComponentFile { path: "src/rank.rs".into(), holds: "Its rows".into() }],
        tokens: tokens.iter().map(|one| one.to_string()).collect(),
        used_in: vec!["block-documents".into()],
        states: vec![ComponentState { label: "At rest".into(), specimen: "page:Rank".into() }],
    }
}

fn proposed(by: &SessionId, entry: ComponentEntry) -> ProposeComponent {
    ProposeComponent { component: entry, session_id: Some(by.clone()) }
}

fn library_file(rig: &Rig, text: &str) {
    let file = Path::new(&rig.root).join(ipc::COMPONENTS_FILE);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

/// A project of the rig's repository, and a Job of it whose process is up.
async fn a_job_in_a_project(rig: &Rig) -> (String, SessionId) {
    let members = Some(vec![ProjectMember { manifest_id: rig.manifest.clone(), folder: None }]);
    let new = NewProject { name: "Shop".to_string(), members, place: None, values: None };
    let project = rig.fleet.add_project(new).await.expect("added").projects.last().expect("the project").id.clone();
    let id = rig.start_for(Some(&project), false).await;
    (project, id)
}

async fn record(rig: &Rig, id: &SessionId) -> ipc::SessionRecord {
    Arc::clone(&rig.fleet).get_session(id.clone()).await.expect("read").session
}

fn sent(rows: &[SessionRow]) -> Vec<String> {
    rows.iter()
        .filter_map(|row| match row {
            SessionRow::Message { from: SessionVoice::You, text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_library_file_reads_each_component_with_its_files_and_states() {
    let entries = entries_in(LIBRARY).expect("reads");
    let names: Vec<_> = entries.iter().map(|one| (one.name.as_str(), one.kind)).collect();
    assert_eq!(names, [("Chip", ComponentKind::Part), ("Table", ComponentKind::Block)]);
    assert_eq!(entries[0].files, [ComponentFile { path: "src/chip.rs".into(), holds: "The pill".into() }]);
    assert_eq!(entries[0].states, [ComponentState { label: "Merged".into(), specimen: "chip:merged".into() }]);
    assert!(entries[1].files.is_empty() && entries[1].states.is_empty(), "the lists may be left out");
    assert!(entries_in("").expect("an empty file reads").is_empty());
    assert!(entries_in("[[component]]\nkind = \"part\"\n").is_err(), "a component with no name does not read");
}

#[tokio::test]
async fn a_proposal_waits_on_him_and_a_second_of_its_name_replaces_it() {
    let rig = rig_placing(None);
    let (project, id) = a_job_in_a_project(&rig).await;
    library_file(&rig, LIBRARY);

    let record = rig.fleet.propose_component(None, proposed(&id, rank(&["accent"]))).await.expect("proposed");
    let waits: Vec<_> = record.waiting_for.iter().filter(|one| one.source == WaitingSource::Component).map(|one| (one.id.as_str(), one.text.as_str())).collect();
    let item = format!("component:{project}/Rank");
    assert_eq!(waits, [(item.as_str(), "Approve the Rank component?")]);

    rig.fleet.propose_component(None, proposed(&id, rank(&["accent", "space-2"]))).await.expect("proposed again");
    let library = rig.fleet.get_design_library(project.clone()).await.expect("read");
    let names: Vec<_> = library.components.iter().map(|one| one.component.name.as_str()).collect();
    assert_eq!(names, ["Chip", "Table", "Rank"], "the file's, then the proposed");
    let proposal = &library.components[2];
    assert_eq!(proposal.component.tokens, ["accent", "space-2"], "the second replaced the first");
    assert!(
        matches!(&proposal.standing, ComponentStanding::Proposed { by_job_id, changes_asked: false, .. } if by_job_id == &id),
        "{:?}",
        proposal.standing
    );
    assert_eq!(library.components[0].standing, ComponentStanding::Library);

    // One name waits on one Job, and a name the library holds is changed in the file.
    let other = rig.start_for(Some(&project), false).await;
    let Err(Refusal::IllegalMove(refused)) = rig.fleet.propose_component(None, proposed(&other, rank(&[]))).await else { panic!("refused") };
    assert_eq!(refused.code, "fleet.component_proposed_elsewhere");
    let chip = ComponentEntry { name: "Chip".into(), ..ComponentEntry::default() };
    let Err(Refusal::IllegalMove(refused)) = rig.fleet.propose_component(None, proposed(&id, chip)).await else { panic!("refused") };
    assert_eq!(refused.code, "fleet.component_in_library");
}

#[tokio::test]
async fn a_proposals_row_opens_the_component_in_the_design_place_and_an_agent_cannot_raise_that_act() {
    let rig = rig_placing(None);
    let (project, id) = a_job_in_a_project(&rig).await;
    library_file(&rig, LIBRARY);

    let record = rig.fleet.propose_component(None, proposed(&id, rank(&["accent"]))).await.expect("proposed");
    let item = record.waiting_for.iter().find(|one| one.source == WaitingSource::Component).expect("the proposal waits on him");
    assert_eq!(item.act, Some(WaitingAct { kind: WaitingActKind::Component, target: format!("{project}/Rank"), on: None }));
    let rows: Vec<_> = needs_you_of(id.as_str(), &record.waiting_for).sections.into_iter().flat_map(|section| section.rows).filter(|row| row.id == item.id).collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].act, NeedsYouAct::OpenComponent { project: project.clone(), name: "Rank".into() }, "the press opens the component, not the Job");

    let raised = WaitingInput {
        approves: false,
        id: "chip".into(),
        text: "Approve the Chip component?".into(),
        act: Some(WaitingAct { kind: WaitingActKind::Component, target: format!("{project}/Chip"), on: None }),
        options: Vec::new(),
        steps: Vec::new(),
        artifact: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
    };
    let refused = rig.fleet.set_waiting(None, SetWaitingFor { items: vec![raised], session_id: Some(id.clone()) }).await.expect_err("Fleet's own act");
    assert!(format!("{refused:?}").contains("fleet.session_waiting_fleet_act"), "{refused:?}");
}

#[tokio::test]
async fn his_approval_tells_the_job_and_the_proposal_drops_once_main_holds_the_name() {
    let rig = rig_placing(None);
    let (project, id) = a_job_in_a_project(&rig).await;
    library_file(&rig, LIBRARY);
    rig.fleet.propose_component(None, proposed(&id, rank(&["accent"]))).await.expect("proposed");

    let approve = AnswerComponent { project: project.clone(), name: "Rank".into(), verdict: ComponentVerdict::Approve };
    Arc::clone(&rig.fleet).answer_component(approve.clone()).await.expect("approved");
    let told = sent(&rig.rows(&id).await).pop().expect("told");
    assert!(told.starts_with("Approved component: Rank"), "{told}");
    assert!(told.contains(ipc::COMPONENTS_FILE), "{told}");
    let record = record(&rig, &id).await;
    assert!(record.waiting_for.iter().all(|one| one.source != WaitingSource::Component), "{:?}", record.waiting_for);

    let library = rig.fleet.get_design_library(project.clone()).await.expect("read");
    assert_eq!(library.components.last().map(|one| (one.component.name.as_str(), &one.standing)), Some(("Rank", &ComponentStanding::Library)));
    let Err(Refusal::Unacceptable(refused)) = Arc::clone(&rig.fleet).answer_component(approve).await else { panic!("answered once") };
    assert_eq!(refused.code, "fleet.component_not_proposed");

    library_file(&rig, &format!("{LIBRARY}\n[[component]]\nname = \"Rank\"\nkind = \"block\"\n"));
    let library = rig.fleet.get_design_library(project.clone()).await.expect("read");
    assert_eq!(library.components.iter().filter(|one| one.component.name == "Rank").count(), 1, "the file's, and the proposal dropped");
    assert!(rig.fleet.store().lock().await.component_proposals_of(&project).expect("read").is_empty());
}

#[tokio::test]
async fn his_words_asking_for_changes_reach_the_job_and_a_new_proposal_asks_again() {
    let rig = rig_placing(None);
    let (project, id) = a_job_in_a_project(&rig).await;
    rig.fleet.propose_component(None, proposed(&id, rank(&["accent"]))).await.expect("proposed");

    let empty = AnswerComponent { project: project.clone(), name: "Rank".into(), verdict: ComponentVerdict::Changes { words: " ".into() } };
    let Err(Refusal::Unacceptable(refused)) = Arc::clone(&rig.fleet).answer_component(empty).await else { panic!("refused") };
    assert_eq!(refused.code, "fleet.component_answer_empty");

    let words = AnswerComponent { project: project.clone(), name: "Rank".into(), verdict: ComponentVerdict::Changes { words: "Use the state hue".into() } };
    Arc::clone(&rig.fleet).answer_component(words).await.expect("sent");
    let told = sent(&rig.rows(&id).await).pop().expect("told");
    assert!(told.starts_with("Changes asked on component: Rank") && told.contains("Use the state hue"), "{told}");
    let library = rig.fleet.get_design_library(project.clone()).await.expect("read");
    assert!(matches!(library.components[0].standing, ComponentStanding::Proposed { changes_asked: true, .. }), "{:?}", library.components[0].standing);
    assert!(record(&rig, &id).await.waiting_for.iter().all(|one| one.source != WaitingSource::Component));

    let record = rig.fleet.propose_component(None, proposed(&id, rank(&["status-running"]))).await.expect("proposed again");
    assert!(record.waiting_for.iter().any(|one| one.source == WaitingSource::Component), "{:?}", record.waiting_for);
}

fn git(root: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// A branch changing `file`, merged into main as the forge merges pull request `number`.
fn merged_pull(root: &Path, number: u64, branch: &str, file: &str, title: &str) {
    git(root, &["checkout", "-q", "-b", branch]);
    std::fs::write(root.join(file), format!("{branch}\n")).unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "A change"]);
    git(root, &["checkout", "-q", "main"]);
    git(root, &["merge", "-q", "--no-ff", branch, "-m", &format!("Merge pull request #{number} from owner/{branch}"), "-m", title]);
}

#[test]
fn the_changes_are_the_newest_merged_pull_requests_touching_its_files() {
    let dir = TempDir::new();
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main"]);
    std::fs::write(root.join("chip.rs"), "first\n").unwrap();
    std::fs::write(root.join("table.rs"), "first\n").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "First"]);
    merged_pull(root, 11, "round-chip", "chip.rs", "Round the chip");
    merged_pull(root, 12, "wide-table", "table.rs", "Widen the table");
    merged_pull(root, 13, "tint-chip", "chip.rs", "Tint the chip");
    // A merge the forge did not make is left out.
    git(root, &["checkout", "-q", "-b", "local"]);
    std::fs::write(root.join("chip.rs"), "local\n").unwrap();
    git(root, &["commit", "-q", "-am", "Local"]);
    git(root, &["checkout", "-q", "main"]);
    git(root, &["merge", "-q", "--no-ff", "local", "-m", "Merge branch 'local'"]);

    let merges = merges_touching(root, &["chip.rs".to_string()], 5);
    let read: Vec<_> = merges.iter().map(|one| (one.number, one.branch.as_str(), one.title.as_str())).collect();
    assert_eq!(read, [(13, "tint-chip", "Tint the chip"), (11, "round-chip", "Round the chip")]);
    assert!(merges.iter().all(|one: &Merged| one.at.ends_with(".000Z") && one.at.len() == 24), "{merges:?}");
    assert_eq!(merges_touching(root, &["chip.rs".to_string()], 1).len(), 1);
    assert!(merges_touching(root, &[], 5).is_empty());
}
