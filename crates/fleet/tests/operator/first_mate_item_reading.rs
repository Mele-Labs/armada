//! The claim, written before the code: **the first mate attaches its reading to one open ask of its own project's Jobs
//! with `read_item`, and Bridge reads it beside the Job's own**: the Job's `read`, `about_jobs` and `area` stay the Job's,
//! its `waiting_for` keeps the first mate's reading on an item whose id stays, the reading goes when the ask closes, and
//! the act is in the first mate's record. `crates/ipc/operations/read_item.toml`.

use std::sync::Arc;

use api::{Admitting, HostedSessions, Projects, Sessions};
use ipc::{FirstMateActOutcome, ReadItem, SessionId, SetWaitingFor, UndoFirstMateAct, WaitingInput, WaitingItem};

use fleet_support::session_waiting::removal;

use crate::project_gate::{call, job_in, two, Two};

/// The Job's own ask, with its own reading of it.
fn asks(job: &str, items: &[(&str, &str)]) -> SetWaitingFor {
    let items = items
        .iter()
        .map(|(id, own)| WaitingInput {
            approves: false,
            id: (*id).into(),
            text: "Land the tab bar?".into(),
            act: None,
            options: Vec::new(),
            steps: Vec::new(),
            artifact: None,
            read: Some((*own).into()),
            about_jobs: vec![SessionId::carried(job)],
            area: Some("Navigation".into()),
        })
        .collect();
    SetWaitingFor { session_id: Some(SessionId::carried(job)), items }
}

fn reading(job: &str, item: &str, read: &str, about: &[&str], area: &str) -> ReadItem {
    ReadItem {
        session_id: SessionId::carried(job),
        item: item.into(),
        read: Some(read.into()),
        about_jobs: about.iter().map(|one| SessionId::carried(*one)).collect(),
        area: Some(area.into()),
    }
}

/// A Job of Alpha with the ask `merge` open, its own read "the Job's".
async fn asking(two: &Two) -> String {
    let job = job_in(&two.rig, &two.rig.manifest, Some(&two.a), "Alpha's Job").await;
    two.rig.fleet.waiting_for(None, asks(&job, &[("merge", "the Job's")])).await.expect("asked");
    job
}

async fn read(two: &Two, project: &str, read: ReadItem) -> Result<ipc::ItemRead, api::Refusal> {
    Projects::read_item(two.rig.fleet.as_ref(), project.to_string(), read).await
}

async fn item_of(two: &Two, job: &str, item: &str) -> Option<WaitingItem> {
    let record = Arc::clone(&two.rig.fleet).get_session(SessionId::carried(job)).await.expect("read").session;
    record.waiting_for.into_iter().chain(record.with_parent).chain(record.with_first_mate).find(|one| one.id == item)
}

/// The first mate's reading as `(read, about_jobs, area)`, and the Job's own the same way.
fn first_mates(item: &WaitingItem) -> Option<(Option<&str>, Vec<&str>, Option<&str>)> {
    item.first_mate.as_ref().map(|one| (one.read.as_deref(), one.about_jobs.iter().map(SessionId::as_str).collect(), one.area.as_deref()))
}

fn the_jobs(item: &WaitingItem) -> (Option<&str>, Vec<&str>, Option<&str>) {
    (item.read.as_deref(), item.about_jobs.iter().map(SessionId::as_str).collect(), item.area.as_deref())
}

