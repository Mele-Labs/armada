//! The claim, written before the code: **a plan group's question keeps its id and its answer through a new
//! version, matched by the id the agent sent back or else by its words, and its decisions read back as
//! written.** `docs/concepts/session.md`, *The plan*.

use ipc::{Instant, PlanAnswer, PlanGroupInput, PlanQuestion, PlanQuestionInput, PlanVerdict, SessionId};
use store::KeptPlanAnswer;

use fleet_support::session_host::{rig_placing, Rig};
use fleet_support::session_plan::{group, plan, read, recorded, running};

const ASKED: &str = "Does an answer survive a rewording?";
const PROVED: &str = "The reworded question reads with its answer";
const AT: &str = "2026-12-01T09:00:00.000Z";

fn asking(questions: Vec<PlanQuestionInput>) -> Vec<PlanGroupInput> {
    vec![PlanGroupInput {
        questions,
        decisions: vec!["Question ids are Fleet's".into()],
        ..group(None, "Store", "rust-engineer", &["crates/store"], &[(None, "Keep the questions")])
    }]
}

fn question(id: Option<&str>, text: &str) -> PlanQuestionInput {
    PlanQuestionInput { id: id.map(String::from), text: text.into(), proved_when: PROVED.into() }
}

async fn questions(rig: &Rig, id: &SessionId) -> Vec<PlanQuestion> {
    read(rig, id).await.plan.expect("a plan").groups.remove(0).questions
}

/// Record the first version and answer its one question through the store, as a started Job's act will.
async fn answered(rig: &Rig, id: &SessionId) -> PlanAnswer {
    let record = recorded(rig, plan(id, asking(vec![question(None, ASKED)]))).await;
    let first = &record.plan.expect("a plan").groups[0];
    assert_eq!(first.decisions, ["Question ids are Fleet's"]);
    assert_eq!(first.questions.iter().map(|one| one.id.as_str()).collect::<Vec<_>>(), ["q1"], "Fleet names it");
    let kept = KeptPlanAnswer { verdict: "yes".into(), evidence: vec!["abc1234".into()], by: Some("s-answering".into()), at: AT.into() };
    assert!(rig.fleet.store().lock().await.answer_session_plan_question(id.as_str(), "q1", &kept).unwrap());
    PlanAnswer { verdict: PlanVerdict::Yes, evidence: vec!["abc1234".into()], by: Some(SessionId::carried("s-answering")), at: Instant::carried(AT) }
}

#[tokio::test]
async fn a_reworded_question_sent_back_by_its_id_keeps_the_id_and_the_answer() {
    let rig = rig_placing(None);
    let id = running(&rig).await;
    let answer = answered(&rig, &id).await;

    let reworded = "Is an answer kept when its question is reworded?";
    recorded(&rig, plan(&id, asking(vec![question(Some("q1"), reworded)]))).await;
    let read = questions(&rig, &id).await;
    assert_eq!((read[0].id.as_str(), read[0].text.as_str()), ("q1", reworded));
    assert_eq!(read[0].answer, Some(answer));
}

#[tokio::test]
async fn a_question_sent_back_without_an_id_is_matched_by_its_words_and_a_new_one_takes_the_next_id() {
    let rig = rig_placing(None);
    let id = running(&rig).await;
    let answer = answered(&rig, &id).await;

    let retyped = "does an answer  survive a REWORDING?";
    recorded(&rig, plan(&id, asking(vec![question(None, "Is a decision read back?"), question(None, retyped)]))).await;
    let read = questions(&rig, &id).await;
    assert_eq!(read.iter().map(|one| (one.id.as_str(), one.answer.is_some())).collect::<Vec<_>>(), [("q2", false), ("q1", true)]);
    assert_eq!(read[1].answer, Some(answer));
}
