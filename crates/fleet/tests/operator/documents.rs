//! The claim, written before the code: **a Job's document, the HTML page it writes to
//! `.armada/documents/`, is kept as a revision each time a write changes it, is one artifact on the
//! Job's ledger whose `revisions` name them oldest first, and a sketch in it that `show_sketch` would
//! refuse is told to the Job once for that revision, while the write is never refused.**

use adapter_traits::{CallDetail, DroneEvent};
use ipc::{SessionId, SessionRow};

use fleet_support::session_host::{eventually, rig_placing, Rig};
use fleet::test_support::tmp::TempDir;
use fleet::session_host::document_page::{sketches_in, title_of};
use fleet::session_host::documents::{keep, page_name, revisions_in, sketches_that_will_not_draw};

const GOOD: &str = r#"{"nodes":[{"id":"a","kind":"box","x":0,"y":0,"title":"Bay"}],"edges":[]}"#;
const BAD: &str = r#"{"nodes":[],"edges":[]}"#;

fn page(title: &str, scenes: &[(&str, &str)]) -> String {
    let sketches: String = scenes
        .iter()
        .map(|(name, scene)| {
            format!(r#"<armada-sketch title="{name}"><script type="application/json">{scene}</script></armada-sketch>"#)
        })
        .collect();
    format!(r#"<html><head><title>{title}</title>{ASKS}</head><body><h1>Other</h1><p>What he decides.</p>{sketches}</body></html>"#)
}

/// The mark that makes a page ask his approval. Without it a page is for reading.
const ASKS: &str = r#"<meta name="armada-review" content="approve">"#;

/// A page for reading: no mark.
fn reading(title: &str) -> String {
    format!("<html><head><title>{title}</title></head><body><p>Findings.</p></body></html>")
}

#[test]
fn a_page_is_titled_by_its_title_then_its_first_heading_then_its_file() {
    assert_eq!(title_of("<title> Lease  &amp; clock </title><h1>x</h1>", "/r/.armada/documents/a.html"), "Lease & clock");
    assert_eq!(title_of("<body><H1 class=a>Why <em>leases</em> end</H1></body>", "/r/.armada/documents/a.html"), "Why leases end");
    assert_eq!(title_of("<title> </title><p>none</p>", "/r/.armada/documents/slot-lease.html"), "slot-lease");
}

#[test]
fn every_sketch_of_a_page_is_found_in_order_by_its_script_else_its_scene_attribute() {
    let html = format!(
        r#"<armada-sketch title="One"><script type="application/json">{GOOD}</script></armada-sketch>
           <p>between</p>
           <armada-sketch scene='{{"nodes":[],"edges":[]}}'></armada-sketch>"#
    );
    let found = sketches_in(&html);
    assert_eq!(found.len(), 2);
    assert_eq!((found[0].title.as_deref(), found[0].scene.as_str()), (Some("One"), GOOD));
    assert_eq!((found[1].title.as_deref(), found[1].scene.as_str()), (None, BAD));
}

#[test]
fn a_sketch_that_draws_tells_nothing_and_one_that_does_not_is_named_with_the_validators_words() {
    let path = "/r/.armada/documents/a.html";
    assert_eq!(sketches_that_will_not_draw(&page("T", &[("Ok", GOOD)]), path), None);
    assert_eq!(sketches_that_will_not_draw("<p>no sketches</p>", path), None);

    let told = sketches_that_will_not_draw(&page("T", &[("Ok", GOOD), ("Empty", BAD)]), path).expect("one is bad");
    assert!(told.starts_with(&format!("In the page {path}, sketch 2 of 2 (\"Empty\") will not draw: ")), "{told}");
    assert!(told.contains("`nodes` is empty"), "{told}");
    assert!(!told.contains('\n') && !told.contains('\u{2014}'), "{told}");

    let broken = sketches_that_will_not_draw(&page("T", &[("Cut", "{\"nodes\": [")]), path).expect("not JSON");
    assert!(broken.contains("the scene is not JSON"), "{broken}");
}

#[test]
fn two_identical_writes_keep_one_revision_and_a_changed_write_adds_the_next() {
    let home = TempDir::new();
    let folder = home.path().join("kept");
    assert_eq!(keep(&folder, b"one", "html").unwrap().map(|kept| kept.len()), Some(1));
    assert_eq!(keep(&folder, b"one", "html").unwrap(), None);
    let kept = keep(&folder, b"two", "html").unwrap().expect("changed");
    assert_eq!(kept, revisions_in(&folder, "html"));
    assert_eq!(kept.len(), 2);
    assert_eq!(std::fs::read(&kept[0]).unwrap(), b"one");
    assert_eq!(std::fs::read(&kept[1]).unwrap(), b"two");
    // Back to what the first held is still a change from the newest.
    assert_eq!(keep(&folder, b"one", "html").unwrap().map(|kept| kept.len()), Some(3));
}

pub(super) async fn writes(rig: &Rig, at: usize, path: &str, call: &str, tool: &str, detail: &str) {
    rig.stand_in.says(
        at,
        vec![
            DroneEvent::Called { tool: tool.into(), call: call.into(), detail: CallDetail::of(&format!("{path}{detail}")) },
            DroneEvent::Answered { call: call.into(), failed: false },
        ],
    );
}

/// The Job's page of the file name `path` has, wherever it was written: a Job holds one a file name, at Fleet's copy.
pub(super) fn page_row<'a>(record: &'a ipc::SessionRecord, path: &str) -> Option<&'a ipc::Attachment> {
    let name = page_name(path);
    record.attachments.iter().find(|one| one.kind == "artifact" && one.detail.get("form").is_some_and(|form| form == "document") && page_name(&one.target) == name)
}