/// **The reading is drawn on the Job's ask beside its own, in the answer and on the Job's record**, trimmed, and a second
/// reading of the same ask replaces the first.
#[tokio::test]
async fn a_reading_is_drawn_on_the_jobs_ask_beside_its_own() {
    let two = two().await;
    let job = asking(&two).await;

    let answered = read(&two, &two.a, reading(&job, " merge ", " Green, and nothing else touches it ", &[&job], " Tabs ")).await.expect("kept");
    // **The answer is what was kept and nothing more of the Job's record**, so it stays small.
    assert_eq!((answered.session_id.as_str(), answered.item.as_str()), (job.as_str(), "merge"));
    let kept_reading = &answered.reading;
    assert_eq!((kept_reading.read.as_deref(), kept_reading.about_jobs.iter().map(SessionId::as_str).collect::<Vec<_>>(), kept_reading.area.as_deref()), (Some("Green, and nothing else touches it"), vec![job.as_str()], Some("Tabs")));
    assert!(!kept_reading.at.is_empty(), "{answered:?}");
    let whole = ipc::encode(&answered).expect("encodes").len();
    assert!(whole < 1024, "{whole} bytes: {answered:?}");

    let kept = item_of(&two, &job, "merge").await.expect("still open");
    assert_eq!(the_jobs(&kept), (Some("the Job's"), vec![job.as_str()], Some("Navigation")), "the Job's own stay its own");
    assert_eq!(first_mates(&kept), Some((Some("Green, and nothing else touches it"), vec![job.as_str()], Some("Tabs"))), "on its record");

    let again = ReadItem { read: Some("Red now".into()), about_jobs: Vec::new(), area: None, ..reading(&job, "merge", "", &[], "") };
    read(&two, &two.a, again).await.expect("kept again");
    let replaced = item_of(&two, &job, "merge").await.expect("still open");
    assert_eq!(first_mates(&replaced), Some((Some("Red now"), Vec::new(), None)), "the second replaces the first whole");
}

