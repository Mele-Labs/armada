//! UAT rounds as Fleet serves them, between the store and the wire: **a round pins the cases he confirmed and refuses
//! production, a session is a Job on the `uat` workflow and one runs at a time, only the newest session keeps results,
//! a waiver and a sign-off are his alone, and sign-off freezes the round.** armada-90r5.3. The rules themselves are
//! `crates/acceptance/tests/uat_rounds.rs`'.

use std::path::PathBuf;
use std::sync::Arc;

use api::{Features, HostedSessions, Refusal};
use ipc::{
    CaseResult, CheckedBy, CloseSession, ConfirmTestCase, DraftTestCases, ListUatRounds, RecordCaseResult, SessionId, SessionKind, SignOffUatRound, StartUatRound, StartUatSession,
    StepEvidence, TestCase, TestCaseWords, TestStep, TrimRoundCase, UatRound, WaiveRoundCase,
};

use fleet_support::agent_starts::{caller, rigged, Rig};
use fleet_support::daemon::workflow_named;
use fleet_support::feature_library::VOTING;
use fleet_support::feature_reads::a_job;

const REQUESTS: &str = "version = 1\n\n[[environment]]\nname = \"staging\"\nvariables = [{ name = \"base\", value = \"https://staging.example.test\" }]\n\n\
[[environment]]\nname = \"live\"\nproduction = true\nvariables = [{ name = \"base\", value = \"https://example.test\" }]\n";

/// A rig whose repository holds a `uat` workflow and commits a staging and a production environment.
fn rig() -> (Rig, String) {
    let rig = rigged(None, None, Some(workflow_named("uat")));
    let root = rig.fleet.served_named(Some(&rig.manifest)).expect("served").root().to_string();
    std::fs::create_dir_all(PathBuf::from(&root).join(".armada")).unwrap();
    std::fs::write(PathBuf::from(&root).join(".armada/requests.toml"), REQUESTS).unwrap();
    (rig, root)
}

fn words(title: &str) -> TestCaseWords {
    TestCaseWords {
        title: title.to_string(),
        preconditions: String::new(),
        steps: vec![TestStep { does: "Press Vote".to_string(), checked_by: CheckedBy::Screen, check: "The count goes up by one".to_string() }],
        expected: "The vote counts once".to_string(),
    }
}

/// Three cases of the feature drafted by `id`, of which he confirms the first and the third.
async fn cases(rig: &Rig, id: &SessionId) -> Vec<TestCase> {
    let draft = DraftTestCases { feature: Some(VOTING.to_string()), sub_project: None, project: None, cases: vec![words("One"), words("Two"), words("Three")], session_id: Some(id.clone()) };
    let drafted = rig.fleet.draft_test_cases(caller(), draft).await.expect("drafted").cases;
    for one in [&drafted[0], &drafted[2]] {
        rig.fleet.confirm_test_case(None, ConfirmTestCase { case: one.id.clone(), version: 1 }).await.expect("confirmed");
    }
    drafted
}

fn his(project: &str, root: &str, environment: &str) -> StartUatRound {
    StartUatRound {
        feature: Some(VOTING.to_string()),
        sub_project: None,
        project: Some(project.to_string()),
        release: "0.9".to_string(),
        expected_version: "0.9.0".to_string(),
        repository: Some(root.to_string()),
        environment: environment.to_string(),
        session_id: None,
    }
}

/// A round of the confirmed cases on staging, started by him, and the drafted cases.
async fn a_round(rig: &Rig, root: &str) -> (UatRound, Vec<TestCase>, SessionId) {
    let (project, id) = a_job(rig).await;
    let drafted = cases(rig, &id).await;
    let round = rig.fleet.start_uat_round(None, his(&project, root, "staging")).await.expect("started");
    (round, drafted, id)
}

fn refused<T: std::fmt::Debug>(result: Result<T, Refusal>) -> (u16, String) {
    let refusal = result.expect_err("refused");
    (refusal.status(), refusal.error().code.clone())
}

