//! A Job's acts on a project's ideas and pages, through a real Fleet that places the caller by its process: an idea added by
//! the Job holding the connection, a title he removed refused to every Job, one proposal per idea that moves nothing, and a
//! page write that stops at a sub project the Job does not lead. `docs/practices/protocol/projects.md`, *Ideas*.

use std::sync::Arc;

use api::{Caller, Projects};
use ipc::{AddIdea, IdeaProposal, IdeaStage, ManifestId, NewProjectNote, ProjectHolder, ProjectRow, ProposeIdeaStage, SessionId, WriteProjectPage};
use store::KeptSubProject;

use fleet_support::peer::Placing;
use fleet_support::projects::{code_of, new_task, row_ids};
use fleet_support::session_host::{eventually, rig_placing, Rig};

use crate::project_gate::{caller_on, job_in, project_holding};

/// A rig, a project `Alpha` holding its repository, and the plant a test places callers with.
async fn alpha() -> (Rig, Arc<Placing>, String) {
    let peers = Placing::nothing();
    let rig = rig_placing(Some(Arc::clone(&peers)));
    let project = project_holding(&rig, "Alpha", &[&rig.manifest.clone()]).await;
    (rig, peers, project)
}

/// A Job in `project` with its process up, and a caller placed on it at `port`.
async fn a_job(rig: &Rig, peers: &Placing, project: &str, title: &str, port: u16) -> (String, Caller) {
    let id = job_in(rig, &rig.manifest.clone(), Some(project), title).await;
    rig.send(&SessionId::carried(id.clone()), "begin").await;
    eventually(|| async { rig.stand_in.process_of(&id).is_some() }).await;
    let caller = caller_on(rig, peers, &id, port);
    (id, caller)
}

fn idea(project: Option<&str>, title: &str, words: Option<&str>) -> AddIdea {
    AddIdea { project: project.map(str::to_string), title: title.to_string(), words: words.map(str::to_string) }
}

/// What the idea titled `title` reads: its stage, who added it and what a Job proposed for it.
fn idea_titled(projects: &ipc::Projects, title: &str) -> Option<(String, String, IdeaStage, Option<ProjectHolder>, Option<IdeaProposal>)> {
    projects.projects.iter().flat_map(|project| project.rows.iter()).chain(projects.loose.iter()).find_map(|row| match row {
        ProjectRow::Task { id, title: found, notes, stage, added_by, proposed, .. } if found == title => {
            Some((id.clone(), notes.clone(), *stage, added_by.clone(), proposed.clone()))
        }
        _ => None,
    })
}

fn page(fields: &str) -> WriteProjectPage {
    ipc::decode("a page to write", fields.as_bytes()).expect("a body that reads")
}

const PROSE: &str = r#"{"document":{"title":"Page","kind":"notes","blocks":[{"id":"a","type":"prose","text":"Words."}]},"base":1}"#;

#[tokio::test]
async fn a_job_adds_an_idea_at_idea_held_by_no_one_and_added_by_it_in_the_project_it_is_in_or_the_one_it_names() {
    let (rig, peers, project) = alpha().await;
    let (job, caller) = a_job(&rig, &peers, &project, "Scout", 52_200).await;

    let added = rig.fleet.add_idea(Some(caller), idea(None, "  Rank takes  ", Some(" by votes "))).await.expect("added");
    let (_, notes, stage, by, proposed) = idea_titled(&added, "Rank takes").expect("kept, trimmed");
    assert_eq!((notes.as_str(), stage, proposed), ("by votes", IdeaStage::Idea, None));
    assert_eq!(by.map(|one| one.session_id), Some(job.clone()), "added by the Job, as the connection placed it");
    assert!(added.projects.iter().any(|one| one.id == project && one.rows.len() == 1), "in the project the Job is in");

    let named = rig.fleet.add_idea(Some(caller), idea(Some(&project), "Name the page", None)).await.expect("added");
    assert!(idea_titled(&named, "Name the page").is_some() && idea_titled(&named, "Rank takes").is_some());
}

#[tokio::test]
async fn a_call_nothing_places_is_refused_the_jobs_acts_and_a_blank_title_is_refused() {
    let (rig, peers, project) = alpha().await;
    let (_, caller) = a_job(&rig, &peers, &project, "Scout", 52_201).await;

    let unplaced = rig.fleet.add_idea(None, idea(None, "Rank takes", None)).await.expect_err("refused");
    assert_eq!(code_of(unplaced), (422, "fleet.idea_act_not_a_jobs".to_string()));
    let stranger: Caller = Caller::at("127.0.0.1:52999".parse().expect("an address"));
    let unknown = rig.fleet.add_idea(Some(stranger), idea(None, "Rank takes", None)).await.expect_err("refused");
    assert_eq!(code_of(unknown), (422, "fleet.idea_act_not_a_jobs".to_string()));
    let proposing = rig.fleet.propose_idea_stage(None, "a-row".to_string(), ProposeIdeaStage { stage: IdeaStage::Shaping }).await.expect_err("refused");
    assert_eq!(code_of(proposing), (422, "fleet.idea_act_not_a_jobs".to_string()));

    let blank = rig.fleet.add_idea(Some(caller), idea(None, "   ", None)).await.expect_err("refused");
    assert_eq!(code_of(blank), (422, "fleet.project_blank".to_string()));
    let seen = rig.fleet.list_projects().await.expect("read");
    assert!(seen.projects.iter().all(|one| one.rows.is_empty()), "nothing was kept");
}