/// **A Job of another project is refused, by Fleet and at the door**, and nothing is kept on it.
#[tokio::test]
async fn a_job_of_another_project_is_refused_and_held_at_the_door() {
    let two = two().await;
    let mine = asking(&two).await;
    let theirs = job_in(&two.rig, &two.second, Some(&two.b), "Beta's Job").await;
    two.rig.fleet.waiting_for(None, asks(&theirs, &[("merge", "Beta's")])).await.expect("asked");

    let refused = read(&two, &two.a, reading(&theirs, "merge", "Green", &[], "")).await.expect_err("Beta's Job");
    assert!(format!("{refused:?}").contains("fleet.item_reading_elsewhere"), "{refused:?}");
    assert!(item_of(&two, &theirs, "merge").await.expect("open").first_mate.is_none(), "nothing kept on Beta's Job");

    let body = |job: &str| Some(format!(r#"{{"session_id":"{job}","item":"merge","read":"Green"}}"#));
    let path = |project: &str| format!("/projects/project/{project}/first_mate/items/read");
    let own = call("read_item", "POST", path(&two.a), body(&mine));
    assert_eq!(two.rig.fleet.call_held(two.caller_a, &own).await, None, "its own Job");
    for (held, words) in [(call("read_item", "POST", path(&two.a), body(&theirs)), "Beta"), (call("read_item", "POST", path(&two.b), body(&theirs)), "Beta")] {
        let held = two.rig.fleet.call_held(two.caller_a, &held).await.expect("held");
        assert!(held.starts_with("fleet.operator_other_project") && held.contains(words), "{held}");
        assert!(held.ends_with(&format!("read an ask of Job {theirs}")), "{held}");
    }
}

/// **Only an open ask takes a reading, and it goes when the ask closes**: an unknown or closed one is refused, a closed
/// ask reopened carries none, and a reading that says nothing, or names a Job Fleet does not know, is refused.
#[tokio::test]
async fn an_ask_not_open_or_a_reading_of_nothing_is_refused_and_a_close_drops_it() {
    let two = two().await;
    let job = asking(&two).await;

    let unknown = read(&two, &two.a, reading(&job, "nope", "Green", &[], "")).await.expect_err("not an ask");
    let said = format!("{unknown:?}");
    assert!(said.contains("fleet.item_reading_closed") && said.contains("merge"), "lists the open ones: {said}");
    let blank = read(&two, &two.a, ReadItem { read: Some("  ".into()), about_jobs: Vec::new(), area: Some(" ".into()), ..reading(&job, "merge", "", &[], "") }).await.expect_err("says nothing");
    assert!(format!("{blank:?}").contains("fleet.item_reading_refused"), "{blank:?}");
    let stranger = read(&two, &two.a, reading(&job, "merge", "Green", &["s-nobody"], "")).await.expect_err("no such Job");
    assert!(format!("{stranger:?}").contains("fleet.session_waiting_job") && format!("{stranger:?}").contains("s-nobody"), "{stranger:?}");
    assert!(item_of(&two, &job, "merge").await.expect("open").first_mate.is_none(), "nothing kept for a refusal");

    read(&two, &two.a, reading(&job, "merge", "Green", &[], "")).await.expect("kept");
    let closed = Arc::clone(&two.rig.fleet).dismiss_waiting(removal(&SessionId::carried(&job), "merge", None)).await.expect("closed");
    assert!(closed.closed.iter().find(|one| one.item.id == "merge").expect("closed").item.first_mate.is_none(), "a closed ask carries none");
    let late = read(&two, &two.a, reading(&job, "merge", "Green", &[], "")).await.expect_err("closed");
    assert!(format!("{late:?}").contains("fleet.item_reading_closed"), "{late:?}");

    let back = Arc::clone(&two.rig.fleet).reopen_waiting(ipc::ReopenWaiting { session_id: SessionId::carried(&job), item_id: "merge".into() }).await.expect("reopened");
    let again = back.waiting_for.iter().chain(&back.with_first_mate).find(|one| one.id == "merge").expect("open again");
    assert!(again.first_mate.is_none(), "the close dropped it: {again:?}");
}

/// **The Job's `waiting_for` never writes over the first mate's reading, nor it over the Job's**: a rewrite that keeps the
/// ask's id keeps the reading and takes the Job's new words; one that drops the ask drops the reading with it.
#[tokio::test]
async fn the_jobs_waiting_for_keeps_the_reading_on_an_ask_whose_id_stays() {
    let two = two().await;
    let job = asking(&two).await;
    read(&two, &two.a, reading(&job, "merge", "Green", &[&job], "Tabs")).await.expect("kept");

    two.rig.fleet.waiting_for(None, asks(&job, &[("merge", "the Job's, again"), ("other", "another")])).await.expect("rewritten");
    let kept = item_of(&two, &job, "merge").await.expect("still open");
    assert_eq!(first_mates(&kept), Some((Some("Green"), vec![job.as_str()], Some("Tabs"))), "kept through the rewrite");
    assert_eq!(the_jobs(&kept), (Some("the Job's, again"), vec![job.as_str()], Some("Navigation")), "the Job's own are its new ones");
    assert!(item_of(&two, &job, "other").await.expect("open").first_mate.is_none(), "none on an ask it did not read");

    two.rig.fleet.waiting_for(None, asks(&job, &[("other", "another")])).await.expect("dropped");
    two.rig.fleet.waiting_for(None, asks(&job, &[("merge", "the Job's"), ("other", "another")])).await.expect("asked again");
    assert!(item_of(&two, &job, "merge").await.expect("open").first_mate.is_none(), "the drop closed it, and its reading went");
}

/// **Each reading is in the first mate's record**, with the Job, its read and the ask, and he cannot undo one.
#[tokio::test]
async fn a_reading_is_kept_in_the_first_mates_record_and_is_not_undone() {
    let two = two().await;
    let job = asking(&two).await;
    let made = call(
        "read_item",
        "POST",
        format!("/projects/project/{}/first_mate/items/read", two.a),
        Some(format!(r#"{{"session_id":"{job}","item":"merge","read":"Green, land it"}}"#)),
    );
    two.rig.fleet.first_mate_acted(two.caller_a, &made, None, Ok(b"{}")).await;

    let acts = Projects::list_first_mate_acts(two.rig.fleet.as_ref(), two.a.clone(), None).await.expect("listed").acts;
    let act = acts.iter().find(|one| one.operation == "read_item").expect("kept");
    assert_eq!((act.job.as_deref(), act.words.as_str(), act.outcome), (Some(job.as_str()), "Green, land it", FirstMateActOutcome::Done));

    let undo = UndoFirstMateAct { answer: None, choice: None };
    let refused = Projects::undo_first_mate_act(Arc::clone(&two.rig.fleet), two.a.clone(), act.id.clone(), undo).await.expect_err("not undone");
    assert!(format!("{refused:?}").contains("fleet.first_mate_act_not_undone"), "{refused:?}");
}
