//! A UAT round kept across the store being opened again: its pinned cases, its sessions, every run of a case with the
//! newest as the round's, and his trim, waiver and sign-off.

use crate::tests::{open, TempDir};
use crate::{KeptCaseRun, KeptEnvironmentChange, KeptRound, KeptRoundCase, KeptRoundSession};

fn case(id: &str, number: u32) -> KeptRoundCase {
    KeptRoundCase {
        case_id: id.to_string(),
        number,
        feature: "voting-on-takes".to_string(),
        title: format!("Vote {number}"),
        version: 2,
        trimmed: false,
        waiver: String::new(),
        waived_at: None,
        latest: None,
    }
}

fn round(id: &str, started_at: &str) -> KeptRound {
    KeptRound {
        id: id.to_string(),
        project: "p1".to_string(),
        feature_id: "f1".to_string(),
        sub_project: String::new(),
        release: "0.9".to_string(),
        expected_version: "0.9.0".to_string(),
        repository: "/repo".to_string(),
        environment: "staging".to_string(),
        started_at: started_at.to_string(),
        started_by: "j0".to_string(),
        signed_off_at: None,
        cases: vec![case("c1", 1), case("c2", 2)],
        sessions: Vec::new(),
        changes: Vec::new(),
    }
}

fn run(round: &str, case: &str, session: &str, result: &str, at: &str) -> KeptCaseRun {
    KeptCaseRun {
        round: round.to_string(),
        case_id: case.to_string(),
        session_id: session.to_string(),
        result: result.to_string(),
        note: String::new(),
        steps: r#"[{"step":1}]"#.to_string(),
        at: at.to_string(),
    }
}

#[test]
fn a_round_is_kept_whole_with_each_cases_newest_run_and_every_run_stays() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.keep_uat_round(&round("r1", "2026-11-30T10:00:00Z")).unwrap();
    let full = KeptRoundSession { session_id: "j1".to_string(), kind: "full".to_string(), cases: vec!["c1".to_string(), "c2".to_string()], started_at: "2026-11-30T10:01:00Z".to_string() };
    store.keep_uat_session("r1", &full).unwrap();
    store.keep_case_run(&run("r1", "c1", "j1", "failed", "2026-11-30T10:02:00Z")).unwrap();
    store.keep_case_run(&run("r1", "c2", "j1", "passed", "2026-11-30T10:03:00Z")).unwrap();
    let retest = KeptRoundSession { session_id: "j2".to_string(), kind: "retest".to_string(), cases: vec!["c1".to_string()], started_at: "2026-11-30T11:00:00Z".to_string() };
    store.keep_uat_session("r1", &retest).unwrap();
    store.keep_case_run(&run("r1", "c1", "j2", "passed", "2026-11-30T11:01:00Z")).unwrap();
    let mut change = KeptEnvironmentChange { id: 0, session_id: "j2".to_string(), what: "Cleared the cache".to_string(), ran: String::new(), put_back: String::new(), at: "2026-11-30T11:02:00Z".to_string() };
    change.id = store.keep_environment_change("r1", &change).unwrap();
    drop(store);

    let store = open(&dir);
    let kept = store.uat_round("r1").unwrap().expect("kept");
    assert_eq!((kept.release.as_str(), kept.started_by.as_str(), kept.signed_off_at.as_ref()), ("0.9", "j0", None));
    let latest: Vec<(&str, Option<(&str, &str)>)> =
        kept.cases.iter().map(|one| (one.case_id.as_str(), one.latest.as_ref().map(|run| (run.session_id.as_str(), run.result.as_str())))).collect();
    assert_eq!(latest, [("c1", Some(("j2", "passed"))), ("c2", Some(("j1", "passed")))], "the newest run is the round's");
    assert_eq!(kept.sessions, [full, retest]);
    assert_eq!(kept.changes, [change]);
    let history: Vec<(String, String)> = store.case_runs("c1").unwrap().into_iter().map(|one| (one.session_id, one.result)).collect();
    assert_eq!(history, [("j1".to_string(), "failed".to_string()), ("j2".to_string(), "passed".to_string())], "every run stays");
    assert!(store.uat_round("nope").unwrap().is_none());
}

#[test]
fn a_trim_a_waiver_and_a_sign_off_are_kept_and_a_second_sign_off_keeps_the_first() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.keep_uat_round(&round("r1", "2026-11-30T10:00:00Z")).unwrap();
    assert!(store.trim_round_case("r1", "c2", true).unwrap());
    assert!(store.waive_round_case("r1", "c1", "Known issue, fixed in 0.9.1", "2026-11-30T12:00:00Z").unwrap());
    assert!(!store.trim_round_case("r1", "nope", true).unwrap(), "no such case");
    assert!(store.sign_off_uat_round("r1", "2026-11-30T13:00:00Z").unwrap());
    assert!(store.sign_off_uat_round("r1", "2026-11-30T14:00:00Z").unwrap());
    drop(store);

    let kept = open(&dir).uat_round("r1").unwrap().expect("kept");
    assert_eq!((kept.cases[0].waiver.as_str(), kept.cases[0].waived_at.as_deref()), ("Known issue, fixed in 0.9.1", Some("2026-11-30T12:00:00Z")));
    assert!(kept.cases[1].trimmed);
    assert_eq!(kept.signed_off_at.as_deref(), Some("2026-11-30T13:00:00Z"));
}

#[test]
fn a_projects_rounds_are_listed_newest_first_and_by_suite() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.keep_uat_round(&round("r1", "2026-11-30T10:00:00Z")).unwrap();
    store.keep_uat_round(&round("r2", "2026-11-30T11:00:00Z")).unwrap();
    store.keep_uat_round(&KeptRound { feature_id: String::new(), sub_project: "s1".to_string(), ..round("r3", "2026-11-30T12:00:00Z") }).unwrap();

    let ids = |rounds: Vec<KeptRound>| rounds.into_iter().map(|one| one.id).collect::<Vec<_>>();
    assert_eq!(ids(store.uat_rounds_of("p1", None, None).unwrap()), ["r3", "r2", "r1"]);
    assert_eq!(ids(store.uat_rounds_of("p1", Some("f1"), None).unwrap()), ["r2", "r1"]);
    assert_eq!(ids(store.uat_rounds_of("p1", None, Some("s1")).unwrap()), ["r3"]);
    assert!(store.uat_rounds_of("p2", None, None).unwrap().is_empty());
}
