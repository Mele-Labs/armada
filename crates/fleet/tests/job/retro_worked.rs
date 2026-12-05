//! The retro's *What it worked with* part on a real Fleet: the entries are Fleet's record of the Job, each suggestion
//! the retro call's, and Send to the Job one message of his. **No model is called**: `FakeJudge` writes the retro.
//! `docs/concepts/retro.md`, *What it worked with*.

use std::sync::Arc;

use api::{Refusal, Retros};
use ipc::{HandWorked, SessionId, WorkedKind, WorkedLands, WorkedOffer, WorkedTouched, WorkedWith};
use store::{feature_link_kind, KeptFeature, KeptFeatureLink};
use testkit::FakeJudge;

use fleet_support::session_host::{eventually, rig_fitted, Rig};

const AT: &str = "2026-12-05T10:00:00.000Z";

/// The start of what the agent is asked before its retro is written.
const RETRO_ASKED: &str = "What got in your way since";

/// A retro naming no item, and one update for each of the two features and one for an entry it was not handed.
const WRITTEN: &str = r#"{"items":[],"worked":[
  {"entry":"feature:snooze","kind":"section","section":"test","words":"The snooze rules are held by snooze_until_merge."},
  {"entry":"feature:merge-queue","kind":"doc","place":"docs/concepts/merge-queue.md","words":"A snooze ends when its pull request merges."},
  {"entry":"feature:never-touched","kind":"section","section":"debt","words":"Made up."}
]}"#;

/// A rig whose retro call answers `WRITTEN` once it is handed what the Job worked with.
fn rig() -> (Rig, Arc<FakeJudge>) {
    let judge = Arc::new(FakeJudge::answering(&[("What it worked with", WRITTEN)]));
    let fitted = Arc::clone(&judge);
    (rig_fitted(move |fittings| fittings.judge = fitted), judge)
}

async fn feature(rig: &Rig, slug: &str, title: &str) -> String {
    let kept = KeptFeature {
        id: format!("id-{slug}"),
        project: String::new(),
        area: "Jobs".to_string(),
        slug: slug.to_string(),
        title: title.to_string(),
        summary: format!("{title}."),
        state: "live".to_string(),
        manifest_id: String::new(),
        entry_points: Vec::new(),
        paths: Vec::new(),
        position: 0,
        added_at: AT.to_string(),
    };
    rig.fleet.store().lock().await.put_feature(&kept).expect("kept")
}

/// Snooze named on the Job's commits, Merge queue's page handed when it read one of its files, and Jobs list a doc it
/// read filed under that feature.
async fn worked_with_three(rig: &Rig, job: &SessionId) {
    let snooze = feature(rig, "snooze", "Snooze a Job").await;
    let queue = feature(rig, "merge-queue", "Merge queue").await;
    let list = feature(rig, "jobs-list", "Jobs list").await;
    let mut store = rig.fleet.store().lock().await;
    store.keep_feature_job_named(&snooze, job.as_str(), AT).expect("named");
    store.keep_feature_handoff(job.as_str(), job.as_str(), &queue, "read", AT).expect("handed");
    let read = KeptFeatureLink {
        feature_id: list,
        kind: feature_link_kind::DOC.to_string(),
        target: "docs/concepts/jobs-list.md".to_string(),
        job: job.as_str().to_string(),
        title: "Jobs list".to_string(),
        state: String::new(),
        via: "read".to_string(),
        at: AT.to_string(),
        gist: String::new(),
        gist_by: String::new(),
    };
    store.put_feature_link(&read).expect("linked");
}

fn sent(rig: &Rig, id: &SessionId, containing: &str) -> bool {
    rig.stand_in.process_of(id.as_str()).is_some_and(|process| process.sent.lock().unwrap().iter().any(|line| line.contains(containing)))
}

/// A turn that ran and ended, then the retro written, the agent's own answer being "nothing".
async fn retro_written(rig: &Rig, id: &SessionId) {
    rig.send(id, "do the thing").await;
    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "done");
    eventually(|| async { rig.turn(id).await == ipc::SessionTurn::Idle }).await;
    let writing = {
        let (fleet, id) = (Arc::clone(&rig.fleet), id.as_str().to_string());
        tokio::spawn(async move { fleet.write_session_retro(id).await })
    };
    eventually(|| async { sent(rig, id, RETRO_ASKED) }).await;
    rig.stand_in.finishes(0, "nothing");
    writing.await.expect("ran").expect("written");
}

async fn read(rig: &Rig, id: &SessionId) -> WorkedWith {
    rig.fleet.get_retro_worked_with(id.as_str().to_string()).await.expect("read")
}

fn code(refusal: Refusal) -> (u16, String) {
    (refusal.status(), refusal.error().code.clone())
}