/// The id of the Job's page of the file name `path` has: Fleet's copy, and `path` where the Job holds none.
pub(super) fn page_id(record: &ipc::SessionRecord, path: &str) -> String {
    page_row(record, path).map_or_else(|| path.to_string(), |one| one.target.clone())
}

pub(super) fn revisions_of(record: &ipc::SessionRecord, path: &str) -> Option<Vec<String>> {
    let one = page_row(record, path)?;
    assert_eq!(one.detail.get("form").map(String::as_str), Some("document"));
    Some(ipc::decode("revisions", one.detail.get("revisions")?.as_bytes()).expect("a list of paths"))
}

pub(super) async fn record_of(rig: &Rig, id: &SessionId) -> ipc::SessionRecord {
    use api::Sessions;
    let listed = rig.fleet.list_sessions(None, None, None).await.unwrap().sessions;
    listed.into_iter().find(|one| &one.id == id).expect("listed")
}

fn sketch_notices(rows: &[SessionRow]) -> usize {
    rows.iter()
        .filter(|row| matches!(row, SessionRow::Message { notice: Some(word), .. } if word == "document_sketch"))
        .count()
}

#[tokio::test]
async fn a_documents_writes_are_revisions_of_one_row_and_a_bad_sketch_is_told_once_per_revision() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.send(&id, "write it up").await;
    rig.stand_in.init(0);
    let work = TempDir::new();
    let file = work.path().join(".armada/documents/lease.html");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let path = file.to_string_lossy().into_owned();

    // The first write holds a sketch that draws: a row and a revision, and no word to the Job.
    std::fs::write(&file, page("Lease expiry", &[("Clock", GOOD)])).unwrap();
    writes(&rig, 0, &path, "toolu_1", "Write", " +10").await;
    eventually(|| async { revisions_of(&record_of(&rig, &id).await, &path).is_some_and(|kept| kept.len() == 1) }).await;
    let record = record_of(&rig, &id).await;
    let row = page_row(&record, &path).unwrap();
    assert_eq!(row.detail["title"], "Lease expiry");
    assert_eq!(sketch_notices(&rig.rows(&id).await), 0);

    // The same bytes again keep nothing; an edit that breaks the sketch is the second revision, told once.
    writes(&rig, 0, &path, "toolu_2", "Edit", " +1 -1").await;
    std::fs::write(&file, page("Lease expiry", &[("Clock", GOOD), ("Empty", BAD)])).unwrap();
    writes(&rig, 0, &path, "toolu_3", "MultiEdit", "").await;
    eventually(|| async { revisions_of(&record_of(&rig, &id).await, &path).is_some_and(|kept| kept.len() == 2) }).await;
    eventually(|| async { sketch_notices(&rig.rows(&id).await) == 1 }).await;

    let record = record_of(&rig, &id).await;
    let kept = revisions_of(&record, &path).unwrap();
    assert!(std::fs::read_to_string(&kept[0]).unwrap().contains("Clock"));
    assert!(std::fs::read_to_string(&kept[1]).unwrap().contains("Empty"));
    let home = rig.fleet.page_home(id.as_str(), &path);
    assert_eq!(record.attachments.iter().filter(|one| one.target == home).count(), 1);

    // A write that fixes it is a third revision and tells nothing more.
    std::fs::write(&file, page("Lease expiry", &[("Clock", GOOD), ("Empty", GOOD)])).unwrap();
    writes(&rig, 0, &path, "toolu_4", "Write", " +12").await;
    eventually(|| async { revisions_of(&record_of(&rig, &id).await, &path).is_some_and(|kept| kept.len() == 3) }).await;
    assert_eq!(sketch_notices(&rig.rows(&id).await), 1);
}

