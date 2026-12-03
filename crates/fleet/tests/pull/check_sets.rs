//! The review tools a rule runs on a Job's pull request when it opens: which tools start, the one word the Job is told
//! when the last ends, what it says of each finding, and the thread's row. **No model is called and no forge is
//! reached**: `FakeJudge` answers by a fragment of each tool's prompt, and `FakeVcs` stands in for the forge.
//! `docs/practices/protocol/the-checks-a-rule-runs-on-a-pull-request.md`.

use std::sync::Arc;
use std::time::Duration;

use adapter_traits::{PullRequestDiff, PullRequestFacts, PullRequestStanding};
use api::{Features, HostedSessions, Projects, PullRequestPanel, Refusal, Sessions};
use core_model::rule::{Narrowing, ReviewToolPick, Words};
use ipc::{
    FindingMark, MarkCheckFinding, NewProject, PrCheckToolState, PrChecksState, ProjectMember, ReviewRunKind, ReviewRunState, SessionId,
    SessionRow,
};
use store::{AttachmentState, Holder, KeptAttachment, KeptRuleAct};
use testkit::{Delivering, FakeJudge, FakeVcs};

use crate::pull_request_panel::a_page;
use crate::review_runs::HEAD;
use fleet_support::session_host::{rig_fitted, Rig};
use fleet::check_sets::{check_set_said, finding_id};

const DIFF: &str = "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1,2 +1,2 @@\n-let x = 1;\n+let x = 2;\n";

pub(super) const FINDINGS: &str = r#"{"findings":[{"title":"Overflow","body":"`x` can wrap.","severity":"high","at":{"path":"a.rs","side":"right","start":1,"end":2},"comment":"This can wrap past its limit. Check the bound first."}]}"#;

pub(super) const NONE: &str = r#"{"findings":[]}"#;

const RULE: &str = "version: 1\nrule_id: checks\nname: Run the review tools\nwhen: { job: pull_request_opened }\ndo:\n  - run_review_tools: { tools: [alpha, beta] }\n";

/// A rig whose forge says pull request 12 changes `files`, whose repository defines `tools`, and whose model answers `judge`.
pub(super) fn rig_reading(judge: FakeJudge, files: &[&str], tools: &[&str]) -> Rig {
    let diff = PullRequestDiff { files: files.iter().map(|file| file.to_string()).collect(), patch: DIFF.into() };
    let rig = rig_fitted(move |fittings| {
        fittings.judge = Arc::new(judge);
        fittings.vcs = std::sync::Arc::new(FakeVcs::new().delivering(Delivering { pull_request_diff: Some(diff), ..Delivering::default() }));
    });
    let folder = std::path::Path::new(&rig.root).join(".armada/review-tools");
    std::fs::create_dir_all(&folder).expect("a folder");
    for id in tools {
        std::fs::write(folder.join(format!("{id}.md")), format!("---\nkind: tool\nname: {id}\n---\nRead it for {id} problems.\n")).expect("a tool");
    }
    rig.fleet.fake_vcs().now_pull_request(Some(PullRequestFacts {
        merge_state: adapter_traits::MergeState::Unknown,
        standing: PullRequestStanding::Open,
        branch: "fleet/pr-acts".into(),
        base: "main".into(),
        auto_merge: false,
        title: "Take a draft out".into(),
        url: "https://forge.invalid/armada/pull/12".into(),
        body: None,
        closes: Vec::new(),
    }));
    rig.fleet.fake_vcs().now_pull_request_page(Some(a_page()));
    rig.fleet.fake_vcs().reading_pull_requests_at(HEAD);
    rig
}

fn pick(id: &str, only: Narrowing) -> ReviewToolPick {
    ReviewToolPick::new(Words::new(id).expect("words"), only)
}

fn words(items: &[&str]) -> Vec<Words> {
    items.iter().map(|one| Words::new(one).expect("words")).collect()
}

