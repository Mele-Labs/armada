//! The pre-PR Checks run for an agent that goes to open a pull request, and what it is told.

use checks_runner::CheckWidth;

use fleet::session_host::pre_pr::{ran as ran_with, ran_in as ran_in_with, Bounds, ToRun};

async fn ran(checks: Vec<ToRun>) -> ipc::PrePrChecked {
    ran_with(checks, Bounds::SHIPPED).await
}

async fn ran_in(slot: std::path::PathBuf, checks: Vec<ToRun>) -> ipc::PrePrChecked {
    ran_in_with(slot, checks, Bounds::SHIPPED).await
}

fn check(name: &str, run: &str, expect: i64) -> ToRun {
    ToRun { name: name.to_string(), run: run.to_string(), dir: std::env::temp_dir(), expect, width: CheckWidth::of(1) }
}

/// **A Check's `${width}` is filled before it runs**, as at a gate: nextest refuses a bare
/// `--test-threads ${width}`, and so did every pull request reaching a Check that wrote one.
#[tokio::test]
async fn a_checks_width_is_filled_before_it_runs() {
    let mut wide = check("crates/bridge-native:test", "test \"${width}\" = 3", 0);
    wide.width = CheckWidth::of(3);
    let answered = ran(vec![wide]).await;
    assert!(answered.passed, "{}", answered.says);
}

#[tokio::test]
async fn checks_that_pass_say_nothing_and_let_the_pull_request_open() {
    let answered = ran(vec![check("format_check", "true", 0)]).await;
    assert!(answered.passed);
    assert_eq!(answered.says, "");
    assert_eq!(answered.checks.len(), 1);
}

/// **The agent is told which Check failed and what it printed**, and a Check after the failing one
/// still runs so both are in one answer.
#[tokio::test]
async fn a_failing_check_is_named_with_its_log_tail_and_the_rest_still_run() {
    let answered = ran(vec![
        check("apps/desktop:format_check", "ls /armada-no-such-dir-a", 0),
        check("lint", "true", 0),
        check("typecheck", "ls /armada-no-such-dir-b", 0),
    ])
    .await;
    assert!(!answered.passed);
    assert!(answered.says.contains("apps/desktop:format_check failed:"), "{}", answered.says);
    assert!(answered.says.contains("armada-no-such-dir-a"), "{}", answered.says);
    assert!(answered.says.contains("typecheck failed:"), "{}", answered.says);
    assert!(answered.says.contains("armada-no-such-dir-b"), "{}", answered.says);
    assert!(!answered.says.contains("lint failed"), "{}", answered.says);
    assert_eq!(answered.checks.iter().map(|one| one.passed).collect::<Vec<_>>(), [false, true, false]);
}

/// A Check that expects a non-zero exit passes on it, as at a gate.
#[tokio::test]
async fn the_exit_a_check_expects_is_the_one_that_passes() {
    let answered = ran(vec![check("expects_one", "false", 1)]).await;
    assert!(answered.passed, "{}", answered.says);
}

/// A Check that cannot start has not passed.
#[tokio::test]
async fn a_check_that_never_ran_has_not_passed() {
    let answered = ran(vec![check("missing", "armada-no-such-program-here", 0)]).await;
    assert!(!answered.passed);
}

#[tokio::test]
async fn no_check_reached_is_a_pass() {
    assert!(ran(Vec::new()).await.passed);
}

fn git(root: &std::path::Path, args: &[&str]) {
    let done = std::process::Command::new("git")
        .args(["-c", "user.name=armada", "-c", "user.email=armada@example.invalid"])
        .args(args)
        .current_dir(root)
        .output()
        .expect("git runs");
    assert!(done.status.success(), "{args:?}: {}", String::from_utf8_lossy(&done.stderr));
}

fn repo() -> fleet::test_support::tmp::TempDir {
    let slot = fleet::test_support::tmp::TempDir::new();
    git(slot.path(), &["init", "-q", "-b", "main"]);
    std::fs::write(slot.path().join("a.ts"), "x\n").unwrap();
    std::fs::write(slot.path().join(".gitignore"), "ignored.log\n").unwrap();
    git(slot.path(), &["add", "."]);
    git(slot.path(), &["commit", "-q", "-m", "first"]);
    slot
}