/// What the phone reads of a page: the revisions the Job kept, under the same limit as a shown file, and
/// no other file, whichever Job asks.
#[tokio::test]
async fn a_job_reads_back_the_revisions_it_kept_and_no_other_page() {
    let rig = rig_placing(None);
    let (first, at) = a_job(&rig).await;
    let (file, path) = page_at_root(&rig, "lease.html");
    let written = page("Lease", &[]);
    std::fs::write(&file, &written).unwrap();
    writes(&rig, at, &path, "toolu_1", "Write", " +10").await;
    eventually(|| async { revisions_of(&record_of(&rig, &first).await, &path).is_some_and(|kept| kept.len() == 1) }).await;
    let kept = revisions_of(&record_of(&rig, &first).await, &path).unwrap().remove(0);

    match rig.fleet.shown_file_read(first.as_str(), &kept).await.unwrap() {
        api::ShownFile::Text(read) => assert_eq!((read.path, read.text), (kept.clone(), written)),
        other => panic!("text, got {other:?}"),
    }

    let large = page(&"x".repeat(1024 * 1024), &[]);
    std::fs::write(&file, &large).unwrap();
    writes(&rig, at, &path, "toolu_2", "Write", " +10").await;
    eventually(|| async { revisions_of(&record_of(&rig, &first).await, &path).is_some_and(|kept| kept.len() == 2) }).await;
    let newest = revisions_of(&record_of(&rig, &first).await, &path).unwrap().remove(1);
    let read = rig.fleet.shown_file_read(first.as_str(), &newest).await.unwrap();
    assert_eq!(read, api::ShownFile::TooLarge { bytes: large.len() as u64 });

    let (never, never_path) = page_at_root(&rig, "never.html");
    std::fs::write(&never, page("Never", &[])).unwrap();
    let (other, _) = a_job(&rig).await;
    for (job, asked) in [(&first, &path), (&first, &never_path), (&other, &kept)] {
        let read = rig.fleet.shown_file_read(job.as_str(), asked).await;
        assert!(matches!(&read, Err(api::Refusal::NotFound(why)) if why.code == "fleet.shown_file_not_shown"), "{asked}: {read:?}");
    }
}

#[tokio::test]
async fn a_page_changed_outside_write_and_edit_is_kept_when_the_turn_ends() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.send(&id, "write it up").await;
    rig.stand_in.init(0);
    // The page is under the session's own directory, which is what the turn's end reads.
    assert_eq!(record_of(&rig, &id).await.cwd, rig.root);
    let file = std::path::Path::new(&rig.root).join(".armada/documents/notes/lease.html");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let path = file.to_string_lossy().into_owned();

    std::fs::write(&file, page("Lease expiry", &[])).unwrap();
    writes(&rig, 0, &path, "toolu_1", "Write", " +10").await;
    eventually(|| async { revisions_of(&record_of(&rig, &id).await, &path).is_some_and(|kept| kept.len() == 1) }).await;

    // A script run through Bash changes the page: no Write or Edit names it, and the turn's end keeps it.
    std::fs::write(&file, page("Lease expiry, rewritten", &[])).unwrap();
    rig.stand_in.says(
        0,
        vec![
            DroneEvent::Called { tool: "Bash".into(), call: "toolu_2".into(), detail: CallDetail::of("python3 rewrite.py") },
            DroneEvent::Answered { call: "toolu_2".into(), failed: false },
        ],
    );
    rig.stand_in.finishes(0, "Rewritten.");
    eventually(|| async { revisions_of(&record_of(&rig, &id).await, &path).is_some_and(|kept| kept.len() == 2) }).await;
    let kept = revisions_of(&record_of(&rig, &id).await, &path).unwrap();
    assert!(std::fs::read_to_string(&kept[1]).unwrap().contains("rewritten"));

    // A turn that leaves the page as it was keeps no third: the next change is the third.
    rig.send(&id, "anything else?").await;
    rig.stand_in.finishes(0, "No.");
    eventually(|| async { matches!(rig.turn(&id).await, ipc::SessionTurn::Idle) }).await;
    std::fs::write(&file, page("Lease expiry, third", &[])).unwrap();
    rig.send(&id, "once more").await;
    rig.stand_in.finishes(0, "Done.");
    eventually(|| async { revisions_of(&record_of(&rig, &id).await, &path).is_some_and(|kept| kept.len() == 3) }).await;
    let kept = revisions_of(&record_of(&rig, &id).await, &path).unwrap();
    assert!(std::fs::read_to_string(&kept[1]).unwrap().contains("rewritten"));
    assert!(std::fs::read_to_string(&kept[2]).unwrap().contains("third"));
}

