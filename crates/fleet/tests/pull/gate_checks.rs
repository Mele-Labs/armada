//! The claim, written before the code: **a `checks_green` gate closes on Checks Fleet ran at the pushed
//! commit, and a test red at the base on main as well does not hold it.** `docs/concepts/session/the-plan.md`,
//! *Gates*.

use ipc::{PlanGate, PlanGroupInput, SessionId, SessionPlanGroup, SessionRecord};

use fleet_support::session_host::{eventually, rig_placing, Rig};
use fleet_support::session_plan::{edit, group, plan, read, recorded, running};
use checks_runner::{Attempt, Output};
use fleet::gate_checks::{ended_of, verdict, Asked, Ended, GateRuns, Verdict};
use verification::Exit;

const SHA: &str = "1b500c4e9a7d3f20c8b1a64d5e7f0392a1c4b8de";

fn names(of: &[&str]) -> Vec<String> {
    of.iter().map(|name| name.to_string()).collect()
}

/// What the commit Checks ran at changed since the base: work of the first group, under `crates/fleet`.
fn fleet_work() -> Vec<String> {
    names(&["crates/fleet/src/one.rs"])
}

#[test]
fn every_test_green_closes_and_so_does_a_change_that_touched_no_test() {
    assert_eq!(verdict("1b500c4", &Ended::Passed), Verdict::Green { fact: "Checks passed at 1b500c4".into(), already_red: Vec::new() });
    assert_eq!(
        verdict("1b500c4", &Ended::NoTestTouched),
        Verdict::Green { fact: "Checks passed at 1b500c4: no test touched".into(), already_red: Vec::new() }
    );
}

#[test]
fn a_test_red_here_and_not_at_the_base_holds_the_gate() {
    let ended = Ended::Failed { failed: names(&["tests::a", "tests::b"]), red_at_base: names(&["tests::a"]) };
    assert_eq!(verdict("1b500c4", &ended), Verdict::Red { failed: names(&["tests::b"]), already_red: names(&["tests::a"]) });
}

#[test]
fn only_tests_already_red_on_main_close_it_and_are_counted() {
    let ended = Ended::Failed { failed: names(&["tests::a", "tests::b"]), red_at_base: names(&["tests::b", "tests::a", "tests::z"]) };
    assert_eq!(
        verdict("1b500c4", &ended),
        Verdict::Green { fact: "Checks passed at 1b500c4, 2 already red on main".into(), already_red: names(&["tests::a", "tests::b"]) }
    );
}

#[test]
fn a_failure_that_names_no_test_holds_the_gate() {
    let ended = Ended::Failed { failed: Vec::new(), red_at_base: Vec::new() };
    assert_eq!(verdict("1b500c4", &ended), Verdict::Red { failed: Vec::new(), already_red: Vec::new() });
}

#[test]
fn a_newer_push_replaces_the_jobs_queued_run_and_a_repository_runs_one_at_a_time() {
    let runs = GateRuns::default();
    let push = |job: &str, branch: &str| Asked { job: job.into(), worktree: format!("/w/{job}"), branch: Some(branch.into()) };
    runs.asked("armada", push("j1", "first"));
    runs.asked("armada", push("j2", "other"));
    runs.asked("armada", push("j1", "second"));
    assert_eq!(runs.due(), ["armada"]);
    assert!(runs.due().is_empty(), "it is going already");
    assert_eq!(runs.next("armada"), Some(push("j1", "second")), "the newer push stands in the older one's place");
    runs.asked("armada", push("j3", "late"));
    assert_eq!(runs.next("armada"), Some(push("j2", "other")));
    assert_eq!(runs.next("armada"), Some(push("j3", "late")));
    assert_eq!(runs.next("armada"), None);
    runs.asked("armada", push("j4", "again"));
    assert_eq!(runs.due(), ["armada"], "a push after it ended starts it again");
}

fn gated(title: &str, gate: PlanGate) -> PlanGroupInput {
    PlanGroupInput { gate, ..group(None, title, "rust-engineer", &["crates/fleet"], &[(None, &format!("Do {title}"))]) }
}

async fn first_group(rig: &Rig, id: &SessionId) -> SessionPlanGroup {
    let record: SessionRecord = read(rig, id).await;
    record.plan.expect("a plan").groups.remove(0)
}

/// The Job's edit under `path` is seen, and with it the group whose paths hold `path` is worked.
async fn edited(rig: &Rig, id: &SessionId, path: &str, group: usize) {
    rig.stand_in.says(0, vec![edit(path)]);
    eventually(|| async { read(rig, id).await.plan.is_some_and(|plan| plan.groups[group].worked_at.is_some()) }).await;
}