#[tokio::test]
async fn the_entries_are_what_its_commits_named_and_what_it_read() {
    let (rig, judge) = rig();
    let id = rig.start().await;
    worked_with_three(&rig, &id).await;
    retro_written(&rig, &id).await;

    let asked = judge.asked().into_iter().find(|one| one.contains("What it worked with")).expect("the retro call");
    for entry in ["feature:snooze", "feature:merge-queue", "feature:jobs-list"] {
        assert!(asked.contains(entry), "the retro call is handed {entry}");
    }
    let served = read(&rig, &id).await.entries;
    let facts: Vec<_> = served.iter().map(|one| (one.id.as_str(), one.kind, one.name.as_str(), one.touched, one.how.as_str())).collect();
    assert_eq!(
        facts,
        [
            ("feature:snooze", WorkedKind::Feature, "Snooze a Job", WorkedTouched::Changed, "Its commits name it on their Feature line"),
            ("feature:merge-queue", WorkedKind::Feature, "Merge queue", WorkedTouched::Read, "Its page was handed when the Job read one of its files"),
        ],
        "Jobs list was read but suggested nothing, so it is not served",
    );
}

#[tokio::test]
async fn each_entry_is_served_with_the_one_update_its_retro_wrote() {
    let (rig, _) = rig();
    let id = rig.start().await;
    worked_with_three(&rig, &id).await;
    retro_written(&rig, &id).await;

    let served = read(&rig, &id).await.entries;
    let section = &served[0].suggestion;
    assert_eq!((section.kind, section.section.as_deref(), section.place.as_str(), section.lands), (WorkedOffer::Section, Some("Test"), "snooze", WorkedLands::Armada));
    assert_eq!(section.words, "The snooze rules are held by snooze_until_merge.");
    let doc = &served[1].suggestion;
    assert_eq!((doc.kind, doc.place.as_str(), doc.lands), (WorkedOffer::Doc, "docs/concepts/merge-queue.md", WorkedLands::Repository));
    assert!(served.iter().all(|one| !one.suggestion.handed), "none handed yet");
    assert_ne!(section.id, doc.id);
}

#[tokio::test]
async fn send_to_the_job_is_one_message_of_his_and_keeps_each_handed() {
    let (rig, _) = rig();
    let id = rig.start().await;
    worked_with_three(&rig, &id).await;
    retro_written(&rig, &id).await;
    let served = read(&rig, &id).await.entries;
    let ids: Vec<String> = served.iter().map(|one| one.suggestion.id.clone()).collect();

    let none = Arc::clone(&rig.fleet).hand_retro_worked_with(id.as_str().to_string(), HandWorked { suggestion_ids: Vec::new() }).await.expect_err("none named");
    assert_eq!(code(none), (422, "fleet.retro_suggestions_none".to_string()));
    let unknown = HandWorked { suggestion_ids: vec![ids[0].clone(), "r99:feature:snooze".to_string()] };
    let unknown = Arc::clone(&rig.fleet).hand_retro_worked_with(id.as_str().to_string(), unknown).await.expect_err("not this retro's");
    assert_eq!(code(unknown), (422, "fleet.retro_suggestion_unknown".to_string()));
    assert!(read(&rig, &id).await.entries.iter().all(|one| !one.suggestion.handed), "a refused hand keeps nothing handed");

    let answer = Arc::clone(&rig.fleet).hand_retro_worked_with(id.as_str().to_string(), HandWorked { suggestion_ids: ids.clone() }).await.expect("handed");
    assert!(answer.entries.iter().all(|one| one.suggestion.handed), "{answer:?}");
    assert!(read(&rig, &id).await.entries.iter().all(|one| one.suggestion.handed), "kept handed");
    eventually(|| async { sent(&rig, &id, "Make these updates from this Job's retro:") }).await;
    assert!(sent(&rig, &id, "- The Test section of feature `snooze`: The snooze rules are held by snooze_until_merge."));
    assert!(sent(&rig, &id, "- `docs/concepts/merge-queue.md`: A snooze ends when its pull request merges."));
}

#[tokio::test]
async fn a_job_with_no_retro_written_has_no_entries() {
    let (rig, judge) = rig();
    let id = rig.start().await;
    worked_with_three(&rig, &id).await;

    assert!(read(&rig, &id).await.entries.is_empty());
    assert!(judge.asked().is_empty(), "reading it calls no model");
    let unknown = Arc::clone(&rig.fleet).hand_retro_worked_with(id.as_str().to_string(), HandWorked { suggestion_ids: vec!["r1:feature:snooze".into()] }).await.expect_err("no retro");
    assert_eq!(code(unknown), (422, "fleet.retro_suggestion_unknown".to_string()));
    let missing = rig.fleet.get_retro_worked_with("no-such-job".to_string()).await.expect_err("no job");
    assert_eq!(missing.status(), 404);
}
