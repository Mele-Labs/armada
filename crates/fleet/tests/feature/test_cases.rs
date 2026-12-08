//! A feature's test cases, written before the code: **a Job drafts three cases for a feature, the person confirms two, and
//! only those two are listed as runnable; editing one makes version 2 and version 1 stays readable.** armada-90r5.1;
//! `docs/concepts/feature-catalog.md`, *Test cases*.

use api::Features;
use ipc::{CaseSource, CheckedBy, ConfirmTestCase, DraftTestCases, ImportTestCases, ListTestCases, SessionId, TestCase, TestCaseWords, TestStep, WriteTestCase};

use fleet_support::agent_starts::{caller, rig, Rig};
use fleet_support::feature_library::VOTING;
use fleet_support::feature_reads::a_job;

fn words(title: &str) -> TestCaseWords {
    TestCaseWords {
        title: title.to_string(),
        preconditions: "Signed in as tester A on staging".to_string(),
        steps: vec![
            TestStep { does: "Open a take and press Vote".to_string(), checked_by: CheckedBy::Screen, check: "The count goes up by one".to_string() },
            TestStep { does: "Read the votes log".to_string(), checked_by: CheckedBy::Log, check: "One `vote.cast` line for the take".to_string() },
        ],
        expected: "The vote is counted once".to_string(),
    }
}

fn draft(id: &SessionId, titles: &[&str]) -> DraftTestCases {
    DraftTestCases { feature: Some(VOTING.to_string()), sub_project: None, project: None, cases: titles.iter().map(|title| words(title)).collect(), session_id: Some(id.clone()) }
}

fn of_voting(project: &str, runnable: bool) -> ListTestCases {
    ListTestCases { project: Some(project.to_string()), feature: Some(VOTING.to_string()), sub_project: None, runnable }
}

async fn listed(rig: &Rig, project: &str, runnable: bool) -> Vec<TestCase> {
    rig.fleet.list_test_cases(None, of_voting(project, runnable)).await.expect("listed").cases
}

fn numbers(cases: &[TestCase]) -> Vec<u32> {
    cases.iter().map(|one| one.number).collect()
}

fn confirm(case: &TestCase, version: u32) -> ConfirmTestCase {
    ConfirmTestCase { case: case.id.clone(), version }
}

#[tokio::test]
async fn three_drafted_two_confirmed_only_those_two_run_and_an_edit_makes_version_two_with_version_one_still_readable() {
    let rig = rig(None);
    let (project, id) = a_job(&rig).await;

    let drafted = rig.fleet.draft_test_cases(caller(), draft(&id, &["A vote counts once", "A second vote is refused", "Votes survive a reload"])).await.expect("drafted").cases;
    assert_eq!(numbers(&drafted), [1, 2, 3], "numbered within the feature");
    for one in &drafted {
        assert_eq!((one.feature.as_deref(), one.latest.version, one.latest.source, one.latest.job.as_deref()), (Some(VOTING), 1, CaseSource::Drafted, Some(id.as_str())));
        assert_eq!((one.latest.confirmed_at.as_ref(), one.runnable), (None, None), "nothing a Job drafts runs before he confirms it");
    }
    assert_eq!(numbers(&listed(&rig, &project, false).await), [1, 2, 3]);
    assert!(listed(&rig, &project, true).await.is_empty(), "none is runnable yet");

    let by_the_job = rig.fleet.confirm_test_case(caller(), confirm(&drafted[0], 1)).await.expect_err("his alone");
    assert_eq!(by_the_job.error().code, "fleet.test_case_his");

    rig.fleet.confirm_test_case(None, confirm(&drafted[0], 1)).await.expect("confirmed");
    let second = rig.fleet.confirm_test_case(None, confirm(&drafted[2], 1)).await.expect("confirmed");
    assert_eq!(second.runnable, Some(1));
    assert!(second.latest.confirmed_at.is_some());
    let runnable = listed(&rig, &project, true).await;
    assert_eq!(numbers(&runnable), [1, 3], "only the two he confirmed");

    let edited = WriteTestCase { case: Some(drafted[0].id.clone()), feature: None, sub_project: None, project: None, words: words("A vote counts once, even on a double press"), session_id: None };
    let edited = rig.fleet.write_test_case(None, edited).await.expect("edited");
    assert_eq!((edited.number, edited.latest.version, edited.latest.source, edited.runnable), (1, 2, CaseSource::Written, Some(2)), "his edit is confirmed as he wrote it");

    let history = rig.fleet.get_test_case(None, drafted[0].id.clone()).await.expect("read");
    let versions: Vec<(u32, &str)> = history.versions.iter().map(|one| (one.version, one.words.title.as_str())).collect();
    assert_eq!(versions, [(1, "A vote counts once"), (2, "A vote counts once, even on a double press")], "version 1 stays readable");
    assert_eq!(history.versions[0].source, CaseSource::Drafted);
    assert!(history.versions[0].confirmed_at.is_some(), "version 1 keeps his confirm");
    assert_eq!(numbers(&listed(&rig, &project, true).await), [1, 3], "an edit adds no case");
}