#[tokio::test]
async fn a_write_the_tool_failed_keeps_nothing() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.send(&id, "write it up").await;
    rig.stand_in.init(0);
    let work = TempDir::new();
    let folder = work.path().join(".armada/documents");
    std::fs::create_dir_all(&folder).unwrap();
    let (failed, answered) = (folder.join("failed.html"), folder.join("answered.html"));
    std::fs::write(&failed, page("A", &[])).unwrap();
    std::fs::write(&answered, page("B", &[])).unwrap();
    let (failed, answered) = (failed.to_string_lossy().into_owned(), answered.to_string_lossy().into_owned());
    let called = |path: &str, call: &str| DroneEvent::Called {
        tool: "Write".into(),
        call: call.into(),
        detail: CallDetail::of(&format!("{path} +3")),
    };
    rig.stand_in.says(
        0,
        vec![
            called(&failed, "toolu_1"),
            DroneEvent::Answered { call: "toolu_1".into(), failed: true },
            called(&answered, "toolu_2"),
            DroneEvent::Answered { call: "toolu_2".into(), failed: false },
        ],
    );
    eventually(|| async { revisions_of(&record_of(&rig, &id).await, &answered).is_some() }).await;
    assert_eq!(revisions_of(&record_of(&rig, &id).await, &failed), None);
}

/// A Job at the rig's root with its process up, and the index of that process.
pub(super) async fn a_job(rig: &Rig) -> (SessionId, usize) {
    let id = rig.start().await;
    rig.send(&id, "write it up").await;
    let at = process_at(rig, &id).await;
    rig.stand_in.init(at);
    (id, at)
}

async fn process_at(rig: &Rig, id: &SessionId) -> usize {
    eventually(|| async { rig.stand_in.starts().iter().any(|one| one.session == id.as_str()) }).await;
    rig.stand_in.starts().iter().position(|one| one.session == id.as_str()).unwrap()
}

/// A page under the rig's root, its folder made, and its path.
pub(super) fn page_at_root(rig: &Rig, name: &str) -> (std::path::PathBuf, String) {
    let file = std::path::Path::new(&rig.root).join(".armada/documents").join(name);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let path = file.to_string_lossy().into_owned();
    (file, path)
}

/// Ends the Job's turn and waits out the sweep it starts: pages are read in name order, so a new page
/// named last is kept once every page before it was read.
pub(super) async fn turn_swept(rig: &Rig, id: &SessionId, at: usize, last: &str) {
    let (file, path) = page_at_root(rig, last);
    std::fs::write(&file, page(last, &[])).unwrap();
    rig.stand_in.finishes(at, "Read it.");
    eventually(|| async { revisions_of(&record_of(rig, id).await, &path).is_some() }).await;
}

/// Job `old` handed on, once it has ended, and the new Job with its process up.
async fn handed_on(rig: &Rig, old: &SessionId) -> (SessionId, usize) {
    use api::Sessions;
    rig.fleet.handed_on(old.as_str(), None).await;
    eventually(|| async { record_of(rig, old).await.state == ipc::SessionState::Ended }).await;
    let listed = rig.fleet.list_sessions(None, None, None).await.unwrap().sessions;
    let new = listed.into_iter().find(|one| one.id != *old).expect("the new job").id;
    let at = process_at(rig, &new).await;
    rig.stand_in.init(at);
    (new, at)
}

