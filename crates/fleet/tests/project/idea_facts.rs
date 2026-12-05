//! What Fleet sees that moves an idea, through a real Fleet and its store: a Job holding it, finishing, a merge, a quiz, a
//! plan, a pull request opened, a merge in his build and a signed-off round. Each fact moves an idea forward and records
//! itself as the move's reason; none moves one back, and a fact he took back does not move it again.
//! `docs/practices/protocol/projects.md`, *Ideas*.

use std::process::Command;

use api::{HostedSessions, Projects};
use ipc::{
    CaseOwner, CaseResult, CaseRun, IdeaLink, IdeaStage, Instant, LinkIdea, LinkTaskPull, ManifestId, MoveBy, MoveIdea, ProjectRow,
    RoundCase, SessionId, StageFact, UatRound, UndoIdeaMove,
};
use store::{AttachmentState, Holder};

use crate::project_holds::{a_project, row_ref, start};
use fleet_support::pull_notices::{a_rig, Rig};

/// An idea's stage, its newest move's reason and what it folded into.
fn idea(projects: &ipc::Projects, row: &str) -> (IdeaStage, Option<StageFact>, Vec<String>) {
    for found in projects.projects.iter().flat_map(|project| project.rows.iter()).chain(projects.loose.iter()) {
        if let ProjectRow::Task { id, stage, last_move, folded_into, .. } = found {
            if id == row {
                let fact = last_move.as_ref().and_then(|one| match &one.by {
                    MoveBy::Fleet { fact } => Some(fact.clone()),
                    _ => None,
                });
                return (*stage, fact, folded_into.clone());
            }
        }
    }
    panic!("no task {row}");
}

async fn stage(rig: &Rig, row: &str) -> (IdeaStage, Option<StageFact>, Vec<String>) {
    idea(&rig.fleet.list_projects().await.expect("listed"), row)
}

fn job_link(job: &str) -> LinkIdea {
    LinkIdea { link: IdeaLink::Job { session_id: SessionId::carried(job), title: None } }
}

fn manifest(rig: &Rig) -> ManifestId {
    ManifestId::carried(rig.manifest())
}

#[tokio::test]
async fn a_job_holding_an_idea_finishing_and_a_merge_each_move_it_and_say_why() {
    let rig = a_rig();
    let (_, rows) = a_project(&rig, &["Sign the build", "Ship it", "Seal it"]).await;
    let sign = rows[0].clone();
    let ship = rows[1].clone();
    let seal = rows[2].clone();

    let job = rig.fleet.start_session(start(&rig, "Sign", vec![row_ref(&sign)])).await.expect("started").id;
    let (held, fact, _) = stage(&rig, &sign).await;
    assert_eq!((held, fact), (IdeaStage::Building, Some(StageFact::JobStarted { session_id: job.clone() })), "held from the start");

    rig.fleet.project_tasks_asked(job.as_str()).await;
    let (asked, fact, _) = stage(&rig, &sign).await;
    assert_eq!((asked, fact), (IdeaStage::Landed, Some(StageFact::JobFinished { session_id: job.clone() })), "asked when the Job finishes");

    rig.fleet.link_task_pull(ship.clone(), LinkTaskPull { number: 5 }).await.expect("linked");
    assert!(rig.fleet.tasks_asked_by_linked_pull(&rig.manifest(), 5, "Ship it").await);
    let (landed, fact, _) = stage(&rig, &ship).await;
    assert_eq!((landed, fact), (IdeaStage::Landed, Some(StageFact::Merged { number: 5, manifest_id: manifest(&rig) })), "a linked pull merging");

    let other = rig.fleet.start_session(start(&rig, "Seal", vec![row_ref(&seal)])).await.expect("started").id;
    rig.holds(Holder::session(other.as_str()), "pr", "7", AttachmentState::Standing).await;
    let served = rig.fleet.repositories().served().remove(0);
    rig.fleet.tasks_asked_by_merge(&served, 7).await;
    let (landed, fact, _) = stage(&rig, &seal).await;
    assert_eq!((landed, fact), (IdeaStage::Landed, Some(StageFact::Merged { number: 7, manifest_id: manifest(&rig) })), "a Job's pull merging");
}