#[tokio::test]
async fn a_title_he_removed_is_refused_to_every_job_however_it_is_spelled_and_one_he_adds_again_stays_refused() {
    let (rig, peers, project) = alpha().await;
    let (_, first) = a_job(&rig, &peers, &project, "Scout", 52_202).await;
    let (_, second) = a_job(&rig, &peers, &project, "Other", 52_203).await;

    let added = rig.fleet.add_idea(Some(first), idea(None, "Rank takes", None)).await.expect("added");
    let (row, ..) = idea_titled(&added, "Rank takes").expect("kept");
    rig.fleet.remove_project_row(row).await.expect("he removed it");

    let again = rig.fleet.add_idea(Some(first), idea(None, "Rank takes", None)).await.expect_err("refused");
    let said = again.error().message.clone();
    assert_eq!(code_of(again), (422, "fleet.idea_removed_by_him".to_string()));
    assert!(said.contains("he removed"), "it says he removed it: {said}");
    let other = rig.fleet.add_idea(Some(second), idea(None, "  rank   TAKES ", None)).await.expect_err("refused to another Job, spelled otherwise");
    assert_eq!(code_of(other), (422, "fleet.idea_removed_by_him".to_string()));

    let different = rig.fleet.add_idea(Some(second), idea(None, "Rank takers", None)).await.expect("another title is fine");
    assert!(idea_titled(&different, "Rank takers").is_some());

    rig.fleet.add_project_task(new_task(ManifestId::carried(rig.manifest.as_str()), Some(project.clone()), "Rank takes")).await.expect("he adds it himself");
    let still = rig.fleet.add_idea(Some(first), idea(None, "Rank takes", None)).await.expect_err("still refused");
    assert_eq!(code_of(still), (422, "fleet.idea_removed_by_him".to_string()), "re-adding it does not forget he removed it");
}

#[tokio::test]
async fn a_proposal_is_kept_one_to_an_idea_and_moves_nothing_until_he_confirms_it() {
    let (rig, peers, project) = alpha().await;
    let (job, caller) = a_job(&rig, &peers, &project, "Scout", 52_204).await;
    let added = rig.fleet.add_idea(Some(caller), idea(None, "Rank takes", None)).await.expect("added");
    let (row, ..) = idea_titled(&added, "Rank takes").expect("kept");

    rig.fleet.propose_idea_stage(Some(caller), row.clone(), ProposeIdeaStage { stage: IdeaStage::Shaping }).await.expect("proposed");
    let proposed = rig.fleet.propose_idea_stage(Some(caller), row.clone(), ProposeIdeaStage { stage: IdeaStage::Planned }).await.expect("proposed again");
    let (_, _, stage, _, proposal) = idea_titled(&proposed, "Rank takes").expect("kept");
    assert_eq!(stage, IdeaStage::Idea, "nothing moved");
    let proposal = proposal.expect("one proposal");
    assert_eq!((proposal.stage, proposal.by.session_id), (IdeaStage::Planned, job), "the later one replaced the earlier");
    assert!(rig.fleet.get_idea_moves(row.clone()).await.expect("read").moves.is_empty(), "and no move was made");

    let confirmed = rig.fleet.confirm_idea_proposal(row.clone()).await.expect("confirmed");
    let (_, _, stage, _, proposal) = idea_titled(&confirmed, "Rank takes").expect("kept");
    assert_eq!((stage, proposal), (IdeaStage::Planned, None), "his confirmation moves it and clears the proposal");

    let missing = rig.fleet.propose_idea_stage(Some(caller), "no-such-row".to_string(), ProposeIdeaStage { stage: IdeaStage::Done }).await.expect_err("refused");
    assert_eq!(missing.status(), 404);
}

#[tokio::test]
async fn a_job_writes_an_idea_page_and_a_note_and_a_sub_projects_only_where_it_leads_it_while_a_person_writes_any() {
    let (rig, peers, project) = alpha().await;
    let (job, caller) = a_job(&rig, &peers, &project, "Scout", 52_205).await;
    let (leader, led) = a_job(&rig, &peers, &project, "Leader", 52_206).await;
    let added = rig.fleet.add_idea(Some(caller), idea(None, "Rank takes", None)).await.expect("added");
    let (row, ..) = idea_titled(&added, "Rank takes").expect("kept");
    let note = rig.fleet.add_project_note(NewProjectNote { project: project.clone(), title: "Ordering".to_string() }).await.expect("a note");

    rig.fleet.write_project_page(Some(caller), project.clone(), row.clone(), page(PROSE)).await.expect("an idea's page");
    rig.fleet.write_project_page(Some(caller), project.clone(), note.id.clone(), page(PROSE)).await.expect("a note");

    {
        let mut store = rig.fleet.store().lock().await;
        let sub = KeptSubProject {
            id: "sub-one".to_string(),
            project: project.clone(),
            name: "Rank votes".to_string(),
            goal: "Votes rank takes".to_string(),
            jobs: vec![job.clone(), leader.clone()],
            features: Vec::new(),
            orchestrator: Some(leader.clone()),
            started_at: rig.fleet.now().as_str().to_string(),
            not_yet_at: None,
            ended_at: None,
            release: None,
        };
        store.put_sub_project(&sub).expect("kept");
    }
    let refused = rig.fleet.write_project_page(Some(caller), project.clone(), "sub-one".to_string(), page(PROSE)).await.expect_err("not its to write");
    assert_eq!(code_of(refused), (422, "fleet.sub_project_page_not_led".to_string()));
    rig.fleet.write_project_page(Some(led), project.clone(), "sub-one".to_string(), page(PROSE)).await.expect("the Job that leads it writes its page");
    rig.fleet.write_project_page(None, project.clone(), "sub-one".to_string(), page(r#"{"document":{"title":"Page","kind":"notes","blocks":[{"id":"a","type":"prose","text":"His."}]}}"#)).await.expect("a person writes any");
    assert_eq!(row_ids(&rig.fleet.list_projects().await.expect("read")).len(), 1);
}