/// **A formatted file the agent did not commit would pass the Check and miss the pull request**, so
/// no Check runs and the agent is told which paths to commit.
#[tokio::test]
async fn uncommitted_changes_hold_the_checks_and_name_the_paths() {
    let slot = repo();
    std::fs::write(slot.path().join("a.ts"), "formatted\n").unwrap();
    std::fs::write(slot.path().join("new.ts"), "new\n").unwrap();
    let marker = slot.path().join("ran-marker");
    let touch = format!("touch {}", marker.display());
    let answered = ran_in(slot.path().to_path_buf(), vec![check("format_check", &touch, 0)]).await;

    assert!(!answered.passed);
    assert!(answered.checks.is_empty());
    assert!(answered.says.contains("Commit"), "{}", answered.says);
    assert!(answered.says.contains("a.ts") && answered.says.contains("new.ts"), "{}", answered.says);
    assert!(!marker.exists(), "no Check runs on a dirty slot");
}

#[tokio::test]
async fn no_more_than_ten_dirty_paths_are_listed() {
    let slot = repo();
    for n in 0..13 {
        std::fs::write(slot.path().join(format!("f{n:02}.ts")), "x\n").unwrap();
    }
    let answered = ran_in(slot.path().to_path_buf(), vec![check("lint", "true", 0)]).await;

    assert_eq!(answered.says.matches(".ts\n").count(), 10, "{}", answered.says);
    assert!(answered.says.contains("and 3 more"), "{}", answered.says);
}

#[tokio::test]
async fn a_committed_slot_runs_its_checks_and_an_ignored_file_does_not_hold_them() {
    let slot = repo();
    std::fs::write(slot.path().join("ignored.log"), "noise\n").unwrap();
    let answered = ran_in(slot.path().to_path_buf(), vec![check("lint", "true", 0)]).await;

    assert!(answered.passed, "{}", answered.says);
    assert_eq!(answered.checks.len(), 1);
}

/// With no Check reached there is nothing the uncommitted files could slip past.
#[tokio::test]
async fn a_dirty_slot_with_no_check_reached_still_passes() {
    let slot = repo();
    std::fs::write(slot.path().join("a.ts"), "changed\n").unwrap();

    assert!(ran_in(slot.path().to_path_buf(), Vec::new()).await.passed);
}

/// `timeouts.prePrCheckSeconds` and `limits.prePrTailLines` as settings.json holds them reach what a Check
/// is held to: the lines of a hundred a failing Check is read from are the last ten, not the last forty.
#[tokio::test]
async fn a_check_is_held_to_the_budget_and_the_tail_the_settings_say() {
    let home = fleet::test_support::tmp::TempDir::new();
    let file = fleet_support::settings_json::settings_file_in(&home);
    std::fs::write(&file, r#"{"timeouts.prePrCheckSeconds": 300, "limits.prePrTailLines": 10}"#).unwrap();
    let settings = fleet::settings::MachineSettings::at(file, fleet_support::settings_json::supplied(), config::settings::Env::none());
    let bounds = Bounds::now(&settings.now());
    assert_eq!((bounds.budget, bounds.tail_lines), (std::time::Duration::from_secs(300), 10));

    let answered = ran_with(vec![check("loud", "seq 1 100", 1)], bounds).await;
    assert!(answered.says.contains("91\n92"), "{}", answered.says);
    assert!(!answered.says.contains("90\n91"), "the eleventh line from the end is not told: {}", answered.says);
    let shipped = ran(vec![check("loud", "seq 1 100", 1)]).await;
    assert!(shipped.says.contains("90\n91"), "forty lines are told where nothing is saved: {}", shipped.says);
}

/// Bounds whose whole answer lasts `whole`, each Check still given the shipped budget.
fn lasting(whole: std::time::Duration) -> Bounds {
    Bounds { whole, ..Bounds::SHIPPED }
}

/// **The answer comes within its whole time, however long the Checks would take**: the hook stops
/// waiting soon after, and could then only say Fleet did not answer. A Check the time cut short is
/// unrun, not failed, so a pull request whose other Checks passed opens on its second try.
#[tokio::test]
async fn a_check_the_whole_time_cuts_short_is_unrun_and_named() {
    let started = std::time::Instant::now();
    let answered = ran_with(
        vec![check("quick", "true", 0), check("slow", "sleep 30", 0), check("after", "true", 0)],
        lasting(std::time::Duration::from_secs(2)),
    )
    .await;

    assert!(started.elapsed() < std::time::Duration::from_secs(10), "answered after {:?}", started.elapsed());
    assert!(answered.passed, "every Check that ran passed: {answered:?}");
    assert_eq!(answered.checks.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), ["quick"]);
    assert_eq!(answered.unrun, ["slow", "after"]);
    assert!(answered.says.contains("did not all run"), "{}", answered.says);
    assert!(answered.says.contains("slow, after"), "{}", answered.says);
    assert!(answered.says.contains("gh pr create again"), "{}", answered.says);
}

