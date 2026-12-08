//! A question the agent puts to the person through its question tool, held at
//! the permission door and answered from the session's thread. Since 23.71.
//!
//! The door gets the call because the CLI asks it about every call it has no
//! rule for, `AskUserQuestion` among them (spike 29). What the door returns on
//! an allow is the input the tool runs with, and the tool reads its `answers`
//! map from there.

use std::sync::Arc;

use api::{HostedSessions, Sessions};
use ipc::{
    AnswerSessionAsk, AskingToRun, CallAnswer, QuestionAnswer, RunOrNot, SessionAskState,
    SessionId, SessionRow, SessionVoice,
};

use fleet_support::session_host::{eventually, rig_placing, Rig};

const ASK: &str = r#"{"tool_name":"AskUserQuestion","tool_use_id":"toolu_1","input":{"questions":[
  {"question":"Which toppings?","header":"Toppings","multiSelect":true,
   "options":[{"label":"cheese","description":"Melted"},{"label":"ham","description":"Cured"}]},
  {"question":"Which size?","header":"Size","multiSelect":false,
   "options":[{"label":"S","description":"Small"},{"label":"L","description":"Large"}]}]}}"#;

fn asking() -> AskingToRun {
    ipc::decode("an ask", ASK.as_bytes()).expect("an ask")
}

fn chosen(question: &str, labels: &[&str]) -> QuestionAnswer {
    QuestionAnswer {
        question: question.into(),
        chosen: labels.iter().map(|one| one.to_string()).collect(),
    }
}

async fn waiting_on(rig: &Rig, id: &SessionId) -> ipc::CallInFlight {
    let found = std::sync::Mutex::new(None);
    eventually(|| async {
        let asked = Arc::clone(&rig.fleet)
            .get_session(id.clone())
            .await
            .unwrap()
            .session
            .hosted
            .unwrap()
            .asked;
        *found.lock().unwrap() = asked.clone();
        asked.is_some()
    })
    .await;
    let asked = found.lock().unwrap().take();
    asked.expect("an ask is waiting")
}

async fn answer(
    rig: &Rig,
    id: &SessionId,
    call: &str,
    answer: CallAnswer,
    answers: Vec<QuestionAnswer>,
) -> Result<(), api::Refusal> {
    Arc::clone(&rig.fleet)
        .answer_session_ask(AnswerSessionAsk {
            session_id: id.clone(),
            call: call.into(),
            answer,
            note: None,
            answers,
            folder: None,
            kind: None,
        })
        .await
        .map(|_| ())
}

