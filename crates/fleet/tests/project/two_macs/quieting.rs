//! Pause, Resume, Snooze and Wake now from one Mac on a Job the other holds: each runs on the holder as the person's
//! own act, and the Mac that pressed it runs none.

use std::sync::Arc;

use api::HostedSessions;
use ipc::{PauseSession, Queued, ResumeSession, SessionId, SessionRecord, SnoozeSession};

use super::acting::{acts_run, asleep, encoded, pair_over_a_shared_job, post, queued, Pair};
use super::{until, OneMac};

async fn on_work(work: &OneMac, job: &SessionId) -> SessionRecord {
    Arc::clone(&work.rig.fleet).get_session(job.clone()).await.expect("read").session
}

fn paused(record: &SessionRecord) -> bool {
    record.hosted.as_ref().is_some_and(|hosted| hosted.paused.is_some())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pause_and_resume_from_one_mac_run_on_the_mac_that_holds_the_job() {
    let Pair { home, work, job } = pair_over_a_shared_job(false).await;

    let (status, body) = post(&home, "/sessions/pause", encoded(&PauseSession { session_id: job.clone() })).await;
    assert_eq!(status, axum::http::StatusCode::OK, "{body}");
    assert!(paused(&on_work(&work, &job).await), "Work paused its Job");

    let (status, body) = post(&home, "/sessions/resume", encoded(&ResumeSession { session_id: job.clone() })).await;
    assert_eq!(status, axum::http::StatusCode::OK, "{body}");

    let ran = acts_run(&work).await;
    assert_eq!(ran.iter().map(|one| one.what.as_str()).collect::<Vec<_>>(), ["pause", "resume"]);
    assert!(ran.iter().all(|one| one.mac == home.id && one.via == "mac"), "{ran:?}");
    assert!(acts_run(&home).await.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn snooze_and_wake_from_one_mac_run_on_the_mac_that_holds_the_job() {
    let Pair { home, work, job } = pair_over_a_shared_job(false).await;

    let snooze = SnoozeSession { session_id: job.clone(), until: Some(ipc::Instant::carried("2099-01-01T00:00:00Z")) };
    let (status, body) = post(&home, "/sessions/snooze", encoded(&snooze)).await;
    assert_eq!(status, axum::http::StatusCode::OK, "{body}");
    let snoozed = on_work(&work, &job).await;
    assert!(snoozed.snoozed_until.is_some() && paused(&snoozed), "Work snoozed and paused its Job: {snoozed:?}");

    let (status, body) = post(&home, "/sessions/snooze", encoded(&SnoozeSession { session_id: job.clone(), until: None })).await;
    assert_eq!(status, axum::http::StatusCode::OK, "{body}");
    assert!(on_work(&work, &job).await.snoozed_until.is_none(), "Work woke its Job");

    let ran = acts_run(&work).await;
    assert_eq!(ran.iter().map(|one| one.what.as_str()).collect::<Vec<_>>(), ["snooze", "snooze"]);
    assert!(acts_run(&home).await.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_pause_for_a_sleeping_mac_waits_and_pauses_the_job_when_it_wakes() {
    let Pair { home, work, job } = pair_over_a_shared_job(false).await;
    let mut work = work;
    work.stop().await;
    asleep(&home, &work).await;

    let (status, body) = post(&home, "/sessions/pause", encoded(&PauseSession { session_id: job.clone() })).await;
    assert_eq!(status, axum::http::StatusCode::ACCEPTED, "{body}");
    let kept: Queued = ipc::decode("a queued act", body.as_bytes()).expect("the Queued");
    assert_eq!(kept.mac, work.id);

    work.restart();
    let (fleet, id) = (Arc::clone(&work.rig.fleet), job.clone());
    until("Work paused its Job once it woke", || async {
        Arc::clone(&fleet).get_session(id.clone()).await.is_ok_and(|read| paused(&read.session))
    })
    .await;
    until("and the Pause left Home's queue", || async { queued(&home).await.queued.is_empty() }).await;
}
