//! A pull request Fleet has not seen, in a repository whose project names review tools: **due once, naming the tools the
//! repository defines**, and a press starts a review run for each. It is asked as Fleet's own row of To review
//! (`fleet::fleet_asks`). `docs/practices/protocol/projects.md`, *Review on a new pull request*.

use std::path::Path;
use std::time::Duration;

use adapter_traits::{FromOutside, OpenPull, PullRequestFacts, PullRequestStanding};
use api::{PullRequestPanel, Sessions};
use ipc::{AnswerFleetAsk, FleetAskKind, NeedsYouAct};

use crate::pull_request_panel::a_page;
use crate::review_runs::HEAD;
use fleet_support::session_host::{rig_quiet_after, Rig};
use fleet::test_support::tmp::TempDir;

fn opened(number: u64, draft_by: &str) -> OpenPull {
    OpenPull {
        number,
        title: FromOutside::verbatim(format!("Pull request {number}")),
        branch: FromOutside::verbatim(format!("feature/{number}")),
        url: FromOutside::verbatim(format!("https://forge.invalid/armada/pull/{number}")),
        author: Some(FromOutside::verbatim(draft_by)),
        ci: None,
        head: None,
        failing: Vec::new(),
        auto_merge: false,
        facts: Default::default(),
    }
}

/// A rig whose project names `names` and whose repository defines `defined`.
async fn rig_naming(names: &str, defined: &[&str]) -> Rig {
    let home = TempDir::new();
    let kept = home.path().to_path_buf();
    let rig = rig_quiet_after(home, Duration::from_secs(600), |_| {});
    for id in defined {
        let tools = Path::new(&rig.root).join(".armada/review-tools");
        std::fs::create_dir_all(&tools).expect("a folder");
        std::fs::write(tools.join(format!("{id}.md")), format!("---\nkind: tool\nname: {id}\n---\nRead it for {id} problems.\n")).expect("a tool");
    }
    if !names.is_empty() {
        let at = kept.join("kit/projects/mine.yml");
        std::fs::create_dir_all(at.parent().expect("a folder")).expect("its folder");
        let values = format!("values:\n  review_on_new_pr: [{names}]\n");
        std::fs::write(at, format!("version: 2\nproject_id: mine\nname: Mine\nmembers:\n  - repository: {}\n{values}", rig.manifest.as_str())).expect("a project");
        rig.fleet.projects_reload().await;
    }
    rig
}

async fn look(rig: &Rig, numbers: &[u64]) {
    rig.fleet.fake_vcs().main_ci.pulls_are(Some(numbers.iter().map(|n| opened(*n, "teammate")).collect()));
    let served = rig.fleet.repositories().served().remove(0);
    assert!(rig.fleet.notice_pulls(&served).await, "the listing answered");
}

/// What is due of the open pull requests `numbers`, as `(number, tools)`, each number kept seen.
async fn due(rig: &Rig, numbers: &[u64]) -> Vec<(u64, Vec<String>)> {
    let served = rig.fleet.repositories().served().remove(0);
    rig.fleet.reviews_due(&served, numbers).await.into_iter().map(|one| (one.number, one.tools)).collect()
}