/// `job`'s result, named by `session_id`. A session Job holds no connection here, so its calls go without a caller:
/// `caller()` places the call as the Job `a_job` made, over any session named.
fn record(round: &UatRound, case: &str, result: CaseResult, job: &SessionId) -> RecordCaseResult {
    let step = StepEvidence { step: 1, checked_by: CheckedBy::Screen, checked: "The tally".to_string(), result, artefact: None };
    RecordCaseResult { round: round.id.clone(), case: case.to_string(), result, note: String::new(), steps: vec![step], session_id: Some(job.clone()) }
}

async fn session(rig: &Rig, round: &UatRound) -> Result<ipc::UatSessionStarted, Refusal> {
    Arc::clone(&rig.fleet).start_uat_session(None, StartUatSession { round: round.id.clone(), session_id: None }).await
}

#[tokio::test]
async fn a_round_starts_from_the_cases_he_confirmed_and_refuses_production() {
    let (rig, root) = rig();
    let (project, id) = a_job(&rig).await;
    let drafted = cases(&rig, &id).await;

    assert_eq!(refused(rig.fleet.start_uat_round(None, his(&project, &root, "live")).await), (422, "fleet.uat_environment".to_string()));
    assert_eq!(refused(rig.fleet.start_uat_round(None, his(&project, &root, "nowhere")).await), (422, "fleet.uat_environment".to_string()));
    assert!(rig.fleet.list_uat_rounds(None, ListUatRounds { project: Some(project.clone()), ..Default::default() }).await.expect("listed").rounds.is_empty(), "a refused round keeps nothing");

    let round = rig.fleet.start_uat_round(None, his(&project, &root, "staging")).await.expect("started");
    let pinned: Vec<(&str, u32, u32)> = round.cases.iter().map(|one| (one.case.as_str(), one.number, one.version)).collect();
    assert_eq!(pinned, [(drafted[0].id.as_str(), 1, 1), (drafted[2].id.as_str(), 3, 1)], "only the cases he confirmed");
    assert_eq!((round.feature.as_deref(), round.started_by.as_ref(), round.repository.as_str()), (Some(VOTING), None, root.as_str()));
    assert_eq!(rig.fleet.get_uat_round(None, round.id.clone()).await.expect("read"), round, "kept as answered");

    let by_the_job = StartUatRound { project: None, repository: None, session_id: Some(id.clone()), ..his(&project, &root, "staging") };
    let theirs = rig.fleet.start_uat_round(caller(), by_the_job).await.expect("started by the job");
    assert_eq!((theirs.started_by.as_ref(), theirs.repository.as_str()), (Some(&id), root.as_str()), "a Job's round is in its own repository");
    let listed = rig.fleet.list_uat_rounds(None, ListUatRounds { project: Some(project.clone()), feature: Some(VOTING.to_string()), sub_project: None }).await.expect("listed");
    let ids: Vec<&str> = listed.rounds.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(ids, [theirs.id.as_str(), round.id.as_str()], "newest first");
    assert_eq!(refused(rig.fleet.get_uat_round(None, "nope".to_string()).await), (404, "fleet.uat_round_unknown".to_string()));
}

#[tokio::test]
async fn a_session_is_a_job_on_the_uat_workflow_and_a_second_waits_until_it_ends() {
    let (rig, root) = rig();
    let (round, drafted, _) = a_round(&rig, &root).await;

    let first = session(&rig, &round).await.expect("started");
    assert_eq!((first.session.kind, first.session.cases.clone()), (SessionKind::Full, vec![drafted[0].id.clone(), drafted[2].id.clone()]));
    let hosting = rig.fleet.store().lock().await.hosting(first.session.session.as_str()).unwrap().expect("a hosted job");
    assert_eq!((hosting.workflow.as_deref(), hosting.lease_slot), (Some("uat"), None));
    assert_eq!(rig.fleet.get_uat_round(None, round.id.clone()).await.expect("read").sessions, [first.session.clone()], "kept with the real job");

    assert_eq!(refused(session(&rig, &round).await), (409, "fleet.uat_session_live".to_string()));
    assert_eq!(rig.fleet.get_uat_round(None, round.id.clone()).await.expect("read").sessions.len(), 1, "a refused start keeps nothing");

    let job = first.session.session.clone();
    rig.fleet.record_case_result(None, record(&round, &drafted[0].id, CaseResult::Passed, &job)).await.expect("recorded");
    rig.fleet.record_case_result(None, record(&round, &drafted[2].id, CaseResult::Failed, &job)).await.expect("recorded");
    Arc::clone(&rig.fleet).close_session(CloseSession { session_id: job }).await.expect("ended");

    let retest = session(&rig, &round).await.expect("started once the first ended");
    assert_eq!((retest.session.kind, retest.session.cases.clone()), (SessionKind::Retest, vec![drafted[2].id.clone()]), "only what failed");
}

