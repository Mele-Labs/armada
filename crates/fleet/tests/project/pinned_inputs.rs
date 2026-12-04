//! A pinned command's inputs, place and asking, written before the code: **his values go into its line shell-quoted, and
//! a missing or off-choice one is refused; a pin whose placeholders and inputs disagree is refused when proposed; one
//! that runs in a branch copy runs in Fleet's own detached worktree at the branch's tip, even a branch a Job's slot has
//! checked out, and leaves the main checkout alone; one that
//! asks every run answers with its dry run until he confirms that exact line; and a changed pin asks again.**
//! `docs/practices/protocol/projects.md`, *Pinned commands*.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use api::ProjectBoards;
use ipc::{PinnedAsks, PinnedCommand, PinnedInput, PinnedPlace, RunPinnedCommand, WireValue};

use crate::board_proposals::{a_job_in_a_project, command, pin};
use fleet_support::agent_starts::{rig, Rig};
use fleet_support::projects::code_of;

fn git(at: &Path, args: &[&str]) -> String {
    let ran = Command::new("git")
        .arg("-C")
        .arg(at)
        .args(["-c", "user.name=a person", "-c", "user.email=a@person.invalid"])
        .args(args)
        .output()
        .expect("git on PATH");
    assert!(ran.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ran.stderr));
    String::from_utf8_lossy(&ran.stdout).trim().to_string()
}

/// The rig's checkout as a repository on `main` with one commit, and a branch `qa-ready` beside it.
fn a_repository(rig: &Rig) -> PathBuf {
    let root = rig.home.path().to_path_buf();
    git(&root, &["-c", "init.defaultBranch=main", "init", "--quiet"]);
    std::fs::write(root.join("README"), "the shop\n").expect("a file");
    git(&root, &["add", "README"]);
    git(&root, &["commit", "--quiet", "-m", "the shop"]);
    git(&root, &["branch", "qa-ready"]);
    root
}

fn input(name: &str, label: &str, choices: &[&str], default: Option<&str>) -> PinnedInput {
    PinnedInput { name: name.into(), label: label.into(), choices: choices.iter().map(|one| one.to_string()).collect(), default: default.map(str::to_string) }
}

fn values(given: &[(&str, &str)]) -> BTreeMap<String, String> {
    given.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect()
}

fn confirmed(given: &[(&str, &str)]) -> RunPinnedCommand {
    RunPinnedCommand { confirmed: true, inputs: values(given), ..RunPinnedCommand::default() }
}

/// `one` proposed by a Job of `project` and approved.
async fn pinned(rig: &Rig, project: &str, job: &ipc::SessionId, one: PinnedCommand) {
    let held = rig.fleet.propose_pinned_command(None, pin(job, one)).await.expect("held");
    Arc::clone(&rig.fleet).approve_board_proposal(project.to_string(), held.id).await.expect("approved");
}