#[tokio::test]
async fn a_question_waits_for_the_person_in_every_mode_and_its_answers_go_into_the_tool() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let fleet = Arc::clone(&rig.fleet);
    let session = id.as_str().to_string();
    let held = tokio::spawn(async move { fleet.session_permission(&session, asking()).await });

    let ask = waiting_on(&rig, &id).await;
    assert_eq!(ask.tool, "AskUserQuestion");
    assert_eq!(ask.detail, "Which toppings?");
    assert_eq!(ask.questions.len(), 2);
    assert!(ask.questions[0].multi_select && !ask.questions[1].multi_select);
    assert_eq!(ask.questions[0].options[1].label, "ham");
    assert_eq!(
        ask.offers,
        vec![CallAnswer::AllowOnce, CallAnswer::Refuse],
        "a question is answered or skipped, and no rule is remembered"
    );

    // One question unanswered: refused, and the ask stands.
    let half = answer(
        &rig,
        &id,
        &ask.call,
        CallAnswer::AllowOnce,
        vec![chosen("Which toppings?", &["cheese"])],
    )
    .await;
    assert!(half.is_err());
    assert!(!held.is_finished());

    // An answer to a question that was not asked is refused too.
    let stray = answer(
        &rig,
        &id,
        &ask.call,
        CallAnswer::AllowOnce,
        vec![
            chosen("Which toppings?", &["cheese"]),
            chosen("Which colour?", &["red"]),
        ],
    )
    .await;
    assert!(stray.is_err());

    // Several labels join as the tool reads them; "Other" is the typed words.
    answer(
        &rig,
        &id,
        &ask.call,
        CallAnswer::AllowOnce,
        vec![
            chosen("Which toppings?", &["cheese", "ham"]),
            chosen("Which size?", &["Medium, if you have it"]),
        ],
    )
    .await
    .unwrap();
    let RunOrNot::Allow { updated_input } = held.await.unwrap().unwrap() else {
        panic!("an answered question runs");
    };
    let said = |question: &str| {
        updated_input
            .pointer(&format!("/answers/{question}"))
            .and_then(|one| one.as_str())
            .map(str::to_string)
    };
    assert_eq!(said("Which toppings?").as_deref(), Some("cheese, ham"));
    assert_eq!(
        said("Which size?").as_deref(),
        Some("Medium, if you have it")
    );
    assert!(
        updated_input.get("questions").is_some(),
        "the questions are carried as they came"
    );

    // What was chosen is also the person's own message, where they read the thread.
    let spoken: Vec<_> = rig
        .rows(&id)
        .await
        .into_iter()
        .filter_map(|row| match row {
            SessionRow::Message { from: SessionVoice::You, text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(
        spoken,
        vec!["**Which toppings?**\ncheese, ham\n\n**Which size?**\nMedium, if you have it".to_string()]
    );
}

#[tokio::test]
async fn a_skipped_question_tells_the_agent_so() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let fleet = Arc::clone(&rig.fleet);
    let session = id.as_str().to_string();
    let held = tokio::spawn(async move { fleet.session_permission(&session, asking()).await });
    let ask = waiting_on(&rig, &id).await;
    answer(&rig, &id, &ask.call, CallAnswer::Refuse, Vec::new())
        .await
        .unwrap();
    assert!(matches!(
        held.await.unwrap().unwrap(),
        RunOrNot::Deny { .. }
    ));
}

#[tokio::test]
async fn a_question_nobody_answers_in_the_hold_keeps_its_options_on_the_kept_row() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let fleet = Arc::clone(&rig.fleet);
    let session = id.as_str().to_string();
    let held = tokio::spawn(async move { fleet.session_permission(&session, asking()).await });
    waiting_on(&rig, &id).await;

    // The rig's hold is two seconds; nobody answers.
    let RunOrNot::Deny { message } = held.await.unwrap().unwrap() else {
        panic!("a question nobody answered does not run");
    };
    assert!(message.contains("Nobody answered this within 2 seconds"), "{message}");
    assert!(message.contains("stays in his Needs you") && message.contains("do not add it to waiting_for"), "{message}");

    let record = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap();
    assert!(record.session.hosted.unwrap().asked.is_none(), "the lapsed ask is no longer live");
    let lapsed: Vec<_> = rig
        .rows(&id)
        .await
        .into_iter()
        .filter_map(|row| match row {
            SessionRow::Ask { ask, state, .. } => Some((ask, state)),
            _ => None,
        })
        .collect();
    let [(ask, state)] = lapsed.as_slice() else {
        panic!("one ask row, settled in place: {lapsed:?}");
    };
    assert_eq!(*state, SessionAskState::Kept);
    // What the card needs to be read afterwards, not just the fact it lapsed.
    assert_eq!(ask.questions.len(), 2);
    assert_eq!(ask.questions[0].question, "Which toppings?");
    assert_eq!(ask.questions[0].options[1].label, "ham");
    assert_eq!(ask.questions[0].options[1].description, "Cured");
    assert_eq!(ask.questions[1].options[0].description, "Small");
}