/// Whether the page waits on him: by its own item, or, kept before each ask was its own item, as a part of the
/// artifact it joined (`artifact_parts.rs`).
pub(super) fn waits_on(record: &ipc::SessionRecord, path: &str) -> bool {
    if record.waiting_for.iter().any(|one| one.id == format!("document:{}", page_id(record, path))) {
        return true;
    }
    let part = page_row(record, path);
    let asks = part.is_some_and(|one| one.detail.get("asked").map(String::as_str) == Some("true") && !one.detail.contains_key("settled"));
    let root = part.and_then(|one| one.detail.get(ipc::ARTIFACT_IN));
    asks && root.is_some_and(|root| record.waiting_for.iter().any(|one| &one.id == root))
}

#[tokio::test]
async fn a_page_handed_on_keeps_its_revisions_and_answer_until_a_real_edit_asks_again() {
    use api::Sessions;
    let rig = rig_placing(None);
    let (old, at) = a_job(&rig).await;
    let (file, path) = page_at_root(&rig, "lease.html");
    std::fs::write(&file, page("Lease", &[("Clock", GOOD)])).unwrap();
    writes(&rig, at, &path, "toolu_1", "Write", " +10").await;
    eventually(|| async { revisions_of(&record_of(&rig, &old).await, &path).is_some_and(|kept| kept.len() == 1) }).await;
    std::fs::write(&file, page("Lease, second", &[("Clock", GOOD)])).unwrap();
    writes(&rig, at, &path, "toolu_2", "Write", " +10").await;
    eventually(|| async { revisions_of(&record_of(&rig, &old).await, &path).is_some_and(|kept| kept.len() == 2) }).await;
    let approve = fleet_support::document_answers::answer(&old, &path, "2", ipc::DocumentHow::Approved, None);
    std::sync::Arc::clone(&rig.fleet).answer_document(approve).await.unwrap();

    let (new, at) = handed_on(&rig, &old).await;

    // Its first turn only read the page: it holds the second revision, answered, and nothing asks.
    turn_swept(&rig, &new, at, "zz.html").await;
    let record = record_of(&rig, &new).await;
    let row = page_row(&record, &path).expect("the page came with the job");
    assert_eq!(row.detail.get("revision").map(String::as_str), Some("2"), "{:?}", row.detail);
    assert_eq!(row.detail.get("settled").map(String::as_str), Some("approved"), "{:?}", row.detail);
    assert!(!waits_on(&record, &path), "{:?}", record.waiting_for);

    // A real edit is the third revision of the same history, and asks again.
    std::fs::write(&file, page("Lease, third", &[("Clock", GOOD)])).unwrap();
    writes(&rig, at, &path, "toolu_3", "Write", " +10").await;
    eventually(|| async { revisions_of(&record_of(&rig, &new).await, &path).is_some_and(|kept| kept.len() == 3) }).await;
    let record = record_of(&rig, &new).await;
    let kept = revisions_of(&record, &path).unwrap();
    assert!(std::fs::read_to_string(&kept[1]).unwrap().contains("second"));
    assert!(std::fs::read_to_string(&kept[2]).unwrap().contains("third"));
    assert!(!page_row(&record, &path).unwrap().detail.contains_key("settled"));
    assert!(waits_on(&record, &path), "{:?}", record.waiting_for);
}

#[tokio::test]
async fn a_page_another_job_left_in_the_checkout_is_not_raised_until_this_job_changes_it() {
    let rig = rig_placing(None);
    let (first, at) = a_job(&rig).await;
    let (file, path) = page_at_root(&rig, "lease.html");
    std::fs::write(&file, page("Lease", &[])).unwrap();
    writes(&rig, at, &path, "toolu_1", "Write", " +10").await;
    eventually(|| async { revisions_of(&record_of(&rig, &first).await, &path).is_some() }).await;

    let (other, at) = a_job(&rig).await;
    turn_swept(&rig, &other, at, "zz.html").await;
    assert_eq!(revisions_of(&record_of(&rig, &other).await, &path), None, "the first job's page, as it left it");

    // A script of this Job's changes it: no Write names it, and the turn's end keeps it as this Job's.
    std::fs::write(&file, page("Lease, changed", &[])).unwrap();
    rig.send(&other, "change it").await;
    rig.stand_in.finishes(at, "Changed.");
    eventually(|| async { revisions_of(&record_of(&rig, &other).await, &path).is_some_and(|kept| kept.len() == 1) }).await;
    assert!(waits_on(&record_of(&rig, &other).await, &path));
}

