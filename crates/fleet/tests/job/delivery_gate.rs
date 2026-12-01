//! The claim, written before the code: **a bug or feature Job is stopped at its start and asked how
//! the work is delivered, unless its first message already says, and the answer is kept on the Job.**
//! `docs/concepts/session/the-delivery-question.md`.

use std::sync::Arc;

use api::HostedSessions;
use ipc::{AnswerWaiting, DeliveryChoice, DismissWaiting, SessionId, SessionRecord, SetSessionWorkflow, WaitingItem, WaitingSource};
use testkit::FakeJudge;

use fleet_support::session_host::{eventually, rig_fitted, Rig};
use fleet::session_host::delivering::{delivery_of, named_delivery};
#[allow(unused_imports)]
use fleet_support::delivery_gate::*;


#[test]
fn a_message_names_a_delivery_only_when_it_names_exactly_one() {
    use DeliveryChoice::{AutoLand, KeepLocal, OpenPr};
    for (said, expected) in [
        ("Fix the reader and keep it local.", Some(KeepLocal)),
        ("fix it, don't push anything", Some(KeepLocal)),
        ("Do not push, I will read it first", Some(KeepLocal)),
        ("Add the flag, then open a PR", Some(OpenPr)),
        ("pull request only please", Some(OpenPr)),
        ("Fix it and land it", Some(AutoLand)),
        ("Auto-merge when it is green", Some(AutoLand)),
        ("The reader drops the last line", None),
        ("Open a PR and merge it", None),
        ("Do not merge it", None),
        ("Open a PR, do not push to main", None),
    ] {
        assert_eq!(named_delivery(said), expected, "{said}");
    }
}

#[tokio::test]
async fn a_job_whose_first_message_names_no_delivery_is_stopped_and_asked() {
    let rig = rig();
    let id = on_the_rail(&rig, "the log reader drops the last line of every file").await;
    eventually(|| async { told(&rig, "choosing how this work is delivered") == 1 }).await;
    let not_again = "Fleet has asked him already, so do not ask it again, in waiting_for or with AskUserQuestion";
    assert_eq!(told(&rig, not_again), 1, "the agent does not put the question to the owner a second time");

    let item = question(&rig, &id).await.expect("the question is on the job's needs");
    assert_eq!(item.text, "How should this work be delivered?");
    let labels: Vec<_> = item.options.iter().map(|one| one.label.as_str()).collect();
    assert_eq!(labels, ["Auto land", "Open PR only", "Keep local"]);
    assert_eq!(delivery_of(&rig.rows(&id).await), None, "nothing is chosen yet");
}

#[tokio::test]
async fn the_answer_is_kept_on_the_job_and_sent_to_the_agent() {
    let rig = rig();
    let id = on_the_rail(&rig, "the log reader drops the last line of every file").await;
    eventually(|| async { question(&rig, &id).await.is_some() }).await;

    let answered = Arc::clone(&rig.fleet)
        .answer_waiting(AnswerWaiting { session_id: id.clone(), item_id: "delivery".into(), choice: Some(1), text: None, mode: None, fixed: None, extras: Default::default() })
        .await
        .expect("answered");
    assert!(answered.waiting_for.iter().all(|one| one.source != WaitingSource::Delivery), "the question is gone");
    assert_eq!(delivery_of(&rig.rows(&id).await), Some(DeliveryChoice::OpenPr));
    eventually(|| async { told(&rig, "the owner chose Open PR only") == 1 }).await;
    assert!(question(&rig, &id).await.is_none(), "and it is not asked again");
}

#[tokio::test]
async fn a_first_message_that_names_a_delivery_is_not_asked() {
    let rig = rig();
    let id = on_the_rail(&rig, "the log reader drops the last line of every file. Keep it local.").await;
    eventually(|| async { delivery_of(&rig.rows(&id).await) == Some(DeliveryChoice::KeepLocal) }).await;

    assert!(question(&rig, &id).await.is_none());
    assert_eq!(delivery_of(&rig.rows(&id).await), Some(DeliveryChoice::KeepLocal));
    assert_eq!(told(&rig, "choosing how this work is delivered"), 0, "the agent is not stopped");
}

#[tokio::test]
async fn the_question_is_answered_with_one_of_the_three_and_never_dismissed() {
    let rig = rig();
    let id = on_the_rail(&rig, "the log reader drops the last line of every file").await;
    eventually(|| async { question(&rig, &id).await.is_some() }).await;

    let words = Arc::clone(&rig.fleet)
        .answer_waiting(AnswerWaiting { session_id: id.clone(), item_id: "delivery".into(), choice: None, text: Some("whatever".into()), mode: None, fixed: None, extras: Default::default() })
        .await;
    assert!(words.is_err(), "words alone are refused");
    let dismissed = Arc::clone(&rig.fleet)
        .dismiss_waiting(DismissWaiting { session_id: id.clone(), item_id: "delivery".into(), reason: None, misread: false })
        .await;
    assert!(dismissed.is_err(), "the question is answered, not dismissed");
    assert!(question(&rig, &id).await.is_some(), "it still stands");
}

#[tokio::test]
async fn answering_auto_land_turns_the_sessions_auto_land_on() {
    let rig = rig();
    let id = on_the_rail(&rig, "the log reader drops the last line of every file").await;
    assert!(!record(&rig, &id).await.auto_land, "it starts off");
    answered(&rig, &id, 0).await;
    assert_eq!(delivery_of(&rig.rows(&id).await), Some(DeliveryChoice::AutoLand));
    assert!(record(&rig, &id).await.auto_land);
}

#[tokio::test]
async fn answering_open_pr_only_or_keep_local_leaves_auto_land_off() {
    for choice in [1, 2] {
        let rig = rig();
        let id = on_the_rail(&rig, "the log reader drops the last line of every file").await;
        answered(&rig, &id, choice).await;
        assert!(delivery_of(&rig.rows(&id).await).is_some(), "answer {choice} is kept");
        assert!(!record(&rig, &id).await.auto_land, "answer {choice}");
    }
}

#[tokio::test]
async fn a_first_message_that_says_land_it_turns_auto_land_on_without_a_question() {
    let rig = rig();
    let id = on_the_rail(&rig, "the log reader drops the last line of every file. Land it.").await;
    eventually(|| async { delivery_of(&rig.rows(&id).await) == Some(DeliveryChoice::AutoLand) }).await;
    assert!(question(&rig, &id).await.is_none(), "nothing is asked");
    assert_eq!(delivery_of(&rig.rows(&id).await), Some(DeliveryChoice::AutoLand));
    assert!(record(&rig, &id).await.auto_land);
}

#[tokio::test]
async fn a_first_message_that_names_nothing_leaves_auto_land_off() {
    let rig = rig();
    let id = on_the_rail(&rig, "the log reader drops the last line of every file").await;
    eventually(|| async { question(&rig, &id).await.is_some() }).await;
    assert!(!record(&rig, &id).await.auto_land);
}