/// A restart while a question waits. **Answered, never cut**: graceful shutdown waits on the held
/// call, so a Fleet that leaves it held is killed with nothing written, and the agent reads "the
/// answer had no header". `#2663`.
#[tokio::test]
async fn a_question_held_when_fleet_stops_is_refused_with_the_restart_named() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let fleet = Arc::clone(&rig.fleet);
    let session = id.as_str().to_string();
    let held = tokio::spawn(async move { fleet.session_permission(&session, asking()).await });
    waiting_on(&rig, &id).await;

    rig.fleet.asks_ended_for_stop();

    // Inside the rig's two-second hold, so only the stop can have answered it.
    let answered = tokio::time::timeout(std::time::Duration::from_secs(1), held)
        .await
        .expect("a question held when Fleet stops is answered, not left held");
    let RunOrNot::Deny { message } = answered.unwrap().unwrap() else {
        panic!("a question cut short by a restart does not run");
    };
    assert!(message.contains("Armada restarted"), "{message}");
    assert!(message.contains("Ask again"), "{message}");

    let states: Vec<_> = rig
        .rows(&id)
        .await
        .into_iter()
        .filter_map(|row| match row {
            SessionRow::Ask { state, .. } => Some(state),
            _ => None,
        })
        .collect();
    assert_eq!(states, [SessionAskState::Unanswered], "the card closes rather than waiting on");
}

/// A turn begun on his words, once Fleet has heard it start, so a card asked next is in it.
async fn a_turn(rig: &Rig, id: &SessionId, words: &str) {
    rig.send(id, words).await;
    rig.stand_in.init(0);
    eventually(|| async { rig.fleet.hosts().of(id.as_str()).state().turn_began.is_some() }).await;
}

/// The card is asked and he answers it, inside the turn.
async fn carded(rig: &Rig, id: &SessionId) {
    let fleet = Arc::clone(&rig.fleet);
    let session = id.as_str().to_string();
    let held = tokio::spawn(async move { fleet.session_permission(&session, asking()).await });
    let ask = waiting_on(rig, id).await;
    let both = vec![chosen("Which toppings?", &["cheese"]), chosen("Which size?", &["S"])];
    answer(rig, id, &ask.call, CallAnswer::AllowOnce, both).await.expect("answered");
    held.await.unwrap().unwrap();
}

async fn ended_on(rig: &Rig, id: &SessionId, said: &str) {
    eventually(|| async { rig.fleet.store().lock().await.turn_end(id.as_str()).unwrap().is_some_and(|(_, kept)| kept == said) }).await;
}

async fn replied_items(rig: &Rig, id: &SessionId) -> Vec<String> {
    let read = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap();
    read.session.waiting_for.iter().filter(|one| one.source == ipc::WaitingSource::Replied).map(|one| one.text.clone()).collect()
}

/// The prose an agent writes before its card, or the reply after he answered it, closes as an ask
/// would. **The card was the turn's ask**: neither raises a Needs you item once the card closes. The
/// next turn with no card is read as before.
#[tokio::test]
async fn a_reply_in_the_turn_of_a_question_card_asks_nothing_more_and_a_turn_with_none_still_asks() {
    const BEFORE: &str = "Two sizes fit. Which one should I order?";
    const AFTER: &str = "Cheese, small. Want me to order it now?";
    let rig = rig_placing(None);
    let id = rig.start().await;

    // The prose, then the card, then the turn ends on nothing more.
    a_turn(&rig, &id, "order lunch").await;
    rig.stand_in.says(0, vec![adapter_traits::DroneEvent::Said { text: BEFORE.into(), by: adapter_traits::Speaker::Drone }]);
    carded(&rig, &id).await;
    rig.stand_in.says(0, vec![adapter_traits::DroneEvent::Ended { turns: 1, cost_micros: 0, refusals: 0 }]);
    ended_on(&rig, &id, BEFORE).await;
    assert_eq!(replied_items(&rig, &id).await, Vec::<String>::new(), "the prose before the card");

    // The card, then the reply after his answer.
    a_turn(&rig, &id, "and a drink").await;
    carded(&rig, &id).await;
    rig.stand_in.finishes(0, AFTER);
    ended_on(&rig, &id, AFTER).await;
    assert_eq!(replied_items(&rig, &id).await, Vec::<String>::new(), "the reply after the answered card");

    // No card this turn: the same close asks.
    a_turn(&rig, &id, "and dessert").await;
    rig.stand_in.finishes(0, AFTER);
    ended_on(&rig, &id, AFTER).await;
    assert_eq!(replied_items(&rig, &id).await, ["Want me to order it now?"]);
}