fn tools(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[tokio::test]
async fn a_pull_request_not_seen_before_is_due_once_naming_its_tools() {
    let rig = rig_naming("security, style", &["security", "style"]).await;
    assert!(due(&rig, &[7]).await.is_empty(), "what was open at the first look is not new");

    assert_eq!(due(&rig, &[7, 8]).await, [(8, tools(&["security", "style"]))]);
    assert!(due(&rig, &[7, 8]).await.is_empty(), "due once");
}

#[tokio::test]
async fn a_look_keeps_every_number_seen() {
    let rig = rig_naming("security", &["security"]).await;
    look(&rig, &[7]).await;
    look(&rig, &[7, 8]).await;

    assert!(due(&rig, &[7, 8]).await.is_empty(), "the look kept 8 seen");
}

/// What the forge says of pull request 8, so a run can start on it.
fn pull_eight_answers(rig: &Rig) {
    rig.fleet.fake_vcs().now_pull_request(Some(PullRequestFacts {
        merge_state: adapter_traits::MergeState::Unknown,
        standing: PullRequestStanding::Open,
        branch: "feature/8".into(),
        base: "main".into(),
        auto_merge: false,
        title: "Pull request 8".into(),
        url: "https://forge.invalid/armada/pull/8".into(),
        body: None,
        closes: Vec::new(),
    }));
    rig.fleet.fake_vcs().now_pull_request_page(Some(a_page()));
    rig.fleet.fake_vcs().reading_pull_requests_at(HEAD);
}

#[tokio::test]
async fn a_press_starts_one_review_run_for_each_tool() {
    let rig = rig_naming("security, style", &["security", "style"]).await;
    pull_eight_answers(&rig);

    rig.fleet.review_run_pressed(rig.manifest.as_str(), 8).await.expect("pressed");

    let runs = rig.fleet.get_review_runs(rig.manifest.clone(), 8).await.expect("read").runs;
    let mut names: Vec<_> = runs.iter().map(|run| run.name.as_str()).collect();
    names.sort();
    assert_eq!(names, ["security", "style"]);
}

#[tokio::test]
async fn no_setting_makes_nothing_due() {
    let rig = rig_naming("", &["security"]).await;
    due(&rig, &[7]).await;

    assert!(due(&rig, &[7, 8]).await.is_empty());
}

#[tokio::test]
async fn only_tools_the_repository_defines_are_due() {
    let rig = rig_naming("security, ghost", &["security"]).await;
    due(&rig, &[7]).await;
    assert_eq!(due(&rig, &[7, 8]).await, [(8, tools(&["security"]))]);

    let none = rig_naming("ghost", &["security"]).await;
    due(&none, &[7]).await;
    assert!(due(&none, &[7, 8]).await.is_empty(), "a tool nobody defined is not due");
}

#[tokio::test]
async fn a_new_pull_request_is_a_row_of_to_review_whose_run_review_starts_the_runs_and_puts_it_away() {
    let rig = rig_naming("security, style", &["security", "style"]).await;
    look(&rig, &[7]).await;
    look(&rig, &[7, 8]).await;
    look(&rig, &[7, 8]).await;

    let listed = rig.fleet.list_to_review(None).await.expect("listed").fleet;
    assert_eq!(listed.len(), 1, "asked once, and not of what was open at the first look");
    let ask = &listed[0];
    assert_eq!((ask.kind, ask.row.text.as_str(), ask.project.as_deref()), (FleetAskKind::NewPullRequest, "New pull request #8", Some("mine")));
    assert_eq!(ask.why, "Run review starts security, style on it.");
    let NeedsYouAct::Answer { options, other: false } = &ask.row.act else { panic!("a row with choices: {:?}", ask.row.act) };
    assert_eq!(options.iter().map(|one| one.label.as_str()).collect::<Vec<_>>(), ["Run review", "Not now"]);

    pull_eight_answers(&rig);
    rig.fleet.fleet_ask_answered(AnswerFleetAsk { id: ask.row.id.clone(), choice: 0 }).await.expect("pressed");
    assert_eq!(rig.fleet.get_review_runs(rig.manifest.clone(), 8).await.expect("read").runs.len(), 2, "a run for each tool");
    assert!(rig.fleet.list_to_review(None).await.expect("listed").fleet.is_empty(), "his pick puts it away");
    let again = rig.fleet.fleet_ask_answered(AnswerFleetAsk { id: ask.row.id.clone(), choice: 0 }).await;
    assert!(again.is_err(), "a second pick finds nothing standing");
}

/// The project's rule sets `tools` (each a YAML tool) on: Kit's rules folder, which applies to every repository.
fn rule_offering(rig: &Rig, tools: &str) {
    let folder = Path::new(&rig.fleet.host().kit_home).join("rules");
    std::fs::create_dir_all(&folder).expect("a folder");
    let rule = format!("version: 1\nrule_id: review_my_prs\nname: Review my PRs\nwhen: {{ job: pull_request_opened }}\ndo:\n  - run_review_tools:\n      tools:\n{tools}");
    std::fs::write(folder.join("review_my_prs.yml"), rule).expect("a rule file");
}

#[tokio::test]
async fn a_tool_on_others_is_offered_on_a_teammates_pull_request_and_runs_nothing_by_itself() {
    let rig = rig_naming("", &["security", "style"]).await;
    rule_offering(&rig, "        - { id: security, on: [others] }\n        - { id: style, on: [others], off: true }\n");
    look(&rig, &[7]).await;
    look(&rig, &[7, 8]).await;

    let listed = rig.fleet.list_to_review(None).await.expect("listed").fleet;
    assert_eq!(listed.len(), 1);
    assert_eq!((listed[0].row.text.as_str(), listed[0].why.as_str()), ("New pull request #8", "Run review starts security on it."), "style is off");
    assert!(rig.fleet.get_review_runs(rig.manifest.clone(), 8).await.expect("read").runs.is_empty(), "offered, never run by itself");
}

#[tokio::test]
async fn a_pull_request_a_job_holds_is_offered_nothing() {
    let rig = rig_naming("", &["security"]).await;
    rule_offering(&rig, "        - { id: security, on: [others] }\n");
    due(&rig, &[7]).await;
    let now = rig.fleet.now().as_str().to_string();
    let held = store::KeptAttachment {
        holder: store::Holder::session("a-job"),
        kind: "pr".into(),
        manifest_id: rig.manifest.as_str().into(),
        target: "8".into(),
        state: store::AttachmentState::Standing,
        detail: Default::default(),
        since: now.clone(),
        changed_at: now,
    };
    rig.fleet.store().lock().await.attach(&held, false).expect("kept");

    assert_eq!(due(&rig, &[7, 8, 9]).await, [(9, tools(&["security"]))], "the Job's own 8 is not offered");
}

#[tokio::test]
async fn the_rules_others_and_the_projects_review_on_new_pr_are_offered_together() {
    let rig = rig_naming("style, security", &["security", "style"]).await;
    rule_offering(&rig, "        - { id: security, on: [opened, others] }\n");
    due(&rig, &[7]).await;

    assert_eq!(due(&rig, &[7, 8]).await, [(8, tools(&["security", "style"]))], "each once, the rule's first");
}