/// The run's exit code once its record is written, and what it printed.
async fn finished(rig: &Rig, id: &str) -> (Option<i32>, Vec<String>) {
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let history = rig.fleet.checkout_rehearsal_history(rig.fleet.first()).await.expect("a history");
            if let Some(run) = history.runs.into_iter().find(|run| run.id == id) {
                let output = rig.fleet.checkout_rehearsal_output(id.to_string(), rig.fleet.first()).await.expect("its output");
                return (run.exit_code, output.lines.into_iter().filter(|line| !line.trim().is_empty()).collect());
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the run wrote its record")
}

async fn asks_first(rig: &Rig, project: &str) -> bool {
    rig.fleet.list_pinned_commands(project.to_string()).await.expect("listed").commands[0].asks_first
}

fn field(refusal: &api::Refusal, key: &str) -> Option<WireValue> {
    refusal.error().fields.get(key).cloned()
}

fn said(refusal: &api::Refusal) -> String {
    refusal.error().message.clone()
}

#[tokio::test]
async fn his_values_go_into_the_line_shell_quoted_and_a_missing_or_off_choice_value_is_refused() {
    let rig = rig(None);
    let root = a_repository(&rig);
    let (project, job) = a_job_in_a_project(&rig).await;
    let say = PinnedCommand {
        inputs: vec![input("who", "Who", &[], None), input("variant", "Variant", &["0", "10"], Some("0"))],
        ..command(&rig, "say", "printf %s|%s {who} {variant}")
    };
    pinned(&rig, &project, &job, say).await;

    let run = |inputs: RunPinnedCommand| Arc::clone(&rig.fleet).run_pinned_command(project.clone(), "say".into(), inputs);
    let refused = run(confirmed(&[("variant", "10")])).await.expect_err("no value for who");
    assert_eq!(said(&refused), "The pinned command Seed the shop needs a value for Who.");
    assert_eq!(code_of(refused), (422, "fleet.pinned_input_refused".to_string()));
    let refused = run(confirmed(&[("who", "me"), ("variant", "5")])).await.expect_err("off its choices");
    assert_eq!(said(&refused), "Variant takes 0, 10, and 5 is not one of them.");
    let refused = run(confirmed(&[("who", "me"), ("colour", "red")])).await.expect_err("no such input");
    assert_eq!(said(&refused), "The pinned command Seed the shop asks for no input colour.");

    let refused = run(RunPinnedCommand { inputs: values(&[("who", "it's me; rm README")]), ..RunPinnedCommand::default() }).await.expect_err("asks first");
    assert_eq!(field(&refused, "line"), Some(WireValue::Str(r#"printf %s|%s 'it'"'"'s me; rm README' 0"#.to_string())), "the line he is asked about has his values in");
    assert_eq!(code_of(refused), (409, "fleet.pinned_command_unconfirmed".to_string()));
    let underway = run(confirmed(&[("who", "it's me; rm README")])).await.expect("ran");
    assert_eq!(finished(&rig, &underway.id).await, (Some(0), vec!["it's me; rm README|0".to_string()]), "one word, the default taken for variant");
    assert!(root.join("README").is_file(), "nothing in the value ran");

    let asks = rig.fleet.list_pinned_commands(project.clone()).await.expect("listed").commands[0].asks_first;
    assert!(!asks, "confirmed once, it runs with other values without asking");
    let underway = run(RunPinnedCommand { inputs: values(&[("who", "you"), ("variant", "10")]), ..RunPinnedCommand::default() }).await.expect("ran");
    assert_eq!(finished(&rig, &underway.id).await, (Some(0), vec!["you|10".to_string()]));
}

#[tokio::test]
async fn a_pin_whose_placeholders_and_inputs_disagree_is_refused_when_proposed() {
    let rig = rig(None);
    let (_project, job) = a_job_in_a_project(&rig).await;

    let unnamed = PinnedCommand { inputs: vec![input("variant", "Variant", &[], None)], ..command(&rig, "deploy", "npm run deploy -- --to {target} --variant {variant}") };
    let refused = rig.fleet.propose_pinned_command(None, pin(&job, unnamed)).await.expect_err("{target} names no input");
    assert!(said(&refused).contains("{target} is in its line and no input is named target"), "{}", said(&refused));
    assert_eq!(code_of(refused).0, 422);

    let unused = PinnedCommand { inputs: vec![input("variant", "Variant", &[], None), input("branch", "Branch", &[], None)], ..command(&rig, "deploy", "npm run deploy -- --variant {variant}") };
    let refused = rig.fleet.propose_pinned_command(None, pin(&job, unused)).await.expect_err("branch is used nowhere");
    assert!(said(&refused).contains("the input branch is used nowhere"), "{}", said(&refused));

    let off = PinnedCommand { inputs: vec![input("variant", "Variant", &["0", "10"], Some("5"))], ..command(&rig, "deploy", "npm run deploy -- --variant {variant}") };
    let refused = rig.fleet.propose_pinned_command(None, pin(&job, off)).await.expect_err("a default off its choices");
    assert!(said(&refused).contains("defaults to 5"), "{}", said(&refused));

    let placeless = PinnedCommand {
        inputs: vec![input("variant", "Variant", &[], None)],
        runs_in: Some(PinnedPlace::BranchCopy { branch_input: "branch".into() }),
        ..command(&rig, "deploy", "npm run deploy -- --variant {variant}")
    };
    let refused = rig.fleet.propose_pinned_command(None, pin(&job, placeless)).await.expect_err("its branch names no input");
    assert!(said(&refused).contains("no input is named branch"), "{}", said(&refused));

    let shell_own = command(&rig, "say", "echo ${HOME} {not-a-placeholder}");
    rig.fleet.propose_pinned_command(None, pin(&job, shell_own)).await.expect("a plain pin's line is never read for placeholders");
}

#[tokio::test]
async fn a_branch_copy_pin_runs_in_fleets_own_worktree_at_the_branchs_tip_and_leaves_the_main_checkout_alone() {
    let rig = rig(None);
    let root = a_repository(&rig);
    // A Job's slot holds the branch, as it does while the Job works on it.
    let slot = root.join("slot-of-a-job");
    git(&root, &["worktree", "add", "--quiet", &slot.to_string_lossy(), "qa-ready"]);
    let (project, job) = a_job_in_a_project(&rig).await;
    let deploy = PinnedCommand {
        inputs: vec![input("branch", "Branch", &[], None), input("variant", "Variant", &["0", "10"], Some("0"))],
        runs_in: Some(PinnedPlace::BranchCopy { branch_input: "branch".into() }),
        ..command(&rig, "deploy", "git -c shop.variant={variant} log -1 --format=%s")
    };
    pinned(&rig, &project, &job, deploy).await;
    let run = |inputs: RunPinnedCommand| Arc::clone(&rig.fleet).run_pinned_command(project.clone(), "deploy".into(), inputs);
    let short = |at: &Path| git(at, &["rev-parse", "--short", "HEAD"]);

    let refused = run(RunPinnedCommand { inputs: values(&[("branch", "qa-ready")]), ..RunPinnedCommand::default() }).await.expect_err("asks first");
    assert_eq!(field(&refused, "commit"), Some(WireValue::Str(short(&slot))), "he is asked about the commit the branch is at");
    assert!(said(&refused).contains(&format!("in the copy of qa-ready at {}", short(&slot))), "{}", said(&refused));
    let underway = run(RunPinnedCommand { commit: Some(short(&slot)), ..confirmed(&[("branch", "qa-ready"), ("variant", "10")]) }).await.expect("a branch a slot holds still runs");
    assert_eq!(finished(&rig, &underway.id).await, (Some(0), vec!["the shop".to_string()]));
    let copies = root.join(".armada/branch-copies");
    let made: Vec<PathBuf> = std::fs::read_dir(&copies).expect("Fleet's copies").map(|one| one.expect("an entry").path()).collect();
    assert_eq!(made.len(), 1, "{made:?}");
    let copy = &made[0];
    assert_eq!(git(copy, &["rev-parse", "--abbrev-ref", "HEAD"]), "HEAD", "the copy holds no branch");
    assert_eq!(git(&root, &["rev-parse", "--abbrev-ref", "HEAD"]), "main", "the main checkout stays on its branch");
    assert_eq!(git(&root, &["status", "--porcelain", "--untracked-files=no"]), "", "and nothing in it changed");

    std::fs::write(slot.join("TIMER"), "the cart timer\n").expect("a file");
    git(&slot, &["add", "TIMER"]);
    git(&slot, &["commit", "--quiet", "-m", "the cart timer"]);
    std::fs::write(copy.join("README"), "changed in the copy\n").expect("a change");
    std::fs::write(copy.join("STRAY"), "left in the copy\n").expect("a stray file");
    let stale = RunPinnedCommand { commit: Some("0000000".into()), ..confirmed(&[("branch", "qa-ready")]) };
    let underway = run(stale).await.expect("confirmed once, it asks no more, and the commit is not read");
    assert_eq!(finished(&rig, &underway.id).await, (Some(0), vec!["the cart timer".to_string()]), "the second run sees the commit made after the first");
    assert_eq!(short(copy), short(&slot));
    assert_eq!(std::fs::read_to_string(copy.join("README")).expect("its README"), "the shop\n", "the copy is put back as the commit has it");
    assert!(!copy.join("STRAY").exists());
    assert_eq!(std::fs::read_dir(&copies).expect("Fleet's copies").count(), 1, "the copy is used again");

    let underway = run(confirmed(&[("branch", "main")])).await.expect("main, held by the main checkout, runs too");
    assert_eq!(finished(&rig, &underway.id).await.0, Some(0));
    let refused = run(confirmed(&[("branch", "--force")])).await.expect_err("not a branch name");
    assert_eq!(code_of(refused).1, "fleet.branch_copy_refused");
    let refused = run(confirmed(&[("branch", "only-on-origin")])).await.expect_err("no origin to fetch it from");
    assert_eq!(code_of(refused.clone()).1, "fleet.branch_copy_refused");
    assert!(said(&refused).contains("origin"), "git's own sentence: {}", said(&refused));

    // A branch the repository has no ref for is fetched from origin.
    let upstream = root.join("upstream-of-the-shop");
    git(&root, &["clone", "--quiet", &root.to_string_lossy(), &upstream.to_string_lossy()]);
    git(&upstream, &["checkout", "--quiet", "-b", "only-on-origin"]);
    git(&upstream, &["commit", "--quiet", "--allow-empty", "-m", "the gift wrap"]);
    git(&root, &["remote", "add", "origin", &upstream.to_string_lossy()]);
    let underway = run(confirmed(&[("branch", "only-on-origin")])).await.expect("fetched and run");
    assert_eq!(finished(&rig, &underway.id).await, (Some(0), vec!["the gift wrap".to_string()]));
}

#[tokio::test]
async fn a_yes_to_a_commit_the_branch_has_moved_past_asks_again() {
    let rig = rig(None);
    let root = a_repository(&rig);
    let (project, job) = a_job_in_a_project(&rig).await;
    let deploy = PinnedCommand {
        inputs: vec![input("branch", "Branch", &[], None)],
        runs_in: Some(PinnedPlace::BranchCopy { branch_input: "branch".into() }),
        asks: Some(PinnedAsks::EveryRun),
        ..command(&rig, "deploy", "git log -1 --format=%s {branch}")
    };
    pinned(&rig, &project, &job, deploy).await;
    let run = |inputs: RunPinnedCommand| Arc::clone(&rig.fleet).run_pinned_command(project.clone(), "deploy".into(), inputs);
    let line = "git log -1 --format=%s qa-ready".to_string();

    let refused = run(RunPinnedCommand { inputs: values(&[("branch", "qa-ready")]), ..RunPinnedCommand::default() }).await.expect_err("asks");
    let Some(WireValue::Str(shown)) = field(&refused, "commit") else { panic!("a commit: {refused:?}") };
    git(&root, &["commit", "--quiet", "--allow-empty", "-m", "moved on"]);
    git(&root, &["branch", "--force", "qa-ready", "HEAD"]);
    let refused = run(RunPinnedCommand { line: Some(line.clone()), commit: Some(shown), ..confirmed(&[("branch", "qa-ready")]) }).await.expect_err("the branch moved");
    assert_eq!(code_of(refused.clone()), (409, "fleet.pinned_command_unconfirmed".to_string()));
    let Some(WireValue::Str(now)) = field(&refused, "commit") else { panic!("a commit: {refused:?}") };
    let underway = run(RunPinnedCommand { line: Some(line), commit: Some(now), ..confirmed(&[("branch", "qa-ready")]) }).await.expect("ran");
    assert_eq!(finished(&rig, &underway.id).await, (Some(0), vec!["moved on".to_string()]));
}

#[tokio::test]
async fn a_pin_that_asks_every_run_answers_with_its_dry_run_until_that_exact_line_is_confirmed() {
    let rig = rig(None);
    a_repository(&rig);
    let (project, job) = a_job_in_a_project(&rig).await;
    let pull = PinnedCommand {
        inputs: vec![input("source", "Source", &["orders", "carts"], Some("orders"))],
        asks: Some(PinnedAsks::EveryRun),
        dry_run: Some("echo would copy {source}".into()),
        ..command(&rig, "pull", "echo copied {source}")
    };
    pinned(&rig, &project, &job, pull).await;
    let run = |inputs: RunPinnedCommand| Arc::clone(&rig.fleet).run_pinned_command(project.clone(), "pull".into(), inputs);
    let line = |source: &str| format!("echo copied {source}");

    let refused = run(RunPinnedCommand { inputs: values(&[("source", "carts")]), ..RunPinnedCommand::default() }).await.expect_err("asks");
    assert_eq!(field(&refused, "line"), Some(WireValue::Str(line("carts"))));
    assert_eq!(field(&refused, "dry_run"), Some(WireValue::Str("would copy carts\n".into())), "the dry run ran with his values");
    assert_eq!(field(&refused, "dry_run_exit"), Some(WireValue::Int(0)));
    assert_eq!(said(&refused), "The pinned command Seed the shop runs `echo copied carts`, and it asks before every run.");
    assert_eq!(code_of(refused), (409, "fleet.pinned_command_unconfirmed".to_string()));
    let history = rig.fleet.checkout_rehearsal_history(rig.fleet.first()).await.expect("a history");
    assert!(history.runs.is_empty(), "the line itself did not run");

    let refused = run(confirmed(&[("source", "carts")])).await.expect_err("a yes to no line");
    assert_eq!(code_of(refused).0, 409);
    let refused = run(RunPinnedCommand { line: Some(line("orders")), ..confirmed(&[("source", "carts")]) }).await.expect_err("a yes to other values");
    assert_eq!(code_of(refused).0, 409);
    let underway = run(RunPinnedCommand { line: Some(line("carts")), ..confirmed(&[("source", "carts")]) }).await.expect("ran");
    assert_eq!(finished(&rig, &underway.id).await, (Some(0), vec!["copied carts".to_string()]));

    let listed = rig.fleet.list_pinned_commands(project.clone()).await.expect("listed");
    assert!(listed.commands[0].asks_first, "nothing is kept between runs");
    let refused = run(RunPinnedCommand::default()).await.expect_err("asks again");
    assert_eq!(field(&refused, "line"), Some(WireValue::Str(line("orders"))), "the default taken");
}

#[tokio::test]
async fn a_changed_pin_asks_again_where_only_its_inputs_place_asking_or_dry_run_changed() {
    let rig = rig(None);
    a_repository(&rig);
    let (project, job) = a_job_in_a_project(&rig).await;
    let say = PinnedCommand { inputs: vec![input("who", "Who", &[], Some("me"))], ..command(&rig, "say", "echo {who}") };
    pinned(&rig, &project, &job, say.clone()).await;
    let underway = Arc::clone(&rig.fleet).run_pinned_command(project.clone(), "say".into(), confirmed(&[])).await.expect("ran");
    finished(&rig, &underway.id).await;
    assert!(!asks_first(&rig, &project).await);

    let other_default = PinnedCommand { inputs: vec![input("who", "Who", &[], Some("you"))], ..say.clone() };
    pinned(&rig, &project, &job, other_default.clone()).await;
    assert!(asks_first(&rig, &project).await, "the line is the same and its default is not");
    let underway = Arc::clone(&rig.fleet).run_pinned_command(project.clone(), "say".into(), confirmed(&[])).await.expect("ran");
    finished(&rig, &underway.id).await;

    let with_dry_run = PinnedCommand { dry_run: Some("echo would say {who}".into()), ..other_default };
    pinned(&rig, &project, &job, with_dry_run).await;
    assert!(asks_first(&rig, &project).await, "a dry run added asks again");
}