#[tokio::test]
async fn a_jobs_edit_of_a_confirmed_case_waits_for_his_confirm_and_the_confirmed_version_runs_until_then() {
    let rig = rig(None);
    let (project, id) = a_job(&rig).await;
    let case = rig.fleet.draft_test_cases(caller(), draft(&id, &["A vote counts once"])).await.expect("drafted").cases.remove(0);
    rig.fleet.confirm_test_case(None, confirm(&case, 1)).await.expect("confirmed");

    let by_the_job = WriteTestCase { case: Some(case.id.clone()), feature: None, sub_project: None, project: None, words: words("A vote counts once per person"), session_id: Some(id.clone()) };
    let edited = rig.fleet.write_test_case(caller(), by_the_job).await.expect("edited");
    assert_eq!((edited.latest.version, edited.latest.source, edited.latest.confirmed_at.as_ref(), edited.runnable), (2, CaseSource::Drafted, None, Some(1)));
    assert_eq!(listed(&rig, &project, true).await[0].runnable, Some(1), "version 1 still runs");

    let stale = rig.fleet.confirm_test_case(None, confirm(&case, 3)).await.expect_err("no version 3");
    assert_eq!(stale.error().code, "fleet.test_case_version_unknown");
    let confirmed = rig.fleet.confirm_test_case(None, confirm(&case, 2)).await.expect("confirmed");
    assert_eq!(confirmed.runnable, Some(2));
}

#[tokio::test]
async fn an_import_keeps_where_it_came_from_and_a_case_he_writes_is_runnable_at_once() {
    let rig = rig(None);
    let (project, id) = a_job(&rig).await;
    let import = ImportTestCases {
        feature: Some(VOTING.to_string()),
        sub_project: None,
        project: None,
        from: "https://docs.google.com/spreadsheets/d/uat-0-9".to_string(),
        cases: vec![words("A vote counts once")],
        session_id: Some(id.clone()),
    };
    let imported = rig.fleet.import_test_cases(caller(), import).await.expect("imported").cases.remove(0);
    assert_eq!((imported.latest.source, imported.latest.from.as_deref(), imported.runnable), (CaseSource::Imported, Some("https://docs.google.com/spreadsheets/d/uat-0-9"), None));

    let his = WriteTestCase { case: None, feature: Some(VOTING.to_string()), sub_project: None, project: Some(project.clone()), words: words("A vote shows at once"), session_id: None };
    let his = rig.fleet.write_test_case(None, his).await.expect("written");
    assert_eq!((his.number, his.latest.source, his.latest.job.as_deref(), his.runnable), (2, CaseSource::Written, None, Some(1)));
    assert_eq!(numbers(&listed(&rig, &project, true).await), [2]);
}

