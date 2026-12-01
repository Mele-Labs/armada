//! UAT rounds' claim (armada-90r5.3): **a round of six cases runs, one fails, a retest session runs only that case, it
//! passes, sign-off unlocks, and the signed-off round is frozen.**
//!
//! The round is a value and every rule here is a function over it, as Fleet applies them between the store and the
//! wire. No Job starts, no site is reached and nothing is kept.
//!
//! | Proved | Not proved |
//! |---|---|
//! | A round pins each confirmed case at the version he confirmed, and leaves out one he has not | That a session is a Job on the `uat` workflow. `fleet::tests::uat_rounds` |
//! | The first session runs every case, a retest only the failed or blocked | That Set up reaches a site and reads its version. `fleet::tests::uat_set_up` |
//! | A result for a case outside the session's is refused | That a command asks him first. `fleet::tests::uat_asks` |
//! | Sign-off is refused while a case has not passed, and unlocks once it has | |
//! | A case that ran is not trimmed away, and a waiver gives its reason | |
//! | A signed-off round takes no session, result or waiver | |
//! | A production environment is refused for a round | |

use fleet::uat_rounds::{
    result_kept, round_started, session_begun, sign_off_ready, signed_off, trimmed, waived, RoundOpened, RoundRefused,
};
use ipc::{
    CaseResult, CaseSource, CheckedBy, Instant, RecordCaseResult, RequestEnvironment, SessionId, SessionKind,
    StepEvidence, TestCase, TestCaseHistory, TestCaseVersion, TestCaseWords, TestStep,
};

const FEATURE: &str = "voting-on-takes";
const ENVIRONMENT: &str = "staging";
const ROUND: &str = "round-1";

fn at(minute: u32) -> Instant {
    Instant::carried(format!("2026-11-30T10:{minute:02}:00Z"))
}

/// A case of the feature, at `version`, which he confirmed where `confirmed`.
fn case(number: u32, version: u32, confirmed: bool) -> TestCaseHistory {
    let words = TestCaseWords {
        title: format!("Vote {number}"),
        preconditions: String::new(),
        steps: vec![TestStep { does: "Press Vote".to_string(), checked_by: CheckedBy::Screen, check: "the tally rises".to_string() }],
        expected: "The vote counts once".to_string(),
    };
    let latest = TestCaseVersion {
        version,
        words,
        source: CaseSource::Drafted,
        from: None,
        job: Some("drafter".to_string()),
        written_at: at(0),
        confirmed_at: confirmed.then(|| at(1)),
    };
    let case = TestCase {
        id: format!("case-{number}"),
        number,
        feature: Some(FEATURE.to_string()),
        sub_project: None,
        latest: latest.clone(),
        runnable: confirmed.then_some(version),
    };
    TestCaseHistory { case, versions: vec![latest] }
}

fn environments() -> Vec<RequestEnvironment> {
    vec![
        RequestEnvironment { name: ENVIRONMENT.to_string(), ..RequestEnvironment::default() },
        RequestEnvironment { name: "production".to_string(), production: true, ..RequestEnvironment::default() },
    ]
}

fn opened(environment: &str) -> RoundOpened {
    RoundOpened {
        id: ROUND.to_string(),
        project: "shop".to_string(),
        feature: Some(FEATURE.to_string()),
        sub_project: None,
        release: "0.9".to_string(),
        expected_version: "0.9.0".to_string(),
        repository: "acme--shop".to_string(),
        environment: environment.to_string(),
        started_by: None,
        at: at(2),
    }
}

/// Six confirmed cases, one at its second version, and a seventh he has not confirmed.
fn suite() -> Vec<TestCaseHistory> {
    let mut cases: Vec<TestCaseHistory> = (1..=6).map(|number| case(number, 1, true)).collect();
    cases[5] = case(6, 2, true);
    cases.push(case(7, 1, false));
    cases
}

fn result(case: &str, result: CaseResult) -> RecordCaseResult {
    RecordCaseResult {
        round: ROUND.to_string(),
        case: case.to_string(),
        result,
        note: match result {
            CaseResult::Passed => String::new(),
            _ => "the tally rose twice".to_string(),
        },
        steps: vec![StepEvidence { step: 1, checked_by: CheckedBy::Screen, checked: "the tally".to_string(), result, artefact: None }],
        session_id: None,
    }
}

