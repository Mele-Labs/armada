//! What a person can do with a retro item: resolve it now with a Job, file it as an issue, keep its line or drop
//! it, and what each does to the Later item it is. `docs/concepts/retro.md`, *Agree and disagree*.

use std::sync::Arc;

use adapter_traits::Tracker;
use api::{HostedSessions, Logbook, Refusal, Retros};
use core_model::{LandsIn, LessonReader, Timestamp, Whose};
use ipc::{LessonState, SessionId, SessionRecord};
use store::{AttachmentState, Holder, KeptAttachment, RetroLine};
use testkit::{FakeBeads, FakeBeadsRemote, FakeCleanupQueue, FakeTrackers};

use fleet_retro::serving::session_lesson_id;
use fleet_support::backlog::machine;
use fleet_support::session_host::{rig_fitted, rig_placing, Rig};

const SLOW: &str = "I will file the slow fixture load once this lands.";
const FACT: &str = "Run the desktop tests with the desktop project named.";
const AT: &str = "2026-12-01T10:00:00.000Z";

fn line(reader: Option<LessonReader>) -> RetroLine {
    RetroLine {
        whose: Whose::Agent,
        title: Some("Bare vitest ran every suite".to_string()),
        what: Some("The agent waited on the browser suite.".to_string()),
        fix: Some(FACT.to_string()),
        said: "The agent waited on the browser suite.".to_string(),
        evidence: vec!["tool:1".to_string()],
        lands_in: Some(LandsIn::Manifest),
        change: None,
        reader,
        repeats: None,
    }
}

/// The id of `line`, kept as the one item of a retro of `job`.
async fn kept(rig: &Rig, job: &SessionId, line: RetroLine) -> String {
    let mut store = rig.fleet.store().lock().await;
    let retro = store.record_session_retro(job.as_str(), None, AT, "m", None, &[line], &Timestamp::from_rfc3339(AT)).expect("kept");
    session_lesson_id(job.as_str(), retro, 0)
}

async fn later(rig: &Rig, job: &SessionId) -> RetroLine {
    assert!(rig.fleet.later_kept(job.as_str(), &[SLOW.to_string()], AT).await);
    RetroLine { fix: Some(SLOW.to_string()), evidence: vec!["later:1".to_string()], ..line(Some(LessonReader::Owner)) }
}

/// Every Job the rig's Fleet holds.
async fn jobs(rig: &Rig) -> usize {
    rig.fleet.store().lock().await.sessions_beginning("").expect("read").len()
}

async fn read(rig: &Rig, job: &SessionId) -> SessionRecord {
    Arc::clone(&rig.fleet).get_session(job.clone()).await.expect("read").session
}

fn code(refusal: Refusal) -> (u16, String) {
    (refusal.status(), refusal.error().code.clone())
}

#[tokio::test]
async fn filing_an_item_files_one_issue_and_settles_the_later_item_it_is() {
    let beads = Arc::new(FakeBeads::on(&FakeBeadsRemote::new()));
    let rig = machine("mac-a", &beads).await;
    let job = rig.start().await;
    let item = later(&rig, &job).await;
    let lesson = kept(&rig, &job, item).await;

    let filed = rig.fleet.file_lesson(lesson.clone()).await.expect("filed");
    assert_eq!(filed.state.as_wire(), "agreed");
    let issue = filed.issue_filed.expect("the issue");
    assert_eq!(beads.bead(&issue).expect("in the tracker").title, "Bare vitest ran every suite");
    assert!(read(&rig, &job).await.later.is_empty(), "the Later item is settled with it");

    assert_eq!(rig.fleet.file_lesson(lesson.clone()).await.expect("as it stands").issue_filed, Some(issue));
    assert_eq!(beads.open_issues("/").expect("read").len(), 1, "pressed twice, filed once");
    let other = Arc::clone(&rig.fleet).start_lesson_session(lesson).await.expect_err("answered another way");
    assert_eq!(code(other), (409, "fleet.lesson_not_open".to_string()));
}

