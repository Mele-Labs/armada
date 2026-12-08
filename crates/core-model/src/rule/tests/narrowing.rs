//! What narrows a review tool, and the rule that runs none until a file says so.

use super::*;
use crate::rule::{Act, ActKind, AutonomyDefaults, Engine, JobEvent, JobFacts, Narrowing, Occurrence, RanOnce, ReviewToolPick, ReviewTrigger, When};

fn narrowing(workflows: &[&str], paths: &[&str], features: &[&str]) -> Narrowing {
    let all = |said: &[&str]| said.iter().map(|one| words(one)).collect();
    Narrowing { workflows: all(workflows), paths: all(paths), features: all(features) }
}

#[test]
fn an_empty_narrowing_admits_every_job() {
    let always = Narrowing::default();
    assert!(always.admits(None, &[], &[]));
    assert!(always.admits(Some("bug"), &["a/b.rs"], &["billing"]));
}

#[test]
fn within_a_list_any_entry_matches_and_across_lists_all_must() {
    let only = narrowing(&["feature", "bug"], &["src/billing/**"], &["billing"]);
    assert!(only.admits(Some("bug"), &["README.md", "src/billing/a.rs"], &["billing", "auth"]));
    assert!(!only.admits(Some("docs"), &["src/billing/a.rs"], &["billing"]), "wrong workflow");
    assert!(!only.admits(None, &["src/billing/a.rs"], &["billing"]), "a Job on no workflow is on none named");
    assert!(!only.admits(Some("bug"), &["src/auth/a.rs"], &["billing"]), "no path matches");
    assert!(!only.admits(Some("bug"), &["src/billing/a.rs"], &["auth"]), "no feature matches");
    assert!(!only.admits(Some("bug"), &[], &["billing"]), "nothing changed");
}

#[test]
fn a_list_left_empty_does_not_narrow() {
    let by_path = narrowing(&[], &["docs/*.md"], &[]);
    assert!(by_path.admits(None, &["docs/a.md"], &[]));
    assert!(!by_path.admits(None, &["docs/deep/a.md"], &[]), "`*` stays in one directory");
}

#[test]
fn paths_read_as_a_gitignore_reads_them() {
    let matches = |glob: &str, path: &str| narrowing(&[], &[glob], &[]).admits(None, &[path], &[]);
    assert!(matches("src/billing/**", "src/billing/a/b.rs"));
    assert!(!matches("src/billing/**", "src/billingx/a.rs"));
    assert!(matches("**/*.rs", "a.rs"), "`**/` matches no directory");
    assert!(matches("**/*.rs", "a/b/c.rs"));
    assert!(!matches("**/*.rs", "a/b/c.ts"));
    assert!(matches("crates/*/Cargo.toml", "crates/ipc/Cargo.toml"));
    assert!(!matches("crates/*/Cargo.toml", "crates/ipc/src/Cargo.toml"));
    assert!(matches("Cargo.lock", "Cargo.lock"));
    assert!(!matches("Cargo.lock", "xCargo.lock"));
    assert!(matches("*.md", "docs/a.md"), "a line with no slash matches at any depth");
    assert!(matches("db/migrations/", "db/migrations/0042.sql"), "a directory picks what is under it");
    assert!(!narrowing(&[], &["db/migrations/", "!db/migrations/README.md"], &[]).admits(None, &["db/migrations/README.md"], &[]));
}

#[test]
fn a_rule_that_does_not_run_review_tools_plans_none_when_a_pull_request_opens() {
    let after_a_pull_request = parts("after", When::Job(JobEvent::PullRequestOpened), vec![Act::Wake]);
    let rules = [rule(after_a_pull_request)];
    let defaults = AutonomyDefaults::new();
    let planned = Engine::new(&rules, &defaults).plan(
        &Occurrence::job(JobEvent::PullRequestOpened, "t1"),
        &HeldInstances::new(),
        &JobFacts::default(),
        &mut RanOnce::new(),
    );
    assert_eq!(planned.len(), 1);
    assert!(planned.iter().all(|one| one.act().kind() != ActKind::RunReviewTools), "no review act without a rule that says so");
}

#[test]
fn a_rule_that_runs_review_tools_plans_the_act_and_it_acts() {
    let run = Act::RunReviewTools { tools: vec![ReviewToolPick::new(words("risks"), Narrowing::default())], cap_cents: None };
    let rules = [rule(parts("review", When::Job(JobEvent::PullRequestOpened), vec![run]))];
    let defaults = AutonomyDefaults::new();
    let planned = Engine::new(&rules, &defaults).plan(
        &Occurrence::job(JobEvent::PullRequestOpened, "t1"),
        &HeldInstances::new(),
        &JobFacts::default(),
        &mut RanOnce::new(),
    );
    assert_eq!(planned.len(), 1);
    assert_eq!(planned[0].act().kind(), ActKind::RunReviewTools);
    assert_eq!(ActKind::RunReviewTools.as_wire(), "run_review_tools");
    assert_eq!(ActKind::from_wire("run_review_tools"), Some(ActKind::RunReviewTools));
}

#[test]
fn a_pick_that_says_nothing_more_runs_when_opened_and_advises() {
    let pick = ReviewToolPick::new(words("risks"), Narrowing::default());
    assert_eq!((pick.on, pick.blocking), (vec![ReviewTrigger::Opened], false));
    for one in ReviewTrigger::ALL {
        assert_eq!(ReviewTrigger::from_wire(one.as_wire()), Some(one));
    }
    assert_eq!(ReviewTrigger::from_wire("merged"), None);
}
