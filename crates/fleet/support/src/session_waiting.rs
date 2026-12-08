//! What a session waits on the person for: the agent's list kept whole, Fleet's own items
//! merged in, and the one route that settles an item by where it came from.

use std::sync::Arc;

use api::{HostedSessions, Sessions};
use ipc::{
    AnswerWaiting, DismissWaiting, CallAnswer, CallInFlight, Instant, ManifestId,
    SessionRow, SessionVoice, SetWaitingFor, ShowWindow, WaitingAct, WaitingActKind,
    WaitingInput, WaitingOption, WindowTake,
};
use store::KeptWaiting;

use crate::session_host::{eventually, Rig};

pub fn kept(id: &str, kind: &str, target: &str) -> KeptWaiting {
    KeptWaiting {
        approves: false,
        item_id: id.into(),
        text: format!("text of {id}"),
        since: "2026-10-09T00:00:00Z".into(),
        act: Some((kind.into(), target.into())),
        options: Vec::new(),
        pictures: String::new(),
        artifact: String::new(),
        act_on: String::new(),
        steps: Vec::new(),
        read: String::new(),
        about_jobs: Vec::new(),
        area: String::new(),
    }
}

pub fn card(call: &str, question: Option<&str>) -> CallInFlight {
    let questions = match question {
        Some(question) => ipc::decode(
            "questions",
            format!(
                r#"[{{"question":"{question}","header":"Clock","multiSelect":false,
                  "options":[{{"label":"Fake","description":""}},{{"label":"Frozen","description":""}}]}}]"#
            )
            .as_bytes(),
        )
        .unwrap(),
        None => Vec::new(),
    };
    CallInFlight {
        call: call.into(),
        manifest_id: ManifestId::carried("armada"),
        asked_at: Instant::carried("2026-10-09T00:01:00Z"),
        tool: "Bash".into(),
        detail: "rm -rf build".into(),
        truncated: false,
        length: None,
        whole: None,
        rule: "Bash(rm:*)".into(),
        offers: vec![CallAnswer::AllowOnce, CallAnswer::Refuse],
        holding_for_seconds: 600,
        questions,
        reaches: None,
        reaches_to: None,
        kind: None,
    }
}

pub fn set(id: &ipc::SessionId, items: &[(&str, &str)]) -> SetWaitingFor {
    SetWaitingFor {
        session_id: Some(id.clone()),
        items: items
            .iter()
            .map(|(item, text)| WaitingInput {
                approves: false,
                id: (*item).into(),
                text: (*text).into(),
                act: Some(WaitingAct {
                    kind: WaitingActKind::Run,
                    target: "cargo test".into(),
                    on: None,
                }),
                options: vec![WaitingOption { label: "Yes".into(), description: None, picture: None }],
                steps: Vec::new(),
                artifact: None,
                read: None,
                about_jobs: Vec::new(),
                area: None,
            })
            .collect(),
    }
}

pub fn answer(id: &ipc::SessionId, item: &str) -> AnswerWaiting {
    AnswerWaiting {
        session_id: id.clone(),
        item_id: item.into(),
        choice: None,
        text: None,
        mode: None,
        fixed: None,
        extras: Default::default(),
    }
}

pub async fn waiting_call(rig: &Rig, id: &ipc::SessionId) -> String {
    let call = std::sync::Mutex::new(String::new());
    eventually(|| async {
        let asked = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session.hosted.unwrap().asked;
        match asked {
            Some(asked) => {
                *call.lock().unwrap() = asked.call;
                true
            }
            None => false,
        }
    })
    .await;
    call.into_inner().unwrap()
}

pub fn asking(body: &str) -> ipc::AskingToRun {
    ipc::decode("an ask", body.as_bytes()).expect("an ask")
}

pub const ONE_QUESTION: &str = r#"{"tool_name":"AskUserQuestion","tool_use_id":"t1","input":{"questions":[
  {"question":"Which clock?","header":"Clock","multiSelect":false,
   "options":[{"label":"Fake","description":""},{"label":"Frozen","description":""}]}]}}"#;

/// One item as an agent sends it for a walk: a `walk` act, the only thing Fleet reads as one.
pub fn said(id: &ipc::SessionId, item: &str, text: &str) -> SetWaitingFor {
    let act = WaitingAct { kind: WaitingActKind::Walk, target: "http://localhost:5187/?walk=filesAsATree".into(), on: None };
    SetWaitingFor {
        session_id: Some(id.clone()),
        items: vec![WaitingInput { approves: false, id: item.into(), text: text.into(), act: Some(act), options: Vec::new(), steps: Vec::new(), artifact: None, read: None, about_jobs: Vec::new(), area: None }],
    }
}

