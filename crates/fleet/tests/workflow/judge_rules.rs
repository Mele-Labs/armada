//! The judges a rule runs on a Job's pull request when it opens: the files it changes are read from the forge
//! for a rule's `changes` lines, each picked judge gets a reading of its own, and a press on one judge's reading
//! leaves the other's. **No model is called and no forge is reached**: `FakeJudge` answers every reading, and
//! `FakeVcs` says what the pull request changes. `docs/concepts/judge.md`.

use std::sync::Arc;

use adapter_traits::PullRequestDiff;
use api::{HostedSessions, JudgeReadings};
use core_model::rule::Words;
use ipc::{AskJudge, JudgeArtifact, JudgeKind, JudgeReading, JudgeState, SessionId};
use store::{rule_act_standing as standing, AttachmentState, Holder, KeptAttachment, KeptRuleAct};
use testkit::{Delivering, FakeJudge, FakeVcs};

use fleet_support::session_host::{eventually, rig_fitted, Rig};

const ASKED: &str = "You are the Judge";

const NOTHING: &str = r#"{"notes": []}"#;

const RULE: &str = "version: 1
rule_id: judge_migrations
name: Judge the migrations
when: { job: pull_request_opened }
if:
  - job: { changes: ['db/migrations/', '!db/migrations/README.md'] }
do:
  - run_judges: { judges: [system-design, adversarial] }
";

/// A rig whose forge says pull request 12 changes `files`, or will not say where `None`.
fn rig_changing(files: Option<&[&str]>) -> Rig {
    let diff = files.map(|files| PullRequestDiff { files: files.iter().map(|file| file.to_string()).collect(), patch: String::new() });
    rig_fitted(move |fittings| {
        fittings.judge = Arc::new(FakeJudge::answering(&[(ASKED, NOTHING)]));
        fittings.vcs = Arc::new(FakeVcs::new().delivering(Delivering { pull_request_diff: diff, ..Delivering::default() }));
    })
}