#[tokio::test]
async fn a_result_from_a_job_that_is_not_the_rounds_newest_session_is_refused() {
    let (rig, root) = rig();
    let (round, drafted, other) = a_round(&rig, &root).await;
    let job = session(&rig, &round).await.expect("started").session.session;

    let by_other = rig.fleet.record_case_result(caller(), record(&round, &drafted[0].id, CaseResult::Passed, &other)).await;
    assert_eq!(refused(by_other), (422, "fleet.uat_session_not_running".to_string()));
    let unconfirmed = rig.fleet.record_case_result(None, record(&round, &drafted[1].id, CaseResult::Passed, &job)).await;
    assert_eq!(refused(unconfirmed), (422, "fleet.uat_case_unknown".to_string()), "a case he never confirmed is not the round's");

    let kept = rig.fleet.record_case_result(None, record(&round, &drafted[0].id, CaseResult::Passed, &job)).await.expect("recorded");
    let latest = kept.cases[0].latest.as_ref().expect("run");
    assert_eq!((latest.session.clone(), latest.result, latest.steps.len()), (job.clone(), CaseResult::Passed, 1));
    let read = rig.fleet.get_uat_round(None, round.id.clone()).await.expect("read");
    assert_eq!(read.cases[0].latest, kept.cases[0].latest, "the evidence is kept as recorded");
}

#[tokio::test]
async fn a_waiver_and_a_sign_off_are_his_alone_and_a_signed_off_round_is_frozen() {
    let (rig, root) = rig();
    let (round, drafted, _) = a_round(&rig, &root).await;
    let job = session(&rig, &round).await.expect("started").session.session;
    rig.fleet.record_case_result(None, record(&round, &drafted[0].id, CaseResult::Passed, &job)).await.expect("recorded");
    rig.fleet.record_case_result(None, record(&round, &drafted[2].id, CaseResult::Failed, &job)).await.expect("recorded");

    let waive = WaiveRoundCase { round: round.id.clone(), case: drafted[2].id.clone(), reason: "Fixed in 0.9.1".to_string() };
    assert_eq!(refused(rig.fleet.waive_round_case(caller(), waive.clone()).await), (422, "fleet.uat_round_his".to_string()));
    let sign = SignOffUatRound { round: round.id.clone() };
    assert_eq!(refused(rig.fleet.sign_off_uat_round(caller(), sign.clone()).await), (422, "fleet.uat_round_his".to_string()));
    assert_eq!(refused(rig.fleet.sign_off_uat_round(None, sign.clone()).await), (422, "fleet.uat_not_ready".to_string()));

    rig.fleet.waive_round_case(None, waive.clone()).await.expect("waived");
    let signed = rig.fleet.sign_off_uat_round(None, sign.clone()).await.expect("signed off");
    assert!(signed.signed_off_at.is_some());
    assert_eq!(rig.fleet.get_uat_round(None, round.id.clone()).await.expect("read"), signed, "kept as answered");

    let frozen = (409, "fleet.uat_round_signed_off".to_string());
    assert_eq!(refused(rig.fleet.record_case_result(None, record(&round, &drafted[2].id, CaseResult::Passed, &job)).await), frozen);
    assert_eq!(refused(rig.fleet.waive_round_case(None, waive).await), frozen);
    assert_eq!(refused(rig.fleet.trim_round_case(None, TrimRoundCase { round: round.id.clone(), case: drafted[0].id.clone(), trimmed: true, session_id: None }).await), frozen);
    assert_eq!(refused(rig.fleet.sign_off_uat_round(None, sign).await), frozen);
    assert_eq!(rig.fleet.get_uat_round(None, round.id.clone()).await.expect("read"), signed, "nothing changed");
}