/// **A page no Job kept is not the next Job's** (armada-0lbi): one copied by hand into a shared checkout before
/// this Job's turn began is left alone at its end, so nothing asks him to approve a page this Job never wrote.
#[tokio::test]
async fn a_page_no_job_kept_copied_before_the_turn_is_not_claimed_at_its_end() {
    let rig = rig_placing(None);
    let (copied, path) = page_at_root(&rig, "lease.html");
    std::fs::write(&copied, page("Lease", &[])).unwrap();

    let (id, at) = a_job(&rig).await;
    turn_swept(&rig, &id, at, "zz.html").await;

    let record = record_of(&rig, &id).await;
    assert_eq!(revisions_of(&record, &path), None, "a page this Job never wrote");
    assert!(!waits_on(&record, &path), "{:?}", record.waiting_for);
}

/// **A page a script changed in the turn a lease moves the Job is kept** (armada-yof): the turn ends with
/// the Job's checkout already the slot, and the page is read where the Job changed it too.
#[tokio::test]
async fn a_page_a_script_changed_in_the_turn_a_lease_moves_the_job_is_kept() {
    let rig = rig_placing(None);
    let (id, at) = a_job(&rig).await;
    let (file, path) = page_at_root(&rig, "lease.html");
    std::fs::write(&file, page("Lease", &[])).unwrap();

    let held = rig.gate(&id, "Edit", &format!(r#"{{"file_path":"{}/src/lib.rs"}}"#, rig.root)).await;
    assert!(format!("{held:?}").contains("Slot"), "the first write leases: {held:?}");
    rig.stand_in.finishes(at, "I will stop here");

    eventually(|| async { revisions_of(&record_of(&rig, &id).await, &path).is_some() }).await;
}

#[tokio::test]
async fn a_page_handed_on_unanswered_still_asks_and_one_dismissed_stays_dismissed() {
    use api::HostedSessions;
    let rig = rig_placing(None);
    let (old, at) = a_job(&rig).await;
    let (dismissed, dismissed_path) = page_at_root(&rig, "dismissed.html");
    std::fs::write(&dismissed, page("Dismissed", &[])).unwrap();
    writes(&rig, at, &dismissed_path, "toolu_2", "Write", " +10").await;
    eventually(|| async { revisions_of(&record_of(&rig, &old).await, &dismissed_path).is_some() }).await;
    let dismiss = ipc::DismissWaiting { session_id: old.clone(), item_id: format!("document:{}", rig.fleet.page_home(old.as_str(), &dismissed_path)), reason: None, misread: false };
    std::sync::Arc::clone(&rig.fleet).dismiss_waiting(dismiss).await.expect("dismissed");
    let (asks, asks_path) = page_at_root(&rig, "asks.html");
    std::fs::write(&asks, page("Asks", &[])).unwrap();
    writes(&rig, at, &asks_path, "toolu_1", "Write", " +10").await;
    eventually(|| async { revisions_of(&record_of(&rig, &old).await, &asks_path).is_some() }).await;

    let (new, at) = handed_on(&rig, &old).await;
    turn_swept(&rig, &new, at, "zz.html").await;

    let record = record_of(&rig, &new).await;
    assert!(waits_on(&record, &asks_path), "{:?}", record.waiting_for);
    assert!(!waits_on(&record, &dismissed_path), "{:?}", record.waiting_for);
    // The old Job keeps its own files: the new Job reads copies under its own folder.
    let (theirs, ours) = (revisions_of(&record_of(&rig, &old).await, &asks_path).unwrap(), revisions_of(&record, &asks_path).unwrap());
    assert_ne!(theirs, ours);
    assert_eq!(std::fs::read(&theirs[0]).unwrap(), std::fs::read(&ours[0]).unwrap());
}

#[tokio::test]
async fn a_write_is_kept_even_with_the_bytes_another_job_left() {
    let rig = rig_placing(None);
    let (first, at) = a_job(&rig).await;
    let (file, path) = page_at_root(&rig, "lease.html");
    std::fs::write(&file, page("Lease", &[])).unwrap();
    writes(&rig, at, &path, "toolu_1", "Write", " +10").await;
    eventually(|| async { revisions_of(&record_of(&rig, &first).await, &path).is_some() }).await;

    let (other, at) = a_job(&rig).await;
    writes(&rig, at, &path, "toolu_2", "Write", " +10").await;
    eventually(|| async { revisions_of(&record_of(&rig, &other).await, &path).is_some_and(|kept| kept.len() == 1) }).await;
}

#[test]
fn a_page_asks_only_where_its_head_carries_the_review_mark() {
    assert!(fleet::session_host::document_page::asks_approval(&page("T", &[])));
    assert!(fleet::session_host::document_page::asks_approval(r#"<META content='Approve' Name="armada-review"/>"#));
    assert!(!fleet::session_host::document_page::asks_approval(&reading("T")));
    assert!(!fleet::session_host::document_page::asks_approval(r#"<meta name="armada-review" content="read">"#));
    assert!(!fleet::session_host::document_page::asks_approval(r#"<meta name="description" content="approve">"#));
    assert!(!fleet::session_host::document_page::asks_approval("<p>armada-review approve</p>"));
}

pub(super) fn asked(record: &ipc::SessionRecord, path: &str) -> Option<String> {
    page_row(record, path)?.detail.get("asked").cloned()
}

/// **A page is for reading unless it asks.** Its revision is kept and reaches the thread, but nothing waits on
/// him and an answer to it is refused; the page beside it that carries the mark asks as before.
#[tokio::test]
async fn a_reading_pages_revision_asks_nothing_and_a_marked_page_asks() {
    use api::Sessions;
    let rig = rig_placing(None);
    let (id, at) = a_job(&rig).await;
    let (read_file, read_path) = page_at_root(&rig, "status.html");
    std::fs::write(&read_file, reading("What is waiting")).unwrap();
    writes(&rig, at, &read_path, "toolu_1", "Write", " +10").await;
    let (ask_file, ask_path) = page_at_root(&rig, "design.html");
    std::fs::write(&ask_file, page("Design", &[])).unwrap();
    writes(&rig, at, &ask_path, "toolu_2", "Write", " +10").await;
    eventually(|| async {
        let record = record_of(&rig, &id).await;
        revisions_of(&record, &read_path).is_some() && revisions_of(&record, &ask_path).is_some()
    })
    .await;

    let record = record_of(&rig, &id).await;
    assert_eq!(asked(&record, &read_path).as_deref(), Some("false"));
    assert!(!waits_on(&record, &read_path), "{:?}", record.waiting_for);
    assert_eq!(asked(&record, &ask_path).as_deref(), Some("true"));
    assert!(waits_on(&record, &ask_path), "{:?}", record.waiting_for);

    // A second revision of the reading page still asks nothing.
    std::fs::write(&read_file, reading("What is waiting, later")).unwrap();
    writes(&rig, at, &read_path, "toolu_3", "Write", " +10").await;
    eventually(|| async { revisions_of(&record_of(&rig, &id).await, &read_path).is_some_and(|kept| kept.len() == 2) }).await;
    let record = record_of(&rig, &id).await;
    assert!(!waits_on(&record, &read_path), "{:?}", record.waiting_for);

    let approve = fleet_support::document_answers::answer(&id, &read_path, "2", ipc::DocumentHow::Approved, None);
    let refused = std::sync::Arc::clone(&rig.fleet).answer_document(approve).await;
    assert!(
        matches!(&refused, Err(api::Refusal::Unacceptable(why) | api::Refusal::IllegalMove(why)) if why.code == "fleet.document_not_open" && why.message.contains("for reading")),
        "{refused:?}"
    );
}

/// **A plan group gated on `document_approved` makes a page ask without the mark**, so the gate can close.
#[tokio::test]
async fn an_open_document_approved_gate_makes_an_unmarked_page_ask() {
    use fleet_support::session_plan::{group, plan, recorded, running};
    let rig = rig_placing(None);
    let id = running(&rig).await;
    let gated = ipc::PlanGroupInput {
        gate: ipc::PlanGate::DocumentApproved,
        ..group(None, "Design", "rust-engineer", &["crates/fleet"], &[(None, "Write the design")])
    };
    recorded(&rig, plan(&id, vec![gated])).await;
    let (file, path) = page_at_root(&rig, "design.html");
    std::fs::write(&file, reading("Design")).unwrap();
    writes(&rig, 0, &path, "toolu_1", "Write", " +10").await;
    eventually(|| async { revisions_of(&record_of(&rig, &id).await, &path).is_some() }).await;

    let record = record_of(&rig, &id).await;
    assert_eq!(asked(&record, &path).as_deref(), Some("true"));
    assert!(waits_on(&record, &path), "{:?}", record.waiting_for);
}

/// The claim of the slot move, written before the code: **a page that asks him is Fleet's, kept in its own folder,
/// so the Job's slot given back and reset takes nothing from his Needs you list.**
#[tokio::test]
async fn a_page_waiting_on_him_still_waits_once_its_slot_is_given_back_and_reset() {
    use api::Sessions;
    let rig = rig_placing(None);
    let (id, at) = a_job(&rig).await;
    let (file, path) = page_at_root(&rig, "right-column.html");
    std::fs::write(&file, page("Right column", &[])).unwrap();
    writes(&rig, at, &path, "toolu_1", "Write", " +10").await;
    eventually(|| async { waits_on(&record_of(&rig, &id).await, &path) }).await;

    // The reset of a slot given back: `.armada/` is ignored by git, so the folder goes whole.
    std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap()).unwrap();
    let record = record_of(&rig, &id).await;
    assert!(waits_on(&record, &path), "{:?}", record.waiting_for);
    let row = page_row(&record, &path).expect("the page is still the job's");
    assert!(std::path::Path::new(&row.target).is_file(), "Fleet's copy is where the page lives: {}", row.target);
    let answer = fleet_support::document_answers::answer(&id, &row.target, "1", ipc::DocumentHow::Approved, None);
    std::sync::Arc::clone(&rig.fleet).answer_document(answer).await.expect("he can still approve it");
}

/// **A Job holds one page a file name**: the same name written from another checkout is the next revision of
/// that page, never a second one beside it.
#[tokio::test]
async fn the_same_page_written_from_another_slot_is_the_next_revision_of_one_document() {
    let rig = rig_placing(None);
    let (id, at) = a_job(&rig).await;
    let (file, path) = page_at_root(&rig, "right-column.html");
    std::fs::write(&file, page("Right column", &[])).unwrap();
    writes(&rig, at, &path, "toolu_1", "Write", " +10").await;
    eventually(|| async { revisions_of(&record_of(&rig, &id).await, &path).is_some_and(|kept| kept.len() == 1) }).await;

    let other = TempDir::new();
    let moved = other.path().join(".armada/documents/right-column.html");
    std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
    std::fs::write(&moved, page("Right column, revised", &[])).unwrap();
    let moved_path = moved.to_string_lossy().into_owned();
    writes(&rig, at, &moved_path, "toolu_2", "Write", " +10").await;
    eventually(|| async { revisions_of(&record_of(&rig, &id).await, &moved_path).is_some_and(|kept| kept.len() == 2) }).await;

    let record = record_of(&rig, &id).await;
    let pages: Vec<&ipc::Attachment> = record.attachments.iter().filter(|one| one.kind == "artifact" && page_name(&one.target) == "right-column.html").collect();
    assert_eq!(pages.len(), 1, "{pages:?}");
    assert_ne!(pages[0].target, path, "the id is not the slot it was first written in");
    assert_ne!(pages[0].target, moved_path, "nor the slot it was last written in");
    assert_eq!(record.waiting_for.iter().filter(|one| one.id.starts_with("document:")).count(), 1, "{:?}", record.waiting_for);
}

/// **A page outlasts its Job**: once the Job ends, and once another takes its place, its revisions and Fleet's
/// copy still open, whatever became of the checkout.
#[tokio::test]
async fn a_page_and_its_revisions_still_open_after_its_job_ends_and_another_takes_its_place() {
    let rig = rig_placing(None);
    let (old, at) = a_job(&rig).await;
    let (file, path) = page_at_root(&rig, "lease.html");
    std::fs::write(&file, page("Lease", &[])).unwrap();
    writes(&rig, at, &path, "toolu_1", "Write", " +10").await;
    eventually(|| async { revisions_of(&record_of(&rig, &old).await, &path).is_some() }).await;

    let (new, _) = handed_on(&rig, &old).await;
    std::fs::remove_file(&file).unwrap();
    for job in [&old, &new] {
        let record = record_of(&rig, job).await;
        let row = page_row(&record, &path).unwrap_or_else(|| panic!("{job:?} holds the page"));
        assert!(std::path::Path::new(&row.target).is_file(), "{}", row.target);
        let kept = revisions_of(&record, &path).unwrap();
        assert!(std::fs::read_to_string(&kept[0]).unwrap().contains("Lease"));
    }
    assert!(waits_on(&record_of(&rig, &new).await, &path), "unanswered, it waits on the job that took the place");
}