/// The agent's own `waiting_for` items are the turn's ask: its reply's close restates them, so it raises
/// no second item. Once the agent lists nothing, the same close asks again.
#[tokio::test]
async fn a_reply_in_a_turn_where_the_agent_listed_items_asks_nothing_more() {
    const CLOSE: &str = "Both are in. Want me to order it now?";
    let rig = rig_placing(None);
    let id = rig.start().await;
    let list = |items: Vec<ipc::WaitingInput>| ipc::SetWaitingFor { session_id: Some(id.clone()), items };
    let listed = ipc::WaitingInput {
        approves: false,
        id: "order".into(),
        text: "Pick the order".into(),
        act: None,
        options: Vec::new(),
        steps: Vec::new(),
        artifact: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
    };

    a_turn(&rig, &id, "order lunch").await;
    rig.fleet.waiting_for(None, list(vec![listed])).await.unwrap();
    rig.stand_in.finishes(0, CLOSE);
    ended_on(&rig, &id, CLOSE).await;
    assert_eq!(replied_items(&rig, &id).await, Vec::<String>::new());

    rig.fleet.waiting_for(None, list(Vec::new())).await.unwrap();
    assert_eq!(replied_items(&rig, &id).await, ["Want me to order it now?"]);
}

/// The Job linked to a feature, as a trailer links it, so what he settled in it reads under that feature.
async fn on_a_feature(rig: &Rig, id: &SessionId) {
    let link = store::KeptFeatureLink {
        feature_id: "feature-1".into(),
        kind: store::feature_link_kind::JOB.into(),
        target: id.as_str().into(),
        job: id.as_str().into(),
        title: String::new(),
        gist: String::new(),
        gist_by: String::new(),
        state: String::new(),
        via: "trailer".into(),
        at: "2026-11-18T09:00:00.000Z".into(),
    };
    rig.fleet.store().lock().await.put_feature_link(&link).unwrap();
}

#[tokio::test]
async fn what_he_chooses_on_a_question_is_filed_as_a_decision_of_the_features_the_job_changed() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    on_a_feature(&rig, &id).await;
    let fleet = Arc::clone(&rig.fleet);
    let session = id.as_str().to_string();
    let held = tokio::spawn(async move { fleet.session_permission(&session, asking()).await });
    let ask = waiting_on(&rig, &id).await;

    answer(&rig, &id, &ask.call, CallAnswer::AllowOnce, vec![chosen("Which toppings?", &["cheese", "ham"]), chosen("Which size?", &["L"])]).await.unwrap();
    held.await.unwrap().unwrap();

    let filed = rig.fleet.store().lock().await.feature_decisions("feature-1").unwrap();
    let mut said: Vec<(&str, &str)> = filed.iter().map(|one| (one.question.as_str(), one.choice.as_str())).collect();
    said.sort();
    assert_eq!(said, [("Which size?", "L"), ("Which toppings?", "cheese, ham")]);
}

#[tokio::test]
async fn a_question_answered_in_his_place_is_no_decision_of_his() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    on_a_feature(&rig, &id).await;
    let fleet = Arc::clone(&rig.fleet);
    let session = id.as_str().to_string();
    let held = tokio::spawn(async move { fleet.session_permission(&session, asking()).await });
    let ask = waiting_on(&rig, &id).await;

    let said = AnswerSessionAsk {
        session_id: id.clone(),
        call: ask.call.clone(),
        answer: CallAnswer::AllowOnce,
        note: None,
        answers: vec![chosen("Which toppings?", &["cheese"]), chosen("Which size?", &["S"])],
        folder: None,
        kind: None,
    };
    rig.fleet.session_ask_answered(said, false).await.unwrap();
    held.await.unwrap().unwrap();

    assert!(rig.fleet.store().lock().await.feature_decisions("feature-1").unwrap().is_empty());
}

/// The card's items on his list now, as `(id, text, option labels)`.
async fn listed(rig: &Rig, id: &SessionId) -> Vec<(String, String, Vec<String>)> {
    let record = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session;
    record.waiting_for.into_iter().filter(|one| one.source == ipc::WaitingSource::AskCard).map(|one| (one.id, one.text, one.options.into_iter().map(|choice| choice.label).collect())).collect()
}