/// A group gated on `checks_green` whose work has begun: green Checks may close it.
async fn with_a_checks_gate(rig: &Rig) -> SessionId {
    let id = running(rig).await;
    recorded(rig, plan(&id, vec![gated("Build it", PlanGate::ChecksGreen)])).await;
    edited(rig, &id, "crates/fleet/src/one.rs", 0).await;
    id
}

#[tokio::test]
async fn a_run_shows_as_running_then_green_closes_the_gate_and_takes_the_state_away() {
    let rig = rig_placing(None);
    let id = with_a_checks_gate(&rig).await;
    assert!(rig.fleet.gate_check_began(id.as_str(), SHA).await);
    let running = first_group(&rig, &id).await;
    let checks = running.gate_checks.expect("a run in flight");
    assert_eq!((checks.commit.as_str(), checks.state.as_str()), ("1b500c4", "running"));
    assert!(running.gate_closed.is_none());

    rig.fleet.gate_checked(id.as_str(), SHA, &fleet_work(), Ended::Passed).await;
    let closed = first_group(&rig, &id).await;
    let close = closed.gate_closed.expect("closed");
    assert_eq!((close.fact.as_str(), close.commit.as_deref()), ("Checks passed at 1b500c4", Some("1b500c4")));
    assert!(closed.gate_checks.is_none(), "absent once the gate closes");
}

#[tokio::test]
async fn a_red_run_names_what_failed_and_what_was_red_on_main_and_the_gate_stays_open() {
    let rig = rig_placing(None);
    let id = with_a_checks_gate(&rig).await;
    let ended = Ended::Failed { failed: names(&["tests::a", "tests::b"]), red_at_base: names(&["tests::a"]) };
    rig.fleet.gate_checked(id.as_str(), SHA, &fleet_work(), ended).await;
    let group = first_group(&rig, &id).await;
    assert!(group.gate_closed.is_none());
    let checks = group.gate_checks.expect("red");
    assert_eq!(checks.state, "red");
    assert_eq!((checks.failed, checks.already_red), (names(&["tests::b"]), names(&["tests::a"])));

    // The next push fixes it: it closes, with nothing left of the red run.
    rig.fleet.gate_checked(id.as_str(), "2c611d5f00aa", &fleet_work(), Ended::Passed).await;
    let group = first_group(&rig, &id).await;
    assert_eq!(group.gate_closed.map(|one| one.fact), Some("Checks passed at 2c611d5".to_string()));
    assert!(group.gate_checks.is_none());
}

#[tokio::test]
async fn only_tests_already_red_close_the_gate_and_the_close_names_them() {
    let rig = rig_placing(None);
    let id = with_a_checks_gate(&rig).await;
    let ended = Ended::Failed { failed: names(&["tests::a"]), red_at_base: names(&["tests::a"]) };
    rig.fleet.gate_checked(id.as_str(), SHA, &fleet_work(), ended).await;
    let close = first_group(&rig, &id).await.gate_closed.expect("closed");
    assert_eq!(close.fact, "Checks passed at 1b500c4, 1 already red on main");
    assert_eq!(close.already_red, names(&["tests::a"]));
}

fn attempt(exit: Exit, stdout: &str, stderr: &str) -> Attempt {
    Attempt { exit, output: Output { stdout: stdout.into(), stderr: stderr.into(), truncated: false } }
}

#[test]
fn a_run_that_names_no_test_did_not_reach_the_tests_and_says_how_it_ended() {
    let stderr = "   Compiling fleet v0.1.0\nerror[E0425]: cannot find value `x` in this scope\n  --> crates/fleet/src/a.rs:3:5\n\nerror: could not compile `fleet`\n";
    let ended = ended_of(&attempt(Exit::Code(101), "", stderr));
    let Ended::NotRun { why } = &ended else { panic!("kept as {ended:?}") };
    assert!(why.starts_with("it exited 101 before naming a test. Its last lines:\n"), "{why}");
    assert!(why.ends_with("error: could not compile `fleet`"), "{why}");
    let Verdict::NotRun { said } = verdict("1b500c4", &ended) else { panic!("not red: the tests were not reached") };
    assert!(said.starts_with("Checks could not run at 1b500c4: it exited 101"), "{said}");

    let cut = ended_of(&attempt(Exit::TimedOut { after: std::time::Duration::from_secs(900) }, "", ""));
    assert_eq!(cut, Ended::NotRun { why: "it ran past its budget of 900s, and printed nothing.".into() });

    let named = "        Summary [   1.2s] 3 tests run: 2 passed, 1 failed\n        FAIL [   0.018s] (1/3) fleet tests::b\n";
    assert_eq!(ended_of(&attempt(Exit::Code(100), named, "")), Ended::Failed { failed: names(&["tests::b"]), red_at_base: Vec::new() });
}