/// The rule saved before the Job began, and the Job's pull request 12 opening: heard as the row change, and done
/// by the worker that does a rule's acts.
async fn opened_under_the_rule(rig: &Rig) -> SessionId {
    let folder = std::path::Path::new(&rig.fleet.host().kit_home).join("rules");
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(folder.join("judge_migrations.yml"), RULE).expect("a rule file");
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

/// The act as a rule planned it, done to pull request 12.
fn act_for(job: &SessionId) -> KeptRuleAct {
    KeptRuleAct {
        id: 1,
        session_id: job.as_str().to_string(),
        rule_id: "judge_migrations".into(),
        occurrence: "look-1".into(),
        position: 0,
        on: Some(("pr".into(), "12".into())),
        entered: None,
        course: "acts".into(),
        state: "planned".into(),
        attempts: 0,
        text: "Run the judges".into(),
        said: String::new(),
        raised_at: String::new(),
        settled_at: String::new(),
    }
}

fn words(items: &[&str]) -> Vec<Words> {
    items.iter().map(|one| Words::new(one).expect("words")).collect()
}

async fn readings(rig: &Rig, job: &SessionId) -> Vec<JudgeReading> {
    Arc::clone(&rig.fleet).get_session(job.clone()).await.expect("read").session.judge_readings
}

/// Each reading the Job holds, as `(judge, artifact id)`, by judge.
async fn judged(rig: &Rig, job: &SessionId) -> Vec<(String, String)> {
    let mut held: Vec<(String, String)> = readings(rig, job)
        .await
        .into_iter()
        .inspect(|one| assert_eq!(one.artifact.kind, JudgeKind::PullRequest, "{one:?}"))
        .map(|one| (one.judge.unwrap_or_default(), one.artifact.id))
        .collect();
    held.sort();
    held
}

/// The acts the judges' rule planned for the Job.
async fn acts_of_the_rule(rig: &Rig, job: &SessionId) -> Vec<KeptRuleAct> {
    let kept = rig.fleet.store().lock().await.rule_acts_of(job.as_str()).expect("reads");
    kept.into_iter().filter(|one| one.rule_id == "judge_migrations").collect()
}

/// The id of `judge`'s reading among `held`.
fn id_of(held: &[JudgeReading], judge: &str) -> Option<String> {
    held.iter().find(|one| one.judge.as_deref() == Some(judge)).map(|one| one.id.clone())
}

/// Wait until no reading of the Job is still going.
async fn all_ended(rig: &Rig, job: &SessionId) {
    eventually(|| async { readings(rig, job).await.iter().all(|one| one.state != JudgeState::Reading) }).await;
}

#[tokio::test]
async fn a_rule_on_changed_files_runs_each_judge_on_a_pull_request_that_touches_a_picked_file() {
    let rig = rig_changing(Some(&["src/a.rs", "db/migrations/0042.sql"]));
    let job = opened_under_the_rule(&rig).await;

    let acts = acts_of_the_rule(&rig, &job).await;
    assert_eq!(acts.len(), 1, "{acts:#?}");
    assert_eq!(acts[0].state, standing::DONE, "{acts:#?}");
    assert_eq!(acts[0].said, "Started System design, Adversarial on #12");
    assert_eq!(judged(&rig, &job).await, [("adversarial".to_string(), "12".to_string()), ("system-design".to_string(), "12".to_string())]);
}

#[tokio::test]
async fn a_rule_on_changed_files_runs_nothing_where_no_picked_file_is_changed_or_the_forge_will_not_say() {
    let cases: [(&str, Option<&[&str]>); 3] = [
        ("no picked file", Some(&["src/a.rs", "docs/a.md"])),
        ("only the file a negation takes out", Some(&["db/migrations/README.md"])),
        ("a forge that will not say", None),
    ];
    for (case, files) in cases {
        let rig = rig_changing(files);
        let job = opened_under_the_rule(&rig).await;

        let acts = acts_of_the_rule(&rig, &job).await;
        assert!(acts.is_empty(), "{case}: {acts:#?}");
        assert!(readings(&rig, &job).await.is_empty(), "{case}");
    }
}

#[tokio::test]
async fn the_act_starts_one_reading_per_judge_and_names_one_nobody_defines() {
    let rig = rig_changing(Some(&["db/migrations/0042.sql"]));
    let job = rig.start().await;

    let said = Arc::clone(&rig.fleet)
        .rule_judges_run(&act_for(&job), &words(&["system-design", "adversarial", "system-design", "nope"]))
        .await
        .expect("started");

    assert!(said.starts_with("Started System design, Adversarial on #12. Not started: "), "{said}");
    assert!(said.contains("`nope`"), "{said}");
    let held = readings(&rig, &job).await;
    assert_eq!(held.len(), 2, "one each, and a judge named twice is asked once: {held:#?}");
    assert!(held.iter().all(|one| one.artifact.title == "Pull request #12"), "{held:#?}");
}

#[tokio::test]
async fn the_act_starts_nothing_and_says_why_for_only_unknown_judges_or_no_pull_request() {
    let rig = rig_changing(Some(&["db/migrations/0042.sql"]));
    let job = rig.start().await;

    let why = Arc::clone(&rig.fleet).rule_judges_run(&act_for(&job), &words(&["nope"])).await.expect_err("nothing started");
    assert!(why.contains("`nope`"), "{why}");

    let unheld = KeptRuleAct { on: None, ..act_for(&job) };
    let why = Arc::clone(&rig.fleet).rule_judges_run(&unheld, &words(&["adversarial"])).await.expect_err("nothing started");
    assert_eq!(why, "the Job has no pull request for the judges to read");
    assert!(readings(&rig, &job).await.is_empty());
}

#[tokio::test]
async fn two_judges_on_one_pull_request_keep_a_reading_each_and_a_press_on_one_leaves_the_other() {
    let rig = rig_changing(Some(&["db/migrations/0042.sql"]));
    let job = rig.start().await;
    Arc::clone(&rig.fleet).rule_judges_run(&act_for(&job), &words(&["adversarial", "system-design"])).await.expect("started");
    all_ended(&rig, &job).await;
    let before = readings(&rig, &job).await;
    assert_eq!(before.len(), 2, "{before:#?}");

    let pressed = AskJudge {
        session_id: job.clone(),
        artifact: JudgeArtifact { kind: JudgeKind::PullRequest, id: "12".into(), title: "Pull request #12".into() },
        prompt: String::new(),
        judge: Some("system-design".into()),
    };
    let fresh = Arc::clone(&rig.fleet).ask_judge(pressed).await.expect("asked");
    all_ended(&rig, &job).await;

    let after = readings(&rig, &job).await;
    assert_eq!(after.len(), 2, "the press replaced one reading and kept the other: {after:#?}");
    assert_eq!(id_of(&after, "adversarial"), id_of(&before, "adversarial"), "the other judge's reading is left");
    assert_eq!(id_of(&after, "system-design").as_deref(), Some(fresh.id.as_str()));
    assert_ne!(id_of(&after, "system-design"), id_of(&before, "system-design"), "the pressed judge's reading is new");
}
