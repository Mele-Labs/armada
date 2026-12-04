//! His answer to a card reaches Bridge as one update: no record published after it still holds the ask
//! the thread head draws, and the ask row settles once. The owner saw the answered question flicker back in
//! another card, vanish, and the next question arrive with more flickers.

use std::sync::{Arc, Mutex};

use api::HostedSessions;
use ipc::{AskingToRun, Event, RunOrNot, SessionAskState, SessionId, SessionRow};

use fleet_support::session_host::{eventually, rig_placing, Rig};

const TWO: &str = r#"{"tool_name":"AskUserQuestion","tool_use_id":"toolu_1","input":{"questions":[
  {"question":"Which toppings?","header":"Toppings","multiSelect":false,
   "options":[{"label":"cheese","description":"Melted"},{"label":"ham","description":"Cured"}]},
  {"question":"Which size?","header":"Size","multiSelect":false,
   "options":[{"label":"S","description":"Small"},{"label":"L","description":"Large"}]}]}}"#;

const ONE: &str = r#"{"tool_name":"AskUserQuestion","tool_use_id":"toolu_1","input":{"questions":[
  {"question":"Which size?","header":"Size","multiSelect":false,
   "options":[{"label":"S","description":"Small"},{"label":"L","description":"Large"}]}]}}"#;

/// What one publish said of the card: whether the record holds the ask (the thread head's `asked`), and the
/// card's items on his list.
#[derive(Debug)]
enum Heard {
    Record { asked: bool, items: Vec<String> },
    Settled,
}

fn heard(rig: &Rig, id: &SessionId) -> Arc<Mutex<Vec<Heard>>> {
    let heard: Arc<Mutex<Vec<Heard>>> = Arc::default();
    let (seen, id) = (Arc::clone(&heard), id.clone());
    rig.fleet.events().tap(move |event| {
        let one = match event {
            Event::SessionChanged(record) if record.id == id => Heard::Record {
                asked: record.hosted.as_ref().is_some_and(|hosted| hosted.asked.is_some()),
                items: record
                    .waiting_for
                    .iter()
                    .filter(|one| one.source == ipc::WaitingSource::AskCard)
                    .map(|one| one.id.clone())
                    .collect(),
            },
            Event::SessionRow(changed) if changed.session_id == id => match &changed.row {
                SessionRow::Ask { state, .. } if *state != SessionAskState::Waiting => Heard::Settled,
                _ => return,
            },
            _ => return,
        };
        seen.lock().unwrap().push(one);
    });
    heard
}

async fn asked_card(rig: &Rig, id: &SessionId) -> ipc::CallInFlight {
    let found = Mutex::new(None);
    eventually(|| async {
        let asked = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session.hosted.unwrap().asked;
        *found.lock().unwrap() = asked.clone();
        asked.is_some()
    })
    .await;
    let asked = found.lock().unwrap().take();
    asked.expect("a card is open")
}

fn pick(id: &SessionId, item: &str, choice: u32) -> ipc::AnswerWaiting {
    ipc::AnswerWaiting {
        session_id: id.clone(),
        item_id: item.into(),
        choice: Some(choice),
        text: None,
        mode: None,
        fixed: None,
        extras: Default::default(),
    }
}

/// Every publish from the card's last answer on: none holds the ask, and the row settles once.
fn one_update(heard: &[Heard]) {
    let records: Vec<_> = heard.iter().filter(|one| matches!(one, Heard::Record { .. })).collect();
    assert!(!records.is_empty(), "the answer is published");
    for one in &records {
        let Heard::Record { asked, items } = one else { unreachable!() };
        assert!(!asked && items.is_empty(), "a record after the answer still draws the card: {heard:?}");
    }
    let settled = heard.iter().filter(|one| matches!(one, Heard::Settled)).count();
    assert_eq!(settled, 1, "the ask row settles once: {heard:?}");
}

async fn card_answered_once(questions: &str) {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let (fleet, session) = (Arc::clone(&rig.fleet), id.as_str().to_string());
    let asking: AskingToRun = ipc::decode("an ask", questions.as_bytes()).expect("an ask");
    let held = tokio::spawn(async move { fleet.session_permission(&session, asking).await });
    let card = asked_card(&rig, &id).await;
    let items: Vec<String> = (0..card.questions.len())
        .map(|at| match at {
            0 => format!("ask:{}", card.call),
            at => format!("ask:{}#{at}", card.call),
        })
        .collect();
    for item in items.iter().skip(1).rev() {
        Arc::clone(&rig.fleet).answer_waiting(pick(&id, item, 1)).await.unwrap();
    }

    let heard = heard(&rig, &id);
    Arc::clone(&rig.fleet).answer_waiting(pick(&id, &items[0], 1)).await.unwrap();
    let RunOrNot::Allow { .. } = held.await.unwrap().unwrap() else {
        panic!("an answered card runs");
    };
    one_update(&heard.lock().unwrap());
}

#[tokio::test]
async fn a_one_question_card_answered_from_needs_you_is_one_update_and_settles_once() {
    card_answered_once(ONE).await;
}

#[tokio::test]
async fn the_last_question_of_a_card_answered_from_needs_you_is_one_update_and_settles_once() {
    card_answered_once(TWO).await;
}