#[tokio::test]
async fn a_run_that_did_not_reach_the_tests_keeps_no_red_and_the_gate_stays_open() {
    let rig = rig_placing(None);
    let id = with_a_checks_gate(&rig).await;
    assert!(rig.fleet.gate_check_began(id.as_str(), SHA).await);
    rig.fleet.gate_checked(id.as_str(), SHA, &fleet_work(), Ended::NotRun { why: "it exited 101 before naming a test, and printed nothing.".into() }).await;
    let group = first_group(&rig, &id).await;
    assert!(group.gate_closed.is_none());
    assert!(group.gate_checks.is_none(), "neither red nor still running");
}

#[tokio::test]
async fn a_run_for_a_gate_that_closed_meanwhile_starts_and_keeps_nothing() {
    let rig = rig_placing(None);
    let id = with_a_checks_gate(&rig).await;
    rig.fleet.gate_checked(id.as_str(), SHA, &fleet_work(), Ended::NoTestTouched).await;
    let closed = first_group(&rig, &id).await.gate_closed;
    assert!(!rig.fleet.gate_check_began(id.as_str(), "2c611d5f00aa").await, "its gate is closed");
    rig.fleet.gate_checked(id.as_str(), "2c611d5f00aa", &fleet_work(), Ended::Failed { failed: names(&["tests::a"]), red_at_base: Vec::new() }).await;
    let after = first_group(&rig, &id).await;
    assert_eq!(after.gate_closed, closed, "the first fact stands");
    assert!(after.gate_checks.is_none());
}

#[tokio::test]
async fn a_green_run_closes_a_group_only_once_its_work_has_begun() {
    let rig = rig_placing(None);
    let id = running(&rig).await;
    let second = PlanGroupInput { paths: vec!["crates/store".into()], ..gated("Keep it", PlanGate::ChecksGreen) };
    recorded(&rig, plan(&id, vec![gated("Build it", PlanGate::ChecksGreen), second])).await;
    edited(&rig, &id, "crates/fleet/src/one.rs", 0).await;

    rig.fleet.gate_checked(id.as_str(), SHA, &fleet_work(), Ended::Passed).await;
    let groups = read(&rig, &id).await.plan.expect("a plan").groups;
    assert_eq!(groups[0].gate_closed.as_ref().map(|one| one.fact.as_str()), Some("Checks passed at 1b500c4"));

    // A second green commit holds no work of the second group: its gate stays open, and no run is left.
    assert!(rig.fleet.gate_check_began(id.as_str(), "2c611d5f00aa").await);
    rig.fleet.gate_checked(id.as_str(), "2c611d5f00aa", &names(&["crates/store/src/two.rs"]), Ended::Passed).await;
    let groups = read(&rig, &id).await.plan.expect("a plan").groups;
    assert!(groups[1].gate_closed.is_none(), "no work of the group was seen, so a green commit is not its");
    assert!(groups[1].gate_checks.is_none(), "the run ended");

    // Its work begins, and the next green commit closes it.
    edited(&rig, &id, "crates/store/src/two.rs", 1).await;
    rig.fleet.gate_checked(id.as_str(), "3d722e6a11bb", &names(&["crates/store/src/two.rs"]), Ended::Passed).await;
    let groups = read(&rig, &id).await.plan.expect("a plan").groups;
    assert_eq!(groups[1].gate_closed.as_ref().map(|one| one.fact.as_str()), Some("Checks passed at 3d722e6"));
}

#[tokio::test]
async fn a_green_run_closes_only_a_group_whose_work_the_commit_holds() {
    let rig = rig_placing(None);
    let id = running(&rig).await;
    let second = PlanGroupInput { paths: vec!["crates/store".into()], ..gated("Keep it", PlanGate::ChecksGreen) };
    recorded(&rig, plan(&id, vec![gated("Build it", PlanGate::ChecksGreen), second])).await;
    edited(&rig, &id, "crates/fleet/src/one.rs", 0).await;
    edited(&rig, &id, "crates/store/src/two.rs", 1).await;

    // A commit of another branch, or a merge from main, holds neither group's work: nothing closes.
    rig.fleet.gate_checked(id.as_str(), SHA, &names(&["docs/OPEN.md", "apps/pocket/src/main.ts"]), Ended::Passed).await;
    let groups = read(&rig, &id).await.plan.expect("a plan").groups;
    assert!(groups.iter().all(|group| group.gate_closed.is_none()), "a commit with none of a group's work closed its gate");

    // A commit with the second group's work closes the second, and the first stays open for its own.
    rig.fleet.gate_checked(id.as_str(), "2c611d5f00aa", &names(&["crates/store/src/two.rs"]), Ended::Passed).await;
    let groups = read(&rig, &id).await.plan.expect("a plan").groups;
    assert!(groups[0].gate_closed.is_none(), "the first group's gate closed on the second group's work");
    assert_eq!(groups[1].gate_closed.as_ref().map(|one| one.fact.as_str()), Some("Checks passed at 2c611d5"));
}