#[tokio::test]
async fn an_item_the_tracker_refuses_stays_open_and_one_in_a_repository_with_none_is_refused() {
    let beads = Arc::new(FakeBeads::on(&FakeBeadsRemote::new()));
    let rig = machine("mac-a", &beads).await;
    let job = rig.start().await;
    let lesson = kept(&rig, &job, line(Some(LessonReader::Owner))).await;
    beads.set_refusing(true);
    assert_eq!(code(rig.fleet.file_lesson(lesson.clone()).await.expect_err("refused")), (500, "fleet.lesson_not_filed".to_string()));
    beads.set_refusing(false);
    assert!(rig.fleet.file_lesson(lesson).await.expect("open again").issue_filed.is_some());

    let rig = rig_placing(None);
    let job = rig.start().await;
    let lesson = kept(&rig, &job, line(Some(LessonReader::Owner))).await;
    assert_eq!(code(rig.fleet.file_lesson(lesson).await.expect_err("no tracker")), (422, "fleet.lesson_not_filable".to_string()));
}

#[tokio::test]
async fn keeping_a_line_for_future_jobs_puts_it_in_the_logbook_with_the_row_that_shows_it() {
    let rig = rig_placing(None);
    let job = rig.start().await;
    let lesson = kept(&rig, &job, line(Some(LessonReader::FutureJobs))).await;

    let answered = rig.fleet.keep_lesson(lesson.clone()).await.expect("kept");
    assert_eq!(answered.state.as_wire(), "accepted");
    let entry = answered.logbook_entry.expect("the entry");
    let book = rig.fleet.get_logbook(Some(rig.root.clone()), None, None).await.expect("read");
    let held = book.entries.iter().find(|one| one.id == entry).expect("in the Logbook");
    assert_eq!(held.text, FACT);
    assert_eq!(held.repository.as_deref(), Some(rig.root.as_str()));
    assert_eq!((held.evidence[0].job_id.as_str(), held.evidence[0].cite.as_str()), (job.as_str(), "tool:1"));
    assert_eq!(rig.fleet.keep_lesson(lesson).await.expect("as it stands").logbook_entry, Some(entry));
}

#[tokio::test]
async fn a_first_mate_item_is_kept_without_an_entry_and_the_owners_is_no_line_to_keep() {
    let rig = rig_placing(None);
    let job = rig.start().await;
    let lesson = kept(&rig, &job, line(Some(LessonReader::FirstMate))).await;
    let answered = rig.fleet.keep_lesson(lesson).await.expect("kept");
    assert_eq!((answered.state.as_wire(), answered.logbook_entry), ("accepted", None));

    let lesson = kept(&rig, &job, line(Some(LessonReader::Owner))).await;
    assert_eq!(code(rig.fleet.keep_lesson(lesson).await.expect_err("his to resolve")), (422, "fleet.lesson_nothing_to_keep".to_string()));
}

#[tokio::test]
async fn dropping_a_later_item_settles_it_and_dropping_another_item_settles_nothing() {
    let rig = rig_placing(None);
    let job = rig.start().await;
    let item = later(&rig, &job).await;
    let other = kept(&rig, &job, line(Some(LessonReader::FutureJobs))).await;
    let lesson = kept(&rig, &job, item).await;

    rig.fleet.disagree_lesson(other).await.expect("dropped");
    assert_eq!(read(&rig, &job).await.later.len(), 1);
    assert_eq!(rig.fleet.disagree_lesson(lesson).await.expect("dropped").state.as_wire(), "discarded");
    assert!(read(&rig, &job).await.later.is_empty());
}

/// Kit is no repository, so its Job starts where the retro's own did.
#[tokio::test]
async fn a_kit_item_is_resolved_by_a_job_in_the_repository_its_own_job_worked_in() {
    let rig = rig_placing(None);
    let job = rig.start().await;
    let lesson = kept(&rig, &job, RetroLine { lands_in: Some(LandsIn::Kit), ..line(Some(LessonReader::Owner)) }).await;
    let started = Arc::clone(&rig.fleet).start_lesson_session(lesson).await.expect("started");
    assert!(started.brief.contains("The fix is in Kit"), "{}", started.brief);
    assert_eq!(started.lesson.session_proposed.as_deref(), Some(started.session_id.as_str()));
    let record = read(&rig, &SessionId::carried(started.session_id)).await;
    assert_eq!(record.manifest_id, read(&rig, &job).await.manifest_id);
}

