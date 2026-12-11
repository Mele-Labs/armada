//! Dismiss on one finding and Remove on the whole review card, pressed on one Mac for a Job the other holds: each
//! runs on the holder, the card changes on both Macs, and the Job is told nothing.

use std::sync::Arc;

use api::HostedSessions;
use ipc::{CheckLeftovers, DismissCheckFinding, DismissWaiting, JobAct, SessionId, SessionRow, WaitingSource};

use super::acting::{acts_run, encoded, pair_over_a_shared_job, post, Pair};
use super::{until, OneMac};

/// The review cards on the Job as `mac` lists it: its own record on the holder, the held row on the other.
async fn cards(mac: &OneMac, job: &SessionId) -> Vec<CheckLeftovers> {
    let (_, list) = mac.sessions().await;
    let Some(row) = list.sessions.into_iter().find(|one| one.id == *job) else { return Vec::new() };
    row.waiting_for.into_iter().filter(|one| one.source == WaitingSource::CheckLeftovers).filter_map(|one| one.check_leftovers).collect()
}

async fn left(mac: &OneMac, job: &SessionId) -> Vec<Vec<String>> {
    cards(mac, job).await.into_iter().map(|card| card.findings.into_iter().map(|one| one.id).collect()).collect()
}

async fn rows_of(mac: &OneMac, job: &SessionId) -> Vec<SessionRow> {
    Arc::clone(&mac.rig.fleet).get_session(job.clone()).await.expect("a session").rows
}

/// Work keeps a told and ended round on pull request 12 whose two tools kept no run, so its card leaves `alpha`
/// and `beta`, and Home lists the card on its held row.
async fn a_card_on_work(work: &OneMac, home: &OneMac, job: &SessionId) -> CheckLeftovers {
    let manifest = work.rig.manifest.as_str().to_string();
    let now = work.rig.fleet.now().as_str().to_string();
    {
        let mut store = work.rig.fleet.store().lock().await;
        let set = store.keep_check_set(job.as_str(), &manifest, 12, "head", &["alpha".into(), "beta".into()], &now).expect("kept");
        store.tell_check_set(set.id, &now).expect("told");
        store.end_check_round(set.id, &now).expect("ended");
    }
    work.rig.fleet.check_card_kept(job.as_str(), &manifest, 12).await;
    let card = cards(work, job).await.pop().expect("Work raised the card");
    until("Home lists the card on its row", || async { left(home, job).await == [["alpha", "beta"]] }).await;
    card
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn dismissing_a_finding_and_removing_the_review_card_from_one_mac_run_on_the_mac_that_holds_the_job() {
    let Pair { home, work, job } = pair_over_a_shared_job(true).await;
    let card = a_card_on_work(&work, &home, &job).await;
    let rows = rows_of(&work, &job).await;

    let one = DismissCheckFinding { repository: card.repository.clone(), number: 12, finding: "alpha".into() };
    let (status, body) = post(&home, "/review_checks/dismiss", encoded(&one)).await;
    assert_eq!(status, axum::http::StatusCode::OK, "{body}");
    assert_eq!(left(&work, &job).await, [["beta"]], "Work dismissed the finding");
    until("Home's row drops the finding", || async { left(&home, &job).await == [["beta"]] }).await;

    let item = format!("check_leftovers:{}#12", card.repository);
    let remove = DismissWaiting { session_id: job.clone(), item_id: item, reason: None, misread: false };
    let (status, body) = post(&home, "/sessions/waiting/dismiss", encoded(&remove)).await;
    assert_eq!(status, axum::http::StatusCode::OK, "{body}");
    assert!(cards(&work, &job).await.is_empty(), "Work took the card down");
    until("Home's row drops the card", || async { cards(&home, &job).await.is_empty() }).await;

    let ran = acts_run(&work).await;
    assert_eq!(ran.iter().map(|one| one.what.as_str()).collect::<Vec<_>>(), ["finding_dismiss", "waiting_dismiss"]);
    assert!(ran.iter().all(|one| one.mac == home.id && one.via == "mac"), "{ran:?}");
    assert!(acts_run(&home).await.is_empty());
    assert_eq!(rows_of(&work, &job).await, rows, "the Job is told nothing");

    // A finding sent for a pull request the Job has no review round on is answered as an act on nothing.
    let stray = JobAct::FindingDismiss { session_id: job.clone(), repository: card.repository.clone(), number: 13, finding: "alpha".into() };
    let said = home.rig.fleet.acted_on_other_mac(work.id.clone(), stray).await.expect("answered, not queued");
    assert_eq!(said.status, 404, "{}", String::from_utf8_lossy(&said.body));
}