#[tokio::test]
async fn a_sub_projects_goal_keeps_cases_numbered_on_their_own() {
    let rig = rig(None);
    let (project, id) = a_job(&rig).await;
    let sub = store::KeptSubProject {
        id: "sub-checkout".to_string(),
        project: project.clone(),
        name: "Checkout".to_string(),
        goal: "A buyer pays in one step".to_string(),
        jobs: vec![id.as_str().to_string()],
        features: vec![VOTING.to_string()],
        orchestrator: None,
        started_at: "2026-11-29T10:00:00Z".to_string(),
        not_yet_at: None,
        ended_at: None,
        release: None,
    };
    rig.fleet.store().lock().await.put_sub_project(&sub).expect("kept");
    rig.fleet.draft_test_cases(caller(), draft(&id, &["A vote counts once"])).await.expect("drafted");

    let for_the_goal = DraftTestCases { feature: None, sub_project: Some("sub-checkout".to_string()), ..draft(&id, &["Pay in one step", "A refused card says why"]) };
    let goal = rig.fleet.draft_test_cases(caller(), for_the_goal).await.expect("drafted").cases;
    assert_eq!(numbers(&goal), [1, 2], "numbered within the sub project");
    assert_eq!((goal[0].feature.as_deref(), goal[0].sub_project.as_deref()), (None, Some("sub-checkout")));

    let of_goal = ListTestCases { project: Some(project.clone()), feature: None, sub_project: Some("sub-checkout".to_string()), runnable: false };
    assert_eq!(numbers(&rig.fleet.list_test_cases(None, of_goal).await.expect("listed").cases), [1, 2]);
    assert_eq!(numbers(&listed(&rig, &project, false).await), [1], "the feature's own are apart");
}

#[tokio::test]
async fn a_case_with_no_suite_two_suites_no_title_no_steps_or_an_unknown_feature_or_case_is_refused_and_nothing_is_kept() {
    let rig = rig(None);
    let (project, id) = a_job(&rig).await;
    let code = |result: Result<ipc::TestCasesKept, api::Refusal>| result.expect_err("refused").error().code.clone();

    let neither = DraftTestCases { feature: None, ..draft(&id, &["A vote counts once"]) };
    assert_eq!(code(rig.fleet.draft_test_cases(caller(), neither).await), "fleet.test_case_suite");
    let both = DraftTestCases { sub_project: Some("sub-checkout".to_string()), ..draft(&id, &["A vote counts once"]) };
    assert_eq!(code(rig.fleet.draft_test_cases(caller(), both).await), "fleet.test_case_suite");
    let unknown = DraftTestCases { feature: Some("no-such-feature".to_string()), ..draft(&id, &["A vote counts once"]) };
    assert_eq!(code(rig.fleet.draft_test_cases(caller(), unknown).await), "fleet.feature_unknown");
    let no_sub = DraftTestCases { feature: None, sub_project: Some("nope".to_string()), ..draft(&id, &["A vote counts once"]) };
    assert_eq!(code(rig.fleet.draft_test_cases(caller(), no_sub).await), "fleet.test_case_suite");

    let mut untitled = draft(&id, &["A vote counts once", "  "]);
    assert_eq!(code(rig.fleet.draft_test_cases(caller(), untitled.clone()).await), "fleet.test_case_blank", "one blank refuses the batch");
    untitled.cases[1] = TestCaseWords { steps: Vec::new(), ..words("No steps") };
    assert_eq!(code(rig.fleet.draft_test_cases(caller(), untitled).await), "fleet.test_case_blank");
    assert_eq!(code(rig.fleet.draft_test_cases(caller(), draft(&id, &[])).await), "fleet.test_case_blank", "a draft of nothing");
    let unsourced = ImportTestCases { feature: Some(VOTING.to_string()), sub_project: None, project: None, from: " ".to_string(), cases: vec![words("A vote")], session_id: Some(id.clone()) };
    assert_eq!(code(rig.fleet.import_test_cases(caller(), unsourced).await), "fleet.test_case_blank", "an import names where it came from");

    assert!(listed(&rig, &project, false).await.is_empty(), "nothing was kept");

    let ghost = WriteTestCase { case: Some("nope".to_string()), feature: None, sub_project: None, project: None, words: words("A vote"), session_id: None };
    assert_eq!(rig.fleet.write_test_case(None, ghost).await.expect_err("unknown").error().code, "fleet.test_case_unknown");
    assert_eq!(rig.fleet.get_test_case(None, "nope".to_string()).await.expect_err("unknown").error().code, "fleet.test_case_unknown");
    let ghost = ConfirmTestCase { case: "nope".to_string(), version: 1 };
    assert_eq!(rig.fleet.confirm_test_case(None, ghost).await.expect_err("unknown").error().code, "fleet.test_case_unknown");
}