/// A Check that fails is still told as failed beside the ones the time never reached.
#[tokio::test]
async fn a_failure_is_told_with_what_the_time_never_reached() {
    let answered = ran_with(
        vec![check("broken", "false", 0), check("slow", "sleep 30", 0)],
        lasting(std::time::Duration::from_secs(2)),
    )
    .await;

    assert!(!answered.passed);
    assert_eq!(answered.unrun, ["slow"]);
    assert!(answered.says.contains("broken failed"), "{}", answered.says);
    assert!(answered.says.contains("Not run"), "{}", answered.says);
}

/// **A Check's own budget still fails it**: one that runs past what it is given, with time left in the
/// answer, has failed as before, and is not set aside as unrun.
#[tokio::test]
async fn a_check_past_its_own_budget_still_fails() {
    let bounds = Bounds { budget: std::time::Duration::from_secs(1), ..Bounds::SHIPPED };
    let answered = ran_with(vec![check("slow", "sleep 30", 0)], bounds).await;

    assert!(!answered.passed);
    assert!(answered.unrun.is_empty(), "{answered:?}");
    assert!(answered.says.contains("timed out after 1s"), "{}", answered.says);
}

/// A slot of the Job at `at`, on a branch that changed `a.ts` since `main`, its lease the Job's.
fn held_slot(at: &str, id: &ipc::SessionId) -> std::path::PathBuf {
    use fleet_support::native_walk::git;
    let slot = std::path::PathBuf::from(at);
    std::fs::create_dir_all(&slot).expect("a slot");
    std::fs::write(format!("{at}.lease"), format!("branch sessions/own\nholder job {}\nsince 1\n", id.as_str())).expect("a lease record");
    git(&slot, &["init", "--quiet", "-b", "main"]);
    std::fs::write(slot.join("a.ts"), "x\n").unwrap();
    git(&slot, &["add", "."]);
    git(&slot, &["commit", "--quiet", "-m", "base"]);
    git(&slot, &["checkout", "--quiet", "-b", "sessions/own"]);
    std::fs::write(slot.join("a.ts"), "changed\n").unwrap();
    git(&slot, &["commit", "--quiet", "-am", "the change"]);
    slot
}

/// 4 Dec 2026: a Job holding two slots opened a clean, committed pull request from its second, and was told
/// to commit files that were only in its first, the one its row names. **The slot checked is the one
/// `gh pr create` runs in**, and the first only where the hook did not say.
#[tokio::test]
async fn the_checks_read_the_held_slot_the_pull_request_is_opened_from() {
    let manifest = "version: 1\nid: 01FIXTUREMANIFEST\nchecks:\n  lint:\n    run: \"true\"\n    runs_at: pre_pr\n";
    let (rig, id) = fleet_support::session_gate::in_its_slot_fitted(&fleet_support::peer::Placing::nothing(), |fittings| {
        fittings.starting_in.as_mut().expect("a served repository").manifest =
            config::Manifest::parse(std::path::Path::new("armada.yml"), manifest).expect("a manifest");
    })
    .await;
    let mut hosting = rig.fleet.store().lock().await.hosting(id.as_str()).expect("read").expect("hosted");
    hosting.lease_slot = Some(1);
    rig.fleet.store().lock().await.keep_hosting(&hosting).expect("kept");
    let first = held_slot(&adapter_traits::slot_path(&rig.root, 1), &id);
    std::fs::write(first.join("uncommitted.ts"), "only here\n").unwrap();
    let second = held_slot(&adapter_traits::slot_path(&rig.root, 2), &id);
    std::fs::create_dir_all(second.join("crates")).unwrap();
    let asked = |dir: Option<&std::path::Path>| ipc::CheckBeforePr {
        session_id: Some(id.clone()),
        dir: dir.map(|dir| dir.display().to_string()),
    };

    let from_second = rig.fleet.pre_pr_checked(None, asked(Some(&second.join("crates")))).await.expect("answered");
    let unsaid = rig.fleet.pre_pr_checked(None, asked(None)).await.expect("answered");

    assert!(from_second.passed, "{}", from_second.says);
    assert_eq!(from_second.checks.len(), 1, "the second slot's Check ran");
    assert!(!unsaid.passed && unsaid.says.contains("uncommitted.ts"), "{}", unsaid.says);
}