/// The act as the rule planned it, done to pull request 12.
fn act_for(job: &SessionId) -> KeptRuleAct {
    KeptRuleAct {
        id: 1,
        session_id: job.as_str().to_string(),
        rule_id: "checks".into(),
        occurrence: "look-1".into(),
        position: 0,
        on: Some(("pr".into(), "12".into())),
        entered: None,
        course: "acts".into(),
        state: "planned".into(),
        attempts: 0,
        text: "Run the review tools".into(),
        said: String::new(),
        raised_at: String::new(),
        settled_at: String::new(),
    }
}

async fn on_workflow(rig: &Rig, job: &SessionId, workflow: &str) {
    let mut store = rig.fleet.store().lock().await;
    let mut hosting = store.hosting(job.as_str()).expect("reads").expect("hosted");
    hosting.workflow = Some(workflow.to_string());
    store.keep_hosting(&hosting).expect("kept");
}

/// Wait until every run kept for pull request 12 has ended, then say what there is.
pub(super) async fn ended(rig: &Rig) -> Vec<ipc::ReviewRun> {
    for _ in 0..500 {
        let runs = rig.fleet.get_review_runs(rig.manifest.clone(), 12).await.expect("read").runs;
        if runs.iter().all(|run| matches!(run.state, ReviewRunState::Done | ReviewRunState::Failed)) {
            return runs;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the runs did not end within five seconds");
}

async fn rows_of(rig: &Rig, job: &SessionId) -> Vec<SessionRow> {
    Arc::clone(&rig.fleet).get_session(job.clone()).await.expect("a session").rows
}

/// What the Job was told by the review tools' notice, in order.
pub(super) async fn told_of(rig: &Rig, job: &SessionId) -> Vec<String> {
    rows_of(rig, job)
        .await
        .into_iter()
        .filter_map(|row| match row {
            SessionRow::Message { notice: Some(notice), text, .. } if notice == "review_checks" => Some(text),
            _ => None,
        })
        .collect()
}

pub(super) async fn until_told(rig: &Rig, job: &SessionId) -> Vec<String> {
    for _ in 0..500 {
        let told = told_of(rig, job).await;
        if !told.is_empty() {
            return told;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the Job was not told within five seconds");
}

/// The row of the Job's set, as the thread holds it now.
pub(super) async fn row_of_set(rig: &Rig, job: &SessionId) -> (u64, PrChecksState, Vec<ipc::PrCheckTool>) {
    let mut found: Vec<_> = rows_of(rig, job)
        .await
        .into_iter()
        .filter_map(|row| match row {
            SessionRow::PrChecks { number, state, tools, .. } => Some((number, state, tools)),
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), 1, "one row a set, replaced by id: {found:#?}");
    found.remove(0)
}

pub(super) fn mark(job: &SessionId, finding: &str, fixed: Option<&str>, for_owner: bool, why: Option<&str>) -> MarkCheckFinding {
    MarkCheckFinding {
        session_id: Some(job.clone()),
        number: 12,
        finding: finding.into(),
        fixed: fixed.map(str::to_string),
        for_owner,
        disputed: false,
        why: why.map(str::to_string),
    }
}

fn code_of(refusal: &Refusal) -> String {
    refusal.error().code.to_string()
}

#[tokio::test]
async fn the_act_starts_a_run_only_for_a_tool_whose_workflow_narrowing_admits_the_job() {
    let rig = rig_reading(FakeJudge::saying(NONE), &["a.rs"], &["alpha", "beta", "gamma"]);
    let job = rig.start().await;
    on_workflow(&rig, &job, "code_review").await;
    let picks = [
        pick("alpha", Narrowing::default()),
        pick("beta", Narrowing { workflows: words(&["other"]), ..Narrowing::default() }),
        pick("gamma", Narrowing { workflows: words(&["code_review", "other"]), ..Narrowing::default() }),
    ];

    let said = Arc::clone(&rig.fleet).rule_review_tools_run(&act_for(&job), &picks).await.expect("done");

    assert_eq!(said, "Started alpha, gamma on #12");
    let mut runs = ended(&rig).await;
    runs.sort_by(|a, b| a.name.cmp(&b.name));
    assert_eq!(runs.iter().map(|run| (run.name.as_str(), run.kind)).collect::<Vec<_>>(), [("alpha", ReviewRunKind::Tool), ("gamma", ReviewRunKind::Tool)]);
}

#[tokio::test]
async fn the_act_starts_a_run_only_for_a_tool_whose_file_globs_match_a_changed_path() {
    let rig = rig_reading(FakeJudge::saying(NONE), &["a.rs"], &["alpha", "beta", "gamma"]);
    let job = rig.start().await;
    let picks = [
        pick("alpha", Narrowing { paths: words(&["docs/**"]), ..Narrowing::default() }),
        pick("beta", Narrowing { paths: words(&["docs/**", "*.rs"]), ..Narrowing::default() }),
        pick("gamma", Narrowing { paths: words(&["**/*.ts"]), ..Narrowing::default() }),
    ];

    Arc::clone(&rig.fleet).rule_review_tools_run(&act_for(&job), &picks).await.expect("done");

    let names: Vec<_> = ended(&rig).await.into_iter().map(|run| run.name).collect();
    assert_eq!(names, ["beta"]);
}

#[tokio::test]
async fn the_act_starts_a_run_only_for_a_tool_whose_feature_holds_a_changed_path() {
    let rig = rig_reading(FakeJudge::saying(NONE), &["a.rs"], &["alpha", "beta"]);
    let members = Some(vec![ProjectMember { manifest_id: rig.manifest.clone(), folder: None }]);
    let project = rig.fleet.add_project(NewProject { name: "Shop".into(), members, place: None, values: None }).await.expect("added").projects.last().expect("the project").id.clone();
    let seed = |slug: &str, path: &str| ipc::FeatureSeed {
        slug: slug.into(),
        area: "core".into(),
        title: slug.into(),
        summary: "One line.".into(),
        state: None,
        paths: vec![path.into()],
        entry_points: Vec::new(),
        manifest_id: None,
    };
    let seeded = ipc::UpsertFeatures {
        project,
        areas: vec![ipc::AreaSeed { slug: "core".into(), title: "Core".into() }],
        features: vec![seed("drafts", "a.rs"), seed("billing", "src/billing")],
    };
    rig.fleet.upsert_features(None, seeded).await.expect("seeded");
    let job = rig.start().await;
    let picks = [
        pick("alpha", Narrowing { features: words(&["billing"]), ..Narrowing::default() }),
        pick("beta", Narrowing { features: words(&["billing", "drafts"]), ..Narrowing::default() }),
    ];

    Arc::clone(&rig.fleet).rule_review_tools_run(&act_for(&job), &picks).await.expect("done");

    let names: Vec<_> = ended(&rig).await.into_iter().map(|run| run.name).collect();
    assert_eq!(names, ["beta"]);
}

#[tokio::test]
async fn a_rule_that_admits_no_tool_starts_nothing_and_keeps_no_set() {
    let rig = rig_reading(FakeJudge::saying(NONE), &["a.rs"], &["alpha"]);
    let job = rig.start().await;
    let picks = [pick("alpha", Narrowing { workflows: words(&["other"]), ..Narrowing::default() })];

    let said = Arc::clone(&rig.fleet).rule_review_tools_run(&act_for(&job), &picks).await.expect("done");

    assert_eq!(said, "No review tool applies to #12");
    assert!(rig.fleet.get_review_runs(rig.manifest.clone(), 12).await.expect("read").runs.is_empty());
    assert!(rig.fleet.store().lock().await.check_sets_of(job.as_str()).expect("reads").is_empty());
}

/// A rule saved before the Job began, heard when the Job's pull request opens, and done by the worker that does a
/// rule's acts: the tools run on pull request 12, one of them fails, and the Job is told once.
async fn through_the_rule(rig: &Rig) -> SessionId {
    through_a_rule(rig, RULE).await
}

/// [`through_the_rule`], with `rule` as the rule's file.
pub(super) async fn through_a_rule(rig: &Rig, rule: &str) -> SessionId {
    let folder = std::path::Path::new(&rig.fleet.host().kit_home).join("rules");
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(folder.join("checks.yml"), rule).expect("a rule file");
    let job = rig.start().await;
    let now = rig.fleet.now().as_str().to_string();
    let held = KeptAttachment {
        holder: Holder::session(job.as_str()),
        kind: "pr".into(),
        manifest_id: rig.manifest.as_str().into(),
        target: "12".into(),
        state: AttachmentState::Standing,
        detail: Default::default(),
        since: now.clone(),
        changed_at: now.clone(),
    };
    rig.fleet.store().lock().await.attach(&held, false).expect("kept");
    let mut row = Arc::clone(&rig.fleet).get_session(job.clone()).await.expect("a session").session;
    row.attachments.push(ipc::Attachment {
        kind: "pr".into(),
        manifest_id: None,
        target: "12".into(),
        state: ipc::AttachmentState::Standing,
        detail: Default::default(),
        since: ipc::Instant::carried(now.clone()),
        changed_at: ipc::Instant::carried(now),
    });
    rig.fleet.rules_looked_at(&row).await;
    Arc::clone(&rig.fleet).rule_acts_carried_out().await;
    job
}

pub(super) fn answering_one_and_failing_the_other() -> FakeJudge {
    FakeJudge::answering(&[("alpha problems", FINDINGS), ("beta problems", "This is not the shape asked for.")])
}

#[tokio::test]
async fn a_set_that_ends_tells_the_job_once_with_every_finding_and_names_the_tool_that_failed() {
    let rig = rig_reading(answering_one_and_failing_the_other(), &["a.rs"], &["alpha", "beta"]);
    let job = through_the_rule(&rig).await;

    let told = until_told(&rig, &job).await;
    ended(&rig).await;
    Arc::clone(&rig.fleet).rule_acts_carried_out().await;
    Arc::clone(&rig.fleet).check_sets_resumed().await;
    tokio::time::sleep(Duration::from_millis(100)).await;

    let told_again = told_of(&rig, &job).await;
    assert_eq!(told_again.len(), 1, "told once, and a second reading of the set tells nothing: {told_again:#?}");
    assert_eq!(told, told_again);
    let text = &told[0];
    assert!(text.starts_with("The review tools finished on #12 at 3f9c1d2e."), "{text}");
    assert!(text.contains("alpha, 1 finding\nalpha-1  a.rs lines 1 to 2  Overflow  This can wrap past its limit. Check the bound first."), "{text}");
    assert!(text.contains("beta failed: the answer was refused"), "{text}");
    assert!(text.contains("call mark_check_finding for each with the commit as fixed"), "{text}");
    assert!(text.contains("for_owner true"), "{text}");
    assert!(!text.contains('\u{2014}') && !text.contains('\u{2013}'), "no dashes: {text}");

    let (number, state, tools) = row_of_set(&rig, &job).await;
    assert_eq!((number, state), (12, PrChecksState::Finished));
    assert_eq!(tools.iter().map(|tool| (tool.id.as_str(), tool.state)).collect::<Vec<_>>(), [("alpha", PrCheckToolState::Done), ("beta", PrCheckToolState::Failed)]);
    assert_eq!(tools[0].findings.len(), 1);
    assert_eq!((tools[0].findings[0].id.as_str(), tools[0].findings[0].mark.clone()), ("alpha-1", FindingMark::Unmarked));
    assert!(tools[1].failed.as_deref().is_some_and(|why| why.starts_with("the answer was refused")), "{:?}", tools[1].failed);
}

#[tokio::test]
async fn a_set_whose_runs_were_cut_short_by_a_restart_is_finished_and_told_when_fleet_starts() {
    let rig = rig_reading(FakeJudge::saying(NONE), &["a.rs"], &["alpha", "beta"]);
    let job = rig.start().await;
    let at = rig.fleet.now().as_str().to_string();
    let run = |name: &str, state: ReviewRunState, result: Option<ipc::ReviewResult>| ipc::ReviewRun {
        manifest_id: rig.manifest.clone(),
        number: 12,
        kind: ReviewRunKind::Tool,
        name: name.into(),
        head: HEAD.into(),
        since: None,
        state,
        started_at: at.clone(),
        finished_at: None,
        failed: None,
        result,
        cost_micros: None,
    };
    {
        let mut store = rig.fleet.store().lock().await;
        let done = run("alpha", ReviewRunState::Done, Some(ipc::ReviewResult::Findings { findings: Vec::new() }));
        store.keep_review_run(&fleet::review_runs::row_of(&done, "alpha", None)).expect("kept");
        // The process that was reading died with the Fleet before it, and nothing of this one holds it.
        let reading = run("beta", ReviewRunState::Running, None);
        store.keep_review_run(&fleet::review_runs::row_of(&reading, "beta", None)).expect("kept");
        store.keep_check_set(job.as_str(), rig.manifest.as_str(), 12, HEAD, &["alpha".to_string(), "beta".to_string()], &at).expect("kept");
    }
    assert!(told_of(&rig, &job).await.is_empty());

    Arc::clone(&rig.fleet).check_sets_resumed().await;
    Arc::clone(&rig.fleet).check_sets_resumed().await;

    let told = told_of(&rig, &job).await;
    assert_eq!(told.len(), 1, "told once: {told:#?}");
    assert!(told[0].contains("alpha found nothing."), "{}", told[0]);
    assert!(told[0].contains("beta failed: Fleet restarted before the run finished"), "{}", told[0]);
    assert!(told[0].ends_with("There is no finding to mark."), "{}", told[0]);
    let (_, state, tools) = row_of_set(&rig, &job).await;
    assert_eq!((state, tools[1].state), (PrChecksState::Finished, PrCheckToolState::Failed));
}

/// A finished set with one finding, `alpha-1`, and the Job it is the thread of.
async fn finished_set() -> (Rig, SessionId) {
    let rig = rig_reading(answering_one_and_failing_the_other(), &["a.rs"], &["alpha", "beta"]);
    let job = through_the_rule(&rig).await;
    until_told(&rig, &job).await;
    (rig, job)
}

#[tokio::test]
async fn a_fix_is_marked_with_a_commit_on_the_pull_requests_branch_and_the_row_carries_it() {
    let (rig, job) = finished_set().await;

    let marked = Arc::clone(&rig.fleet).mark_check_finding(None, mark(&job, "alpha-1", Some("b42a108"), false, Some("Bounded the loop."))).await.expect("marked");

    assert_eq!((marked.number, marked.finding.as_str(), marked.mark.clone()), (12, "alpha-1", FindingMark::Fixed { commit: "b42a108".into() }));
    let (_, _, tools) = row_of_set(&rig, &job).await;
    assert_eq!(tools[0].findings[0].mark, FindingMark::Fixed { commit: "b42a108".into() });
    assert_eq!(tools[0].findings[0].why.as_deref(), Some("Bounded the loop."));
}

#[tokio::test]
async fn a_commit_that_is_not_on_the_branch_is_refused_and_the_finding_stays_unmarked() {
    let (rig, job) = finished_set().await;

    let refused = Arc::clone(&rig.fleet).mark_check_finding(None, mark(&job, "alpha-1", Some("deadbee"), false, None)).await.expect_err("refused");

    assert_eq!(code_of(&refused), "fleet.check_finding_refused");
    assert!(refused.error().message.contains("deadbee is not a commit on the branch of #12"), "{}", refused.error().message);
    let (_, _, tools) = row_of_set(&rig, &job).await;
    assert_eq!(tools[0].findings[0].mark, FindingMark::Unmarked);
    let not_a_commit = Arc::clone(&rig.fleet).mark_check_finding(None, mark(&job, "alpha-1", Some("main"), false, None)).await.expect_err("refused");
    assert_eq!(code_of(&not_a_commit), "fleet.check_finding_refused");
}

#[tokio::test]
async fn a_finding_the_set_does_not_have_is_refused() {
    let (rig, job) = finished_set().await;

    for finding in ["alpha-2", "beta-1", "nonesuch-1", ""] {
        let refused = Arc::clone(&rig.fleet).mark_check_finding(None, mark(&job, finding, None, true, None)).await.expect_err("refused");
        assert_eq!(code_of(&refused), "fleet.check_finding_refused", "{finding}");
    }
    let other_pull = MarkCheckFinding { number: 13, ..mark(&job, "alpha-1", None, true, None) };
    assert_eq!(code_of(&Arc::clone(&rig.fleet).mark_check_finding(None, other_pull).await.expect_err("refused")), "fleet.check_finding_refused");
}

#[tokio::test]
async fn a_finding_brought_to_the_owner_is_marked_for_him_and_a_second_mark_replaces_the_first() {
    let (rig, job) = finished_set().await;

    let marked = Arc::clone(&rig.fleet).mark_check_finding(None, mark(&job, "alpha-1", None, true, Some("It is a design choice."))).await.expect("marked");
    assert_eq!(marked.mark, FindingMark::ForOwner);
    let (_, _, tools) = row_of_set(&rig, &job).await;
    assert_eq!((tools[0].findings[0].mark.clone(), tools[0].findings[0].why.as_deref()), (FindingMark::ForOwner, Some("It is a design choice.")));

    Arc::clone(&rig.fleet).mark_check_finding(None, mark(&job, "alpha-1", Some("b42a108"), false, None)).await.expect("marked again");
    let (_, _, tools) = row_of_set(&rig, &job).await;
    assert_eq!((tools[0].findings[0].mark.clone(), tools[0].findings[0].why.clone()), (FindingMark::Fixed { commit: "b42a108".into() }, None));
}

#[tokio::test]
async fn a_mark_that_says_neither_or_both_or_a_long_why_is_refused() {
    let (rig, job) = finished_set().await;

    for body in [
        mark(&job, "alpha-1", None, false, None),
        mark(&job, "alpha-1", Some("b42a108"), true, None),
        mark(&job, "alpha-1", None, true, Some("   ")),
        mark(&job, "alpha-1", None, true, Some(&"x".repeat(281))),
    ] {
        let refused = Arc::clone(&rig.fleet).mark_check_finding(None, body).await.expect_err("refused");
        assert_eq!(code_of(&refused), "fleet.check_finding_refused");
    }
    let (_, _, tools) = row_of_set(&rig, &job).await;
    assert_eq!(tools[0].findings[0].mark, FindingMark::Unmarked, "nothing was kept");
}

#[tokio::test]
async fn a_dispute_is_kept_with_its_reason_and_one_without_a_reason_or_beside_another_mark_is_refused() {
    let (rig, job) = finished_set().await;
    let disputed = |why: Option<&str>| MarkCheckFinding { disputed: true, ..mark(&job, "alpha-1", None, false, why) };

    for body in [
        disputed(None),
        MarkCheckFinding { for_owner: true, ..disputed(Some("The bound is checked by the caller.")) },
        MarkCheckFinding { fixed: Some("b42a108".into()), ..disputed(Some("The bound is checked by the caller.")) },
    ] {
        let refused = Arc::clone(&rig.fleet).mark_check_finding(None, body).await.expect_err("refused");
        assert_eq!(code_of(&refused), "fleet.check_finding_refused");
    }
    let (_, _, tools) = row_of_set(&rig, &job).await;
    assert_eq!(tools[0].findings[0].mark, FindingMark::Unmarked, "nothing was kept");

    let marked = Arc::clone(&rig.fleet).mark_check_finding(None, disputed(Some("The bound is checked by the caller."))).await.expect("marked");

    assert_eq!(marked.mark, FindingMark::Disputed);
    let (_, _, tools) = row_of_set(&rig, &job).await;
    assert_eq!(
        (tools[0].findings[0].mark.clone(), tools[0].findings[0].why.as_deref()),
        (FindingMark::Disputed, Some("The bound is checked by the caller."))
    );
}

#[tokio::test]
async fn nothing_is_marked_while_a_tool_of_the_set_is_still_going() {
    let rig = rig_reading(FakeJudge::saying(NONE), &["a.rs"], &["alpha"]);
    let job = rig.start().await;
    let at = rig.fleet.now().as_str().to_string();
    {
        let mut store = rig.fleet.store().lock().await;
        let running = ipc::ReviewRun {
            manifest_id: rig.manifest.clone(),
            number: 12,
            kind: ReviewRunKind::Tool,
            name: "alpha".into(),
            head: HEAD.into(),
            since: None,
            state: ReviewRunState::Running,
            started_at: at.clone(),
            finished_at: None,
            failed: None,
            result: None,
            cost_micros: None,
        };
        store.keep_review_run(&fleet::review_runs::row_of(&running, "alpha", None)).expect("kept");
        store.keep_check_set(job.as_str(), rig.manifest.as_str(), 12, HEAD, &["alpha".to_string()], &at).expect("kept");
    }

    let refused = Arc::clone(&rig.fleet).mark_check_finding(None, mark(&job, "alpha-1", None, true, None)).await.expect_err("refused");

    assert!(matches!(refused, Refusal::IllegalMove(_)), "a 409");
    assert_eq!(code_of(&refused), "fleet.check_set_running");
    let none = Arc::clone(&rig.fleet).mark_check_finding(None, MarkCheckFinding { number: 99, ..mark(&job, "alpha-1", None, true, None) }).await.expect_err("refused");
    assert_eq!(code_of(&none), "fleet.check_finding_refused", "a pull request with no set is not a running one");
}

#[test]
fn the_word_to_the_job_lists_each_finding_by_id_and_says_what_to_do_with_them() {
    let tool = |id: &str, state, failed: Option<&str>, titles: &[&str]| ipc::PrCheckTool {
        id: id.into(),
        name: id.into(),
        state,
        blocking: false,
        failed: failed.map(str::to_string),
        findings: titles
            .iter()
            .enumerate()
            .map(|(index, title)| ipc::PrCheckFinding {
                id: finding_id(id, index),
                text: title.to_string(),
                place: Some(ipc::ReviewPlace { path: "src/a.rs".into(), side: ipc::DiffSide::Left, start: 4, end: 4 }),
                mark: FindingMark::Unmarked,
                why: None,
                blocking: false,
            })
            .collect(),
    };
    let tools = [tool("risks", PrCheckToolState::Done, None, &["Wraps", "Leaks"]), tool("style", PrCheckToolState::Failed, Some("the agent did not answer"), &[])];

    let said = check_set_said(7, "3f9c1d2e3f9c1d2e", &tools, &Default::default());

    assert_eq!(
        said,
        "The review tools finished on #7 at 3f9c1d2e.\n\n\
         risks, 2 findings\n\
         risks-1  src/a.rs old line 4  Wraps\n\
         risks-2  src/a.rs old line 4  Leaks\n\n\
         style failed: the agent did not answer\n\n\
         Fix the findings you agree are clear, commit and push, then call mark_check_finding for each with the commit as fixed.\n\
         Where you hold one to be wrong, call it with disputed and one sentence in why.\n\
         Bring the rest to the owner: call it with for_owner true and one sentence in why.\n\
         This is your one round: the tools your push touches run again, and what is left goes to the owner.\n\
         When the pull request is ready for checks, call ready_for_checks."
    );
}