/// The record a retro is written from has the Job's first message, its pull requests and its Later items.
#[tokio::test]
async fn a_retros_record_has_the_brief_the_pull_requests_and_the_later_items() {
    let rig = rig_placing(None);
    let job = rig.start().await;
    rig.send(&job, "Fix the base and update the page.").await;
    // Said on the rig's clock: one said after the retro's `until` is left out of the record.
    let said = rig.fleet.now().as_str().to_string();
    assert!(rig.fleet.later_kept(job.as_str(), &[SLOW.to_string()], &said).await);
    let now = rig.fleet.now().as_str().to_string();
    let pull = KeptAttachment {
        holder: Holder::session(job.as_str()),
        kind: fleet::pull_requesting::PR.into(),
        manifest_id: rig.manifest.as_str().to_string(),
        target: "812".to_string(),
        state: AttachmentState::Spent,
        detail: [("state".to_string(), "merged".to_string())].into(),
        since: now.clone(),
        changed_at: now,
    };
    rig.fleet.store().lock().await.attach(&pull, false).expect("attached");

    let record = rig.fleet.get_session_retro(job.as_str().to_string(), None).await.expect("read").record;
    assert_eq!(record.brief.expect("the brief").said, "Fix the base and update the page.");
    assert_eq!((record.landed[0].cite.as_str(), record.landed[0].state.as_deref()), ("pr:812", Some("merged")));
    assert_eq!((record.laters[0].cite.as_str(), record.laters[0].how.as_deref()), ("later:1", None));
    let item = kept(&rig, &job, line(Some(LessonReader::FirstMate))).await;
    let shown = rig.fleet.get_session_retro(job.as_str().to_string(), None).await.expect("read").items;
    assert_eq!((shown[0].id.as_str(), shown[0].reader.map(|reader| reader.as_wire())), (item.as_str(), Some("first_mate")));
    assert_eq!(shown[0].state, Some(LessonState::from(core_model::LessonState::Open)));
}

/// His items, ticked together, are one Job: one brief lists each, and every item stands with that Job.
#[tokio::test]
async fn three_items_start_one_job_with_one_brief_and_a_second_press_starts_nothing() {
    let rig = rig_placing(None);
    let job = rig.start().await;
    let mut lessons = Vec::new();
    for title in ["Bare vitest ran every suite", "The slot was not named", "The brief was sent twice"] {
        lessons.push(kept(&rig, &job, RetroLine { title: Some(title.to_string()), ..line(Some(LessonReader::Owner)) }).await);
    }
    let before = jobs(&rig).await;

    let started = Arc::clone(&rig.fleet).start_lessons_session(lessons.clone()).await.expect("started");
    assert_eq!(jobs(&rig).await, before + 1, "one Job");
    assert_eq!(started.lessons.iter().map(|one| one.id.clone()).collect::<Vec<_>>(), lessons);
    for lesson in &started.lessons {
        assert_eq!((lesson.state.as_wire(), lesson.session_proposed.as_deref()), ("agreed", Some(started.session_id.as_str())));
    }
    for (at, title) in ["1. Bare vitest ran every suite", "2. The slot was not named", "3. The brief was sent twice"].iter().enumerate() {
        assert!(started.brief.contains(title), "item {at} is in the brief: {}", started.brief);
    }
    assert!(started.brief.ends_with(fleet_retro::starting::NO_CLEANUP_QUEUE), "no cleanup queue, so the Job asks first: {}", started.brief);
    assert!(started.filed.is_empty());
    assert!(started.brief.contains(FACT) && started.brief.contains("The agent waited on the browser suite."), "{}", started.brief);
    let record = read(&rig, &SessionId::carried(started.session_id.clone())).await;
    assert_eq!(record.manifest_id, read(&rig, &job).await.manifest_id);

    let again = Arc::clone(&rig.fleet).start_lessons_session(lessons.clone()).await.expect("as it stands");
    assert_eq!((again.session_id.as_str(), again.brief.as_str()), (started.session_id.as_str(), started.brief.as_str()));
    assert_eq!(jobs(&rig).await, before + 1, "pressed twice, one Job");
    let one = Arc::clone(&rig.fleet).start_lesson_session(lessons[1].clone()).await.expect("the one Job");
    assert_eq!(one.session_id, started.session_id, "Resolve alone on one of them answers with the same Job");
}

