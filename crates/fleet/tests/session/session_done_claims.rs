//! A Job's done claim is put to him as one card (owner, 1 Dec 2026): **the claim starts its retro, Yes ends
//! the Job, or once a pull request of it still open merges, and No sends his words to the Job.**
//! `docs/concepts/session/waiting-on-the-person.md`.

use std::sync::Arc;

use api::{HostedSessions, Sessions};
use ipc::{AllDone, AnswerWaiting, AttachmentReport, ClaimRetro, OpenFactKind, SessionFact, SessionId, SessionRecord, SessionReport, WaitingSource};

use fleet::done_claims::{NO, YES};
use fleet_support::session_host::{eventually, rig_fitted, rig_placing, Rig};

/// The start of what the agent was asked, in a turn of its own, before its retro was written. Its claim's answer asks
/// now (owner, 10 Dec 2026), so no line holds it.
const RETRO_ASKED: &str = "What got in your way since";

async fn read(rig: &Rig, id: &SessionId) -> SessionRecord {
    Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session
}

/// Claim done, and answer with the item the claim put in his list.
async fn claimed(rig: &Rig, id: &SessionId) -> String {
    let since = rig.fleet.all_done(None, AllDone { session_id: Some(id.clone()), summary: Some("It shipped.".into()), sign_off: None }).await.expect("taken").done_since.expect("when");
    format!("done:{}", since.as_str())
}

fn answer(id: &SessionId, item: &str, choice: u32, text: Option<&str>) -> AnswerWaiting {
    AnswerWaiting {
        session_id: id.clone(),
        item_id: item.to_string(),
        choice: Some(choice),
        text: text.map(str::to_string),
        mode: None,
        fixed: None,
        extras: Default::default(),
    }
}

async fn ended(rig: &Rig, id: &SessionId) -> bool {
    rig.fleet.store().lock().await.session(id.as_str()).unwrap().expect("the job").state == store::SessionState::Ended
}

async fn retro(rig: &Rig, id: &SessionId) -> Option<ClaimRetro> {
    fleet_support::done_claims::claim(&rig.fleet, id).await.and_then(|claim| claim.retro)
}

/// Whether the Job's process was sent a line holding `containing`. A Job no process was started for was sent none.
fn sent(rig: &Rig, id: &SessionId, containing: &str) -> bool {
    rig.stand_in.process_of(id.as_str()).is_some_and(|process| process.sent.lock().unwrap().iter().any(|line| line.contains(containing)))
}

async fn pull(rig: &Rig, id: &SessionId, state: &str) {
    let harness = read(rig, id).await.harness;
    let detail = [("state".to_string(), state.to_string())].into_iter().collect();
    let fact = SessionFact::Attached { attachment: AttachmentReport { kind: "pr".into(), target: "3360".into(), detail } };
    rig.fleet.report_session(SessionReport { harness, session_id: id.clone(), fact }).await.expect("reported");
}

/// A turn that ran and ended, so the Job has something a retro covers.
async fn worked(rig: &Rig, id: &SessionId) {
    rig.send(id, "do the thing").await;
    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "done");
    eventually(|| async { rig.turn(id).await == ipc::SessionTurn::Idle }).await;
}

#[tokio::test]
async fn the_done_item_asks_yes_or_no_about_the_jobs_goal() {
    let rig = rig_placing(None);
    let id = rig.start_titled(Some("Ship the docs")).await;
    claimed(&rig, &id).await;
    let record = read(&rig, &id).await;
    let item = record.waiting_for.iter().find(|one| one.source == WaitingSource::Done).expect("the done item");
    assert_eq!(item.options.iter().map(|one| one.label.as_str()).collect::<Vec<_>>(), ["Yes", "No"]);
    let claim = item.done.as_ref().expect("the claim it asks about");
    assert_eq!(claim.goal, "Ship the docs", "the title, where no plan named a headline");
    assert!(record.waiting_for.iter().filter(|one| one.source != WaitingSource::Done).all(|one| one.done.is_none()));
}

/// The question rides `all_done`'s answer, so the retro is written with no turn of its own and no line to the agent.
#[tokio::test]
async fn a_done_claims_retro_is_written_with_no_turn_of_its_own_and_leaves_the_claim_standing() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    worked(&rig, &id).await;
    let before = rig.stand_in.process(0).sent.lock().unwrap().len();
    claimed(&rig, &id).await;
    assert_eq!(retro(&rig, &id).await, Some(ClaimRetro::Pending), "the claim asks for its retro");

    let written = tokio::time::timeout(std::time::Duration::from_secs(10), rig.fleet.claim_retro_written(id.as_str())).await;
    written.expect("written with no turn waited on");

    let settled = retro(&rig, &id).await;
    assert!(matches!(settled, Some(ClaimRetro::Written | ClaimRetro::Failed)), "{settled:?}");
    assert_eq!(rig.stand_in.process(0).sent.lock().unwrap().len(), before, "no turn asked it");
    assert!(!sent(&rig, &id, RETRO_ASKED));
    assert!(read(&rig, &id).await.done_since.is_some(), "the claim stands");
}