#[test]
fn a_round_of_six_runs_one_fails_a_retest_runs_only_it_and_sign_off_freezes_the_round() {
    let mut round = round_started(opened(ENVIRONMENT), &suite(), &environments()).expect("the round starts");
    let pinned: Vec<(&str, u32)> = round.cases.iter().map(|one| (one.case.as_str(), one.version)).collect();
    assert_eq!(
        pinned,
        vec![("case-1", 1), ("case-2", 1), ("case-3", 1), ("case-4", 1), ("case-5", 1), ("case-6", 2)],
        "each confirmed case at the version he confirmed, and none he has not"
    );

    let first = SessionId::carried("session-1");
    let full = session_begun(&mut round, first.clone(), at(3)).expect("the first session");
    assert_eq!(full.kind, SessionKind::Full);
    assert_eq!(full.cases.len(), 6, "the first session runs every case");
    for (number, outcome) in [(1, CaseResult::Passed), (2, CaseResult::Passed), (3, CaseResult::Failed), (4, CaseResult::Passed), (5, CaseResult::Passed), (6, CaseResult::Passed)] {
        let record = result(&format!("case-{number}"), outcome);
        result_kept(&mut round, &record, &first, at(4)).expect("kept");
    }
    assert!(!sign_off_ready(&round), "case 3 failed");
    assert!(matches!(signed_off(&mut round, at(5)), Err(RoundRefused::NotReady { .. })), "sign-off stays locked");

    let second = SessionId::carried("session-2");
    let retest = session_begun(&mut round, second.clone(), at(6)).expect("the retest");
    assert_eq!(retest.kind, SessionKind::Retest);
    assert_eq!(retest.cases, vec!["case-3".to_string()], "a retest runs only the failed case");
    let outside = result("case-1", CaseResult::Passed);
    assert!(
        matches!(result_kept(&mut round, &outside, &second, at(7)), Err(RoundRefused::NotInSession { .. })),
        "a retest keeps no result for a case it does not run"
    );
    result_kept(&mut round, &result("case-3", CaseResult::Passed), &second, at(7)).expect("kept");
    let latest = round.cases.iter().find(|one| one.case == "case-3").and_then(|one| one.latest.as_ref()).expect("run");
    assert_eq!((latest.result, &latest.session), (CaseResult::Passed, &second), "the latest result is the retest's");
    assert_eq!(latest.steps.len(), 1, "with its step's evidence");

    assert!(sign_off_ready(&round), "every case passed");
    signed_off(&mut round, at(8)).expect("signed off");
    assert_eq!(round.signed_off_at, Some(at(8)));

    assert_eq!(session_begun(&mut round, SessionId::carried("session-3"), at(9)).err(), Some(RoundRefused::Frozen));
    assert_eq!(result_kept(&mut round, &result("case-3", CaseResult::Failed), &second, at(9)).err(), Some(RoundRefused::Frozen));
    assert_eq!(waived(&mut round, "case-3", "known", at(9)).err(), Some(RoundRefused::Frozen));
}

#[test]
fn a_waived_case_unlocks_sign_off_and_a_production_environment_starts_no_round() {
    let mut round = round_started(opened(ENVIRONMENT), &suite(), &environments()).expect("the round starts");
    let session = SessionId::carried("session-1");
    session_begun(&mut round, session.clone(), at(3)).expect("the first session");
    for number in 1..=6 {
        let outcome = if number == 3 { CaseResult::Blocked } else { CaseResult::Passed };
        result_kept(&mut round, &result(&format!("case-{number}"), outcome), &session, at(4)).expect("kept");
    }
    assert_eq!(
        trimmed(&mut round, "case-3", true).err(),
        Some(RoundRefused::Ran { case: "case-3".to_string() }),
        "a case that ran is waived by him, never trimmed away"
    );
    assert_eq!(waived(&mut round, "case-3", "  ", at(5)).err(), Some(RoundRefused::NoReason), "a waiver gives its reason");
    assert!(matches!(waived(&mut round, "case-1", "fine", at(5)), Err(RoundRefused::Passed { .. })), "a passed case needs none");
    waived(&mut round, "case-3", "Payments sandbox is down this week", at(5)).expect("waived");
    assert!(sign_off_ready(&round), "every case passed or is waived");

    let why = round_started(opened("production"), &suite(), &environments()).err().expect("refused");
    assert!(matches!(why, RoundRefused::Environment(ref said) if said.contains("production")), "{why:?}");
}