/// Every item is checked before any is claimed, so a refusal leaves each open.
#[tokio::test]
async fn items_in_two_repositories_or_one_not_open_are_refused_and_stay_open() {
    let rig = rig_placing(None);
    let job = rig.start().await;
    let open = kept(&rig, &job, line(Some(LessonReader::Owner))).await;
    let dropped = kept(&rig, &job, line(Some(LessonReader::Owner))).await;
    rig.fleet.disagree_lesson(dropped.clone()).await.expect("dropped");
    let refused = Arc::clone(&rig.fleet).start_lessons_session(vec![open.clone(), dropped]).await.expect_err("not open");
    assert_eq!(code(refused), (422, "fleet.lessons_not_open".to_string()));

    let elsewhere = rig.start().await;
    {
        let mut store = rig.fleet.store().lock().await;
        let moved = store::KeptSession { manifest_id: Some("01SECONDMANIFEST".to_string()), ..store.session(elsewhere.as_str()).expect("read").expect("kept") };
        store.keep_session(&moved).expect("moved");
    }
    let other = kept(&rig, &elsewhere, line(Some(LessonReader::Owner))).await;
    let before = jobs(&rig).await;
    let refused = Arc::clone(&rig.fleet).start_lessons_session(vec![open.clone(), other]).await.expect_err("two repositories");
    assert_eq!(code(refused), (422, "fleet.lessons_in_two_repositories".to_string()));
    assert_eq!(jobs(&rig).await, before, "no Job");

    let none = Arc::clone(&rig.fleet).start_lessons_session(Vec::new()).await.expect_err("none named");
    assert_eq!(code(none), (422, "fleet.lessons_none_named".to_string()));
    let alone = Arc::clone(&rig.fleet).start_lessons_session(vec![open]).await.expect("each was left open");
    assert_eq!(alone.lessons[0].state.as_wire(), "agreed");
}

/// The ids of `titles`, kept as the items of one retro of `job`, in order.
async fn kept_together(rig: &Rig, job: &SessionId, titles: &[&str]) -> Vec<String> {
    let lines: Vec<RetroLine> = titles.iter().map(|title| RetroLine { title: Some(title.to_string()), ..line(Some(LessonReader::Owner)) }).collect();
    let mut store = rig.fleet.store().lock().await;
    let retro = store.record_session_retro(job.as_str(), None, AT, "m", None, &lines, &Timestamp::from_rfc3339(AT)).expect("kept");
    (0..titles.len()).map(|at| session_lesson_id(job.as_str(), retro, at)).collect()
}

/// Lets a held queue go however the test ends, so a failed assertion does not leave `bd` waiting forever.
struct LetGo(Arc<FakeCleanupQueue>);

impl Drop for LetGo {
    fn drop(&mut self) {
        self.0.release();
    }
}

/// Where each item stands in the cleanup queue, as the retro reads now.
async fn filing(rig: &Rig, job: &SessionId) -> Vec<Option<(ipc::FiledHow, Option<String>)>> {
    let retro = rig.fleet.get_session_retro(job.as_str().to_string(), None).await.expect("read");
    retro.items.iter().map(|item| item.cleanup_filing.as_ref().map(|one| (one.how, one.issue.clone()))).collect()
}