/// What the agent says after its claim, in the turn that claimed, is the retro's note.
#[tokio::test]
async fn the_agents_reply_after_its_claim_is_the_retros_note() {
    let judge = Arc::new(testkit::FakeJudge::answering(&[("Write the retro:", r#"{"items":[]}"#)]));
    let asked = Arc::clone(&judge);
    let rig = rig_fitted(move |fittings| fittings.judge = judge);
    let id = rig.start().await;
    rig.send(&id, "do the thing").await;
    rig.stand_in.init(0);
    eventually(|| async { rig.turn(&id).await != ipc::SessionTurn::Idle }).await;
    claimed(&rig, &id).await;
    rig.stand_in.finishes(0, "The build was slow.");
    eventually(|| async { rig.turn(&id).await == ipc::SessionTurn::Idle }).await;

    let written = tokio::time::timeout(std::time::Duration::from_secs(10), rig.fleet.claim_retro_written(id.as_str())).await;
    written.expect("written from what it said");

    assert_eq!(retro(&rig, &id).await, Some(ClaimRetro::Written));
    assert!(asked.asked().iter().any(|prompt| prompt.contains("The build was slow.")), "{:?}", asked.asked());
}

/// A retro that is not kept says why on the claim, so his card can: here an answer cut off before its object closes.
/// A second object after the first no longer fails one, since its first is read (armada-n4vn).
#[tokio::test]
async fn a_claims_retro_that_fails_keeps_fleets_words_for_why() {
    let judge = Arc::new(testkit::FakeJudge::saying("{\"items\":[{\"title\":\"A stale"));
    let rig = rig_fitted(move |fittings| fittings.judge = judge);
    let id = rig.start().await;
    worked(&rig, &id).await;
    claimed(&rig, &id).await;
    rig.fleet.claim_retro_written(id.as_str()).await;

    let claim = fleet_support::done_claims::claim(&rig.fleet, &id).await.expect("the claim stands");
    assert_eq!(claim.retro, Some(ClaimRetro::Failed));
    let why = claim.retro_why.expect("Fleet's words for why");
    assert!(why.starts_with("the answer would not read: "), "{why}");
}

/// The retro starts with the claim and nobody's press, and a claim made again after his words asks again.
#[tokio::test]
async fn each_claim_starts_a_retro_of_its_own_unasked() {
    let judge = Arc::new(testkit::FakeJudge::answering(&[
        ("Write the retro:", r#"{"items":[]}"#),
    ]));
    let rig = rig_fitted(move |fittings| fittings.judge = judge);
    let id = rig.start().await;
    let _tap = fleet::done_claims::keep_the_done_claims(Arc::clone(&rig.fleet));
    for _ in 1..=2 {
        worked(&rig, &id).await;
        claimed(&rig, &id).await;
        let settled = async {
            while !matches!(retro(&rig, &id).await, Some(ClaimRetro::Written | ClaimRetro::Failed)) {
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        };
        tokio::time::timeout(std::time::Duration::from_secs(30), settled).await.expect("the retro settles");
        assert_eq!(retro(&rig, &id).await, Some(ClaimRetro::Written));
    }
}

#[tokio::test]
async fn yes_ends_the_job_and_writes_no_retro() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let item = claimed(&rig, &id).await;
    Arc::clone(&rig.fleet).answer_waiting(answer(&id, &item, YES, None)).await.expect("answered");
    assert!(ended(&rig, &id).await, "the Job ended on his Yes");
    assert!(rig.fleet.store().lock().await.latest_session_retro(id.as_str()).unwrap().is_none(), "Yes wrote no retro");
    assert!(!sent(&rig, &id, RETRO_ASKED));
}

#[tokio::test]
async fn yes_with_a_pull_request_open_ends_the_job_once_it_merges() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    pull(&rig, &id, "open").await;
    let item = claimed(&rig, &id).await;
    let claim = fleet_support::done_claims::claim(&rig.fleet, &id).await.expect("a claim");
    assert!(fleet_support::done_claims::rows(&claim, OpenFactKind::PullRequest).iter().any(|row| row.starts_with("PR #3360")), "{claim:?}");

    let record = Arc::clone(&rig.fleet).answer_waiting(answer(&id, &item, YES, None)).await.expect("answered");
    assert!(!ended(&rig, &id).await, "the merge is still in flight");
    assert!(record.waiting_for.iter().all(|one| one.id != item), "he answered: the card goes");
    rig.fleet.done_ending_heard(id.as_str()).await;
    assert!(!ended(&rig, &id).await, "nothing merged yet");

    pull(&rig, &id, "merged").await;
    rig.fleet.done_ending_heard(id.as_str()).await;
    assert!(ended(&rig, &id).await, "the merge ended it");
}

#[tokio::test]
async fn no_with_words_sends_them_to_the_job_and_takes_the_claim_back() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let item = claimed(&rig, &id).await;
    Arc::clone(&rig.fleet).answer_waiting(answer(&id, &item, NO, Some("The docs page is not written."))).await.expect("answered");
    eventually(|| async { sent(&rig, &id, "The docs page is not written.") }).await;
    assert!(sent(&rig, &id, "No: the goal is not met yet."));
    assert!(!ended(&rig, &id).await);
    assert_eq!(read(&rig, &id).await.done_since, None, "his words took the claim back");
}

#[tokio::test]
async fn autopilot_cannot_say_yes_in_his_place() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let item = claimed(&rig, &id).await;
    assert!(Arc::clone(&rig.fleet).settle_waiting(answer(&id, &item, YES, None)).await.is_err());
    assert!(!ended(&rig, &id).await);
}