#[tokio::test]
async fn a_quiz_a_plan_and_an_open_pull_move_an_idea_forward_one_fact_at_a_time_and_never_back() {
    let rig = a_rig();
    let (_, rows) = a_project(&rig, &["Shape it", "Leave it"]).await;
    let (shape, leave) = (rows[0].clone(), rows[1].clone());
    rig.fleet.link_idea(shape.clone(), job_link("j1")).await.expect("linked");

    rig.fleet.ideas_shaped_by_quiz("j1").await;
    assert_eq!(stage(&rig, &shape).await.0, IdeaStage::Shaping);
    assert_eq!(stage(&rig, &shape).await.1, Some(StageFact::Quiz { session_id: SessionId::carried("j1") }));
    assert_eq!(stage(&rig, &leave).await.0, IdeaStage::Idea, "an idea no Job is about stays");

    rig.fleet.ideas_planned_by_plan("j1").await;
    assert_eq!(stage(&rig, &shape).await, (IdeaStage::Planned, Some(StageFact::PlanApproved { session_id: SessionId::carried("j1") }), Vec::new()));

    rig.fleet.ideas_shaped_by_quiz("j1").await;
    assert_eq!(stage(&rig, &shape).await.0, IdeaStage::Planned, "a quiz after the plan moves nothing back");

    rig.fleet.ideas_built_by_pull(&["j1".to_string()], &manifest(&rig), 4).await;
    assert_eq!(stage(&rig, &shape).await, (IdeaStage::Building, Some(StageFact::PullOpened { number: 4, manifest_id: manifest(&rig) }), Vec::new()));
    rig.fleet.ideas_planned_by_plan("j1").await;
    assert_eq!(stage(&rig, &shape).await.0, IdeaStage::Building, "nor does a plan approved late");
}

#[tokio::test]
async fn a_pull_a_person_linked_moves_its_idea_to_building_when_it_opens() {
    let rig = a_rig();
    let (_, rows) = a_project(&rig, &["Ship it"]).await;
    rig.fleet.link_task_pull(rows[0].clone(), LinkTaskPull { number: 12 }).await.expect("linked");

    rig.fleet.ideas_built_by_pull(&[], &manifest(&rig), 12).await;

    assert_eq!(stage(&rig, &rows[0]).await.0, IdeaStage::Building);
}

#[tokio::test]
async fn a_move_of_fleets_he_undoes_holds_the_idea_against_that_fact_and_not_the_next() {
    let rig = a_rig();
    let (_, rows) = a_project(&rig, &["Shape it"]).await;
    let row = rows[0].clone();
    rig.fleet.link_idea(row.clone(), job_link("j2")).await.expect("linked");
    rig.fleet.ideas_shaped_by_quiz("j2").await;
    let record = rig.fleet.get_idea_moves(row.clone()).await.expect("moves").moves;
    assert_eq!(record.len(), 1);

    rig.fleet.undo_idea_move(row.clone(), UndoIdeaMove { move_id: record[0].id.clone() }).await.expect("undone");
    assert_eq!(stage(&rig, &row).await.0, IdeaStage::Idea);

    rig.fleet.ideas_shaped_by_quiz("j2").await;
    assert_eq!(stage(&rig, &row).await.0, IdeaStage::Idea, "the same fact does not move it again");

    rig.fleet.ideas_planned_by_plan("j2").await;
    assert_eq!(stage(&rig, &row).await.0, IdeaStage::Planned, "a later fact does");
}

#[tokio::test]
async fn an_idea_he_moved_himself_further_on_is_not_moved_back_by_a_fact() {
    let rig = a_rig();
    let (_, rows) = a_project(&rig, &["Shape it"]).await;
    let row = rows[0].clone();
    rig.fleet.link_idea(row.clone(), job_link("j3")).await.expect("linked");
    rig.fleet.move_idea(row.clone(), MoveIdea { stage: IdeaStage::Building }).await.expect("moved");

    rig.fleet.ideas_shaped_by_quiz("j3").await;
    rig.fleet.ideas_planned_by_plan("j3").await;

    assert_eq!(stage(&rig, &row).await.0, IdeaStage::Building);
}

fn git(root: &str, args: &[&str]) {
    let done = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t.invalid", "-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(root)
        .output()
        .expect("git runs");
    assert!(done.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&done.stderr));
}