#[tokio::test]
async fn each_question_of_a_card_is_its_own_item_with_its_choices_and_the_card_is_answered_once_every_one_is() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let fleet = Arc::clone(&rig.fleet);
    let session = id.as_str().to_string();
    let held = tokio::spawn(async move { fleet.session_permission(&session, asking()).await });
    let ask = waiting_on(&rig, &id).await;
    let (first, second) = (format!("ask:{}", ask.call), format!("ask:{}#1", ask.call));
    let labels = |all: &[&str]| all.iter().map(|one| one.to_string()).collect::<Vec<_>>();
    assert_eq!(
        listed(&rig, &id).await,
        [
            (first.clone(), "Which toppings?".to_string(), labels(&["cheese", "ham"])),
            (second.clone(), "Which size?".to_string(), labels(&["S", "L"])),
        ],
        "a pick of several lists its choices too"
    );

    let pick = |item: &str, choice: u32, text: Option<&str>| ipc::AnswerWaiting {
        session_id: id.clone(),
        item_id: item.into(),
        choice: Some(choice),
        text: text.map(str::to_string),
        mode: None,
        fixed: None,
        extras: Default::default(),
    };
    Arc::clone(&rig.fleet).answer_waiting(pick(&second, 1, Some("Thin crust"))).await.unwrap();
    assert_eq!(listed(&rig, &id).await.into_iter().map(|(item, ..)| item).collect::<Vec<_>>(), [first.clone()], "the answered question leaves at once");
    assert!(!held.is_finished(), "the card waits on its other question");

    Arc::clone(&rig.fleet).answer_waiting(pick(&first, 1, None)).await.unwrap();
    let RunOrNot::Allow { updated_input } = held.await.unwrap().unwrap() else {
        panic!("an answered card runs");
    };
    let said = |question: &str| updated_input.pointer(&format!("/answers/{question}")).and_then(|one| one.as_str()).map(str::to_string);
    assert_eq!((said("Which toppings?").as_deref(), said("Which size?").as_deref()), (Some("ham"), Some("L, Thin crust")));
    assert!(listed(&rig, &id).await.is_empty());
}