pub fn refused_for(answer: Result<ipc::SessionRecord, api::Refusal>) -> String {
    match answer {
        Err(api::Refusal::Unacceptable(error)) => error.message,
        other => panic!("expected the walk refused, got {other:?}"),
    }
}

pub async fn show(rig: &Rig, id: &ipc::SessionId, url: &str) -> ipc::SessionRecord {
    rig.fleet
        .show_window(None, ShowWindow { url: url.into(), title: Some(url.into()), session_id: Some(id.clone()), variations: Vec::new(), ..Default::default() })
        .await
        .unwrap()
}

pub async fn later() {
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
}

pub fn ids(record: &ipc::SessionRecord) -> Vec<&str> {
    record.waiting_for.iter().map(|one| one.id.as_str()).collect()
}

pub async fn say(rig: &Rig, id: &ipc::SessionId, text: &str) {
    rig.send(id, text).await;
}

pub fn takes(pairs: [(&str, &str); 2]) -> Vec<WindowTake> {
    pairs.map(|(name, url)| WindowTake { name: name.into(), url: url.into() }).into()
}

/// What the person has said to the session so far, oldest first.
pub async fn said_by_the_person(rig: &Rig, id: &ipc::SessionId) -> Vec<String> {
    rig.rows(id)
        .await
        .into_iter()
        .filter_map(|row| match row {
            SessionRow::Message { from: SessionVoice::You, text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

pub fn removal(id: &ipc::SessionId, item: &str, reason: Option<&str>) -> DismissWaiting {
    DismissWaiting { session_id: id.clone(), item_id: item.into(), reason: reason.map(str::to_string), misread: false }
}

/// The question "Which clock?" with options Fake and Frozen, asked and let lapse: nobody answered
/// inside the hold, and the thread holds nothing of his after it.
pub async fn lapsed_clock_question(rig: &Rig, id: &ipc::SessionId) {
    let row = SessionRow::Ask {
        id: format!("ask-lapsed-{}", id.as_str()),
        at: rig.fleet.instant(),
        ask: card("lapsed", Some("Which clock?")),
        state: ipc::SessionAskState::Unanswered,
        via: None,
    };
    rig.fleet.row_put(id.as_str(), row).await;
}

pub fn options_of(labels: &[&str]) -> Vec<WaitingOption> {
    labels.iter().map(|label| WaitingOption { label: (*label).into(), description: None, picture: None }).collect()
}

pub fn answer_item(id: &ipc::SessionId, item: &str, text: &str, labels: &[&str]) -> SetWaitingFor {
    SetWaitingFor {
        session_id: Some(id.clone()),
        items: vec![WaitingInput {
            approves: false,
            id: item.into(),
            text: text.into(),
            act: Some(WaitingAct { kind: WaitingActKind::Answer, target: String::new(), on: None }),
            options: options_of(labels),
            steps: Vec::new(),
            artifact: None,
            read: None,
            about_jobs: Vec::new(),
            area: None,
        }],
    }
}

pub fn picture(parts: &[&str]) -> ipc::OptionPicture {
    ipc::OptionPicture {
        image: "header.png".into(),
        width: 1200,
        height: 800,
        parts: parts
            .iter()
            .enumerate()
            .map(|(at, name)| ipc::PicturePart { name: (*name).into(), label: name.to_uppercase(), x: 0, y: at as u32 * 100, w: 1200, h: 100 })
            .collect(),
    }
}

/// A question of two options, the first a picture of two parts and the second words.
pub fn picture_question(rig: &Rig, id: &ipc::SessionId) -> SetWaitingFor {
    crate::picture_keeping::plant(rig, "header.png", &crate::picture_keeping::png(1200, 800));
    let mut set = answer_item(id, "header", "Which header?", &["Wide", "Words only"]);
    set.items[0].options[0].picture = Some(picture(&["nav", "hero"]));
    set
}

pub fn parts(id: &ipc::SessionId, picked: &[(u32, &str)]) -> ipc::AnswerWaitingParts {
    ipc::AnswerWaitingParts {
        session_id: id.clone(),
        item_id: "header".into(),
        parts_picked: picked.iter().map(|(option, part)| ipc::PartPicked { option: *option, part: (*part).into() }).collect(),
    }
}

/// One run item for Mac `on`.
pub fn for_mac(id: &ipc::SessionId, on: &str) -> SetWaitingFor {
    let mut set = set(id, &[("peers", "Read the peers on the other Mac")]);
    set.items[0].options = Vec::new();
    set.items[0].act = Some(WaitingAct { kind: WaitingActKind::Run, target: "curl -s localhost:4000/v1/peers".into(), on: Some(on.into()) });
    set
}