fn head(root: &str) -> String {
    let out = Command::new("git").args(["rev-parse", "HEAD"]).current_dir(root).output().expect("git runs");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[tokio::test]
async fn a_landed_idea_is_in_his_build_once_the_build_holds_its_merge_and_not_before() {
    let rig = a_rig();
    let (_, rows) = a_project(&rig, &["Ship it", "Not yet"]).await;
    let (ship, later) = (rows[0].clone(), rows[1].clone());
    rig.fleet.link_task_pull(ship.clone(), LinkTaskPull { number: 5 }).await.expect("linked");
    rig.fleet.link_task_pull(later.clone(), LinkTaskPull { number: 6 }).await.expect("linked");
    assert!(rig.fleet.tasks_asked_by_linked_pull(&rig.manifest(), 5, "Ship it").await);
    assert!(rig.fleet.tasks_asked_by_linked_pull(&rig.manifest(), 6, "Not yet").await);
    let root = rig.fleet.repositories().served().remove(0).root().to_string();
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["commit", "-q", "--allow-empty", "-m", "Merge pull request #5 from armada/ship"]);
    let build = head(&root);

    rig.fleet.ideas_in_build(&build, "build-5").await;

    let (shipped, fact, _) = stage(&rig, &ship).await;
    assert_eq!((shipped, fact), (IdeaStage::InYourBuild, Some(StageFact::InBuild { build: "build-5".to_string() })));
    assert_eq!(stage(&rig, &later).await.0, IdeaStage::Landed, "a merge the build does not hold stays landed");
}

fn a_round(project: &str, cases: Vec<RoundCase>) -> UatRound {
    UatRound {
        id: "r1".to_string(),
        project: project.to_string(),
        feature: Some("projects".to_string()),
        sub_project: None,
        release: "0.9".to_string(),
        expected_version: "0.9.0".to_string(),
        repository: "armada".to_string(),
        environment: "staging".to_string(),
        started_at: Instant::carried("2026-12-05T10:00:00.000Z"),
        started_by: None,
        cases,
        sessions: Vec::new(),
        changes: Vec::new(),
        set_up: None,
        signed_off_at: Some(Instant::carried("2026-12-05T11:00:00.000Z")),
    }
}

fn a_case(case: &str, result: CaseResult, trimmed: bool) -> RoundCase {
    RoundCase {
        case: case.to_string(),
        number: 1,
        feature: Some("projects".to_string()),
        title: case.to_string(),
        version: 1,
        trimmed,
        latest: Some(CaseRun {
            session: SessionId::carried("s1"),
            result,
            note: String::new(),
            steps: Vec::new(),
            at: Instant::carried("2026-12-05T10:30:00.000Z"),
        }),
        waiver: None,
    }
}

fn case_link(case: &str) -> LinkIdea {
    LinkIdea { link: IdeaLink::Case { owner: CaseOwner::Feature { slug: "projects".to_string() }, case: case.to_string(), title: None } }
}

#[tokio::test]
async fn a_signed_off_round_finishes_the_ideas_whose_cases_all_passed_and_folds_them_into_their_features() {
    let rig = a_rig();
    let (project, rows) = a_project(&rig, &["All pass", "One fails", "No cases", "Case not run"]).await;
    let (pass, fail, none, unrun) = (rows[0].clone(), rows[1].clone(), rows[2].clone(), rows[3].clone());
    rig.fleet.link_idea(pass.clone(), case_link("c-1")).await.expect("linked");
    rig.fleet.link_idea(pass.clone(), case_link("c-2")).await.expect("linked");
    rig.fleet.link_idea(fail.clone(), case_link("c-1")).await.expect("linked");
    rig.fleet.link_idea(fail.clone(), case_link("c-3")).await.expect("linked");
    rig.fleet.link_idea(unrun.clone(), case_link("c-9")).await.expect("linked");
    let round = a_round(
        &project,
        vec![a_case("c-1", CaseResult::Passed, false), a_case("c-2", CaseResult::Passed, false), a_case("c-3", CaseResult::Failed, false)],
    );

    rig.fleet.ideas_done_by_round(&round).await;

    let (done, fact, folded) = stage(&rig, &pass).await;
    assert_eq!((done, fact, folded), (IdeaStage::Done, Some(StageFact::RoundSignedOff { round: "r1".to_string() }), vec!["projects".to_string()]));
    assert_eq!(stage(&rig, &fail).await, (IdeaStage::Idea, None, Vec::new()), "one case failed");
    assert_eq!(stage(&rig, &none).await, (IdeaStage::Idea, None, Vec::new()), "no case: only his move finishes it");
    assert_eq!(stage(&rig, &unrun).await.0, IdeaStage::Idea, "a case the round never held is not passed");
}

#[tokio::test]
async fn a_trimmed_case_is_not_a_pass() {
    let rig = a_rig();
    let (project, rows) = a_project(&rig, &["Trimmed"]).await;
    rig.fleet.link_idea(rows[0].clone(), case_link("c-1")).await.expect("linked");

    rig.fleet.ideas_done_by_round(&a_round(&project, vec![a_case("c-1", CaseResult::Passed, true)])).await;

    assert_eq!(stage(&rig, &rows[0]).await.0, IdeaStage::Idea);
}