/// The owner, 29 Nov 2026: "they're not showing up in pocket". A question nobody answered in the hold is promised to
/// stay in his Needs you, so it is in `list_to_review`, which Pocket's To review reads, a question an item with its own
/// options. **Answering one there messages the Job as the Job page's deck does, and leaves the others standing.**
#[tokio::test]
async fn a_question_nobody_answers_in_the_hold_is_in_to_review_and_answering_it_there_messages_the_job() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let fleet = Arc::clone(&rig.fleet);
    let session = id.as_str().to_string();
    let held = tokio::spawn(async move { fleet.session_permission(&session, asking()).await });
    waiting_on(&rig, &id).await;
    assert!(matches!(held.await.unwrap().unwrap(), RunOrNot::Deny { .. }), "nobody answered in the hold");

    let listed = |list: &ipc::ToReview| -> Vec<ipc::ToReviewItem> {
        list.groups.iter().flat_map(|group| group.items.iter()).filter(|item| item.job.id == id).cloned().collect()
    };
    let list = rig.fleet.list_to_review(None).await.expect("listed");
    let items = listed(&list);
    let texts: Vec<&str> = items.iter().map(|item| item.row.text.as_str()).collect();
    assert_eq!(texts, ["Which toppings?", "Which size?"], "each question that lapsed is its own item: {items:?}");
    let toppings = &items[0];
    assert_eq!(toppings.kind, ipc::ToReviewKind::Question);
    assert_eq!(toppings.answer, ipc::ToReviewAnswer::AnswerWaiting);
    assert_eq!(toppings.row.source, ipc::WaitingSource::LapsedAsk);
    let ipc::NeedsYouAct::Answer { options, .. } = &toppings.row.act else {
        panic!("a question is answered by its options: {:?}", toppings.row.act);
    };
    let labels: Vec<&str> = options.iter().map(|one| one.label.as_str()).collect();
    assert_eq!(labels, ["cheese", "ham"], "its options are answerable where it is listed");

    Arc::clone(&rig.fleet)
        .answer_waiting(ipc::AnswerWaiting {
            session_id: id.clone(),
            item_id: toppings.row.id.clone(),
            choice: Some(1),
            text: None,
            mode: None,
            fixed: None,
            extras: Default::default(),
        })
        .await
        .expect("answered from To review");

    let said: Vec<String> = rig
        .rows(&id)
        .await
        .into_iter()
        .filter_map(|row| match row {
            SessionRow::Message { from: SessionVoice::You, text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(said, ["Answering your earlier question \"Which toppings?\": ham"], "the Job hears it as the deck's answer");

    let after = rig.fleet.list_to_review(None).await.expect("listed");
    let left: Vec<String> = listed(&after).into_iter().map(|item| item.row.text).collect();
    assert_eq!(left, ["Which size?"], "the question not yet answered still stands");
}

/// The owner, 30 Nov 2026: "now a bunch of jobs are showing questions I answered". A Job listed its timed-out
/// questions again as items, he answered those (`Re: <question>`), and once Fleet listed the originals they stood.
/// **His answer to an item titled with the question answers it**, as the deck's line does.
#[tokio::test]
async fn a_question_nobody_answered_in_time_is_cleared_by_his_answer_to_an_item_that_asked_it_again() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let fleet = Arc::clone(&rig.fleet);
    let session = id.as_str().to_string();
    let held = tokio::spawn(async move { fleet.session_permission(&session, asking()).await });
    waiting_on(&rig, &id).await;
    assert!(matches!(held.await.unwrap().unwrap(), RunOrNot::Deny { .. }), "nobody answered in the hold");

    Arc::clone(&rig.fleet)
        .send_session_message(ipc::SendSessionMessage {
            session_id: id.clone(),
            text: "Re: Which toppings?\nham\nThis settles the item, so Fleet took it off your waiting list.".into(),
            attachments: Vec::new(),
            mentions: Vec::new(),
            sketches: Vec::new(),
        })
        .await
        .expect("sent");

    let list = rig.fleet.list_to_review(None).await.expect("listed");
    let left: Vec<String> = list
        .groups
        .iter()
        .flat_map(|group| group.items.iter())
        .filter(|item| item.job.id == id && item.row.source == ipc::WaitingSource::LapsedAsk)
        .map(|item| item.row.text.clone())
        .collect();
    assert_eq!(left, ["Which size?"], "the answered question is gone, the other stands");
}

/// A question already on the agent's own list is not put to him again on a card. On 2 Dec 2026 a Job read its
/// kept item as dropped and asked it again in other words, with the same options: two cards for one question.
#[tokio::test]
async fn a_question_that_repeats_an_open_waiting_item_is_refused_naming_the_item() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let choice = |label: &str| ipc::WaitingOption { label: label.into(), description: None, picture: None };
    let listed = ipc::WaitingInput {
        approves: false,
        id: "pick-size".into(),
        text: "Which size shall I order for the party?".into(),
        act: Some(ipc::WaitingAct { kind: ipc::WaitingActKind::Answer, target: "pick-size".into(), on: None }),
        options: vec![choice("S"), choice("L")],
        steps: Vec::new(),
        artifact: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
    };
    rig.fleet
        .waiting_for(None, ipc::SetWaitingFor { session_id: Some(id.clone()), items: vec![listed] })
        .await
        .unwrap();

    let asked = tokio::time::timeout(std::time::Duration::from_secs(5), rig.fleet.session_permission(id.as_str(), asking())).await;
    let message = match asked {
        Ok(Ok(RunOrNot::Deny { message })) => message,
        Ok(Ok(_)) => panic!("the repeat was let through"),
        Ok(Err(_)) => panic!("the repeat failed rather than being refused"),
        Err(_) => panic!("the repeat was put to him and waits on his answer"),
    };
    assert!(message.contains("\"pick-size\""), "{message}");
    let hosted = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session.hosted.unwrap();
    assert!(hosted.asked.is_none(), "no card was raised");
}