/// [`filing`] once no item is `filing`.
async fn landed(rig: &Rig, job: &SessionId) -> Vec<Option<(ipc::FiledHow, Option<String>)>> {
    for _ in 0..500 {
        let now = filing(rig, job).await;
        if !now.iter().flatten().any(|(how, _)| *how == ipc::FiledHow::Filing) {
            return now;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("still filing: {:?}", filing(rig, job).await);
}

/// His ticked items, where the repository keeps a cleanup queue: the press is answered before `bd` is done, every
/// item `filing`, and then each is filed there, or added to the open issue that says it already, and no Job starts.
#[tokio::test]
async fn with_a_cleanup_queue_the_press_answers_at_once_and_each_item_steps_from_filing_to_filed() {
    let queue = Arc::new(FakeCleanupQueue::empty().holding("cleanup-0", "The slot was not named"));
    let planted = Arc::clone(&queue);
    let rig = rig_fitted(move |fittings| fittings.trackers = Arc::new(FakeTrackers::empty().with_cleanup(planted)));
    let job = rig.start().await;
    let lessons = kept_together(&rig, &job, &["Bare vitest ran every suite", "The slot was not named"]).await;
    let retro = rig.fleet.get_session_retro(job.as_str().to_string(), None).await.expect("read");
    assert!(retro.items.iter().all(|item| item.for_cleanup), "each item says Start files it");
    let before = jobs(&rig).await;

    queue.hold();
    let _let_go = LetGo(Arc::clone(&queue));
    let answered = Arc::clone(&rig.fleet).start_lessons_session(lessons.clone()).await.expect("answered");
    assert!(queue.filed().is_empty() && queue.comments().is_empty(), "answered while bd is still running");
    assert_eq!(jobs(&rig).await, before, "no Job");
    assert!(answered.session_id.is_empty() && answered.brief.is_empty());
    assert!(answered.filed.iter().all(|one| one.how == ipc::FiledHow::Filing && one.issue.is_none()), "{:?}", answered.filed);
    assert_eq!(answered.filed.iter().map(|one| one.lesson_id.clone()).collect::<Vec<_>>(), lessons);
    assert!(answered.lessons.iter().all(|one| one.state.as_wire() == "agreed"), "claimed, so a second press takes none");
    assert_eq!(filing(&rig, &job).await, [Some((ipc::FiledHow::Filing, None)), Some((ipc::FiledHow::Filing, None))]);

    queue.release();
    assert_eq!(
        landed(&rig, &job).await,
        [Some((ipc::FiledHow::Filed, Some("cleanup-1".to_string()))), Some((ipc::FiledHow::Added, Some("cleanup-0".to_string())))]
    );
    assert_eq!(jobs(&rig).await, before, "still no Job");
    let bug = &queue.filed()[0];
    assert_eq!((bug.title.as_str(), bug.priority), ("Bare vitest ran every suite", 2));
    assert!(bug.body.contains("The agent waited on the browser suite.") && bug.body.contains(FACT), "{}", bug.body);
    assert_eq!(queue.filed().len(), 1, "the matching item filed nothing new");
    let (on, said) = &queue.comments()[0];
    assert_eq!(on, "cleanup-0");
    assert!(said.contains("The slot was not named") && said.contains("It is from the retro of"), "{said}");
    let retro = rig.fleet.get_session_retro(job.as_str().to_string(), None).await.expect("read");
    for (item, issue) in retro.items.iter().zip(["cleanup-1", "cleanup-0"]) {
        assert_eq!((item.state.map(|state| state.as_wire()), item.issue_filed.as_deref()), (Some("agreed"), Some(issue)));
    }
}

/// One item the tracker refuses is open again with its reason, and the others are filed.
#[tokio::test]
async fn an_item_the_cleanup_queue_refuses_is_open_with_its_reason_and_the_rest_carry_on() {
    let queue = Arc::new(FakeCleanupQueue::empty().refusing("The slot was not named"));
    let planted = Arc::clone(&queue);
    let rig = rig_fitted(move |fittings| fittings.trackers = Arc::new(FakeTrackers::empty().with_cleanup(planted)));
    let job = rig.start().await;
    let lessons = kept_together(&rig, &job, &["The slot was not named", "Bare vitest ran every suite"]).await;
    Arc::clone(&rig.fleet).start_lessons_session(lessons).await.expect("answered");
    let now = landed(&rig, &job).await;
    assert_eq!(now[0].as_ref().map(|(how, _)| *how), Some(ipc::FiledHow::Refused));
    assert_eq!(now[1], Some((ipc::FiledHow::Filed, Some("cleanup-1".to_string()))), "the next one carried on");
    let retro = rig.fleet.get_session_retro(job.as_str().to_string(), None).await.expect("read");
    assert_eq!(retro.items[0].state.map(|state| state.as_wire()), Some("open"));
    let why = retro.items[0].cleanup_filing.as_ref().and_then(|one| one.why.clone()).unwrap_or_default();
    assert!(why.contains("the fake bd refused it"), "{why}");
}
