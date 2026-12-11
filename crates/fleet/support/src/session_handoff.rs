//! The claim, written before the code: **a Job never starts its successor on its own; the owner
//! presses Carry on on Fleet's handoff card, and then a fresh Job, not a copy of the conversation,
//! takes the old one's place.** The Context rule raises one card with the Job's context, the limit and
//! three figures to be reminded at, and tells the Job nothing. One press answers it, and only Carry on
//! reaches the Job, asking it for its brief. The new Job is started first and told the handoff and the
//! brief; the old Job's ledger is handed to it with `release_session_holds` and its
//! target, and only then is the old Job ended. A hand that fails at any step leaves the old Job live
//! as it was and exactly one Job live, records `handoff_failed` with the reason, and the owner's Retry
//! runs it again. `docs/concepts/session/a-handed-off-job.md`.

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use api::{HostedSessions, Sessions};
use ipc::{
    AnswerWaiting, AskingToRun, AttachmentState, HandoffBrief, ReleaseSessionHolds,
    SessionId, SessionState, StartSession, WaitingSource, HANDOFF_YES,
};
use store::{AttachmentState as Kept, Holder, KeptAttachment};

use crate::agent_starts::{kind, rig, Rig};
use crate::session_host::eventually;
use fleet::session_host::replacing::FAULT;
use fleet::session_host::Start;

pub const BRIEF: &str = "The fix is on branch fix/reader. The lint run is open.";

pub fn asking(ask: &str) -> AskingToRun {
    ipc::decode("an ask", ask.as_bytes()).expect("an ask")
}

/// Job `id` sends `brief` with `handoff_brief`, as its agent does once the Context rule told it to.
pub async fn brief_sent(rig: &Rig, id: &SessionId, brief: &str) -> Result<ipc::SessionRecord, api::Refusal> {
    rig.fleet.handoff_brief(None, HandoffBrief { brief: brief.into(), session_id: Some(id.clone()) }).await
}

/// The handoff card waiting on `id` now, as his Needs you lists it.
pub async fn card_of(rig: &Rig, id: &SessionId) -> ipc::WaitingItem {
    let cards: Vec<ipc::WaitingItem> = rig.record(id).await.waiting_for.into_iter().filter(|one| one.source == WaitingSource::Handoff).collect();
    assert_eq!(cards.len(), 1, "one card: {cards:?}");
    cards.into_iter().next().unwrap()
}

/// The owner presses `label` on the handoff card waiting on `id`.
pub async fn pressed(rig: &Rig, id: &SessionId, label: &str) -> ipc::SessionRecord {
    let card = card_of(rig, id).await;
    let choice = card.options.iter().position(|one| one.label == label).unwrap_or_else(|| panic!("{label} on {card:?}"));
    let said = AnswerWaiting { session_id: id.clone(), item_id: card.id, choice: Some(choice as u32), text: None, mode: None, fixed: None, extras: Default::default() };
    Arc::clone(&rig.fleet).answer_waiting(said).await.expect("answered")
}

/// What the Job's process has been sent, every line.
pub fn told_to(rig: &Rig, id: &SessionId) -> Vec<String> {
    rig.stand_in.process_of(id.as_str()).map_or_else(Vec::new, |one| one.sent.lock().unwrap().clone())
}

/// The Context rule asks Job `id` for its brief, it sends [`BRIEF`], and the owner presses `label` on
/// the card. A Carry on waits for the hand to settle, and fails rather than hangs where it never does.
pub async fn asked_and_answered(rig: &Rig, id: &SessionId, label: &str) {
    let process = rig.stand_in.process_of(id.as_str()).expect("the job's process");
    assert!(!process.ended.load(Ordering::SeqCst), "the brief comes from a live process");
    rig.fleet.handoff_asked(id.as_str()).await;
    brief_sent(rig, id, BRIEF).await.expect("the card is raised");
    pressed(rig, id, label).await;
    if label == HANDOFF_YES {
        eventually(|| async { kind(&rig.record(id).await, "handoff_starting").is_some() }).await;
        eventually(|| async { standing(&rig.record(id).await, "handoff_starting").is_empty() }).await;
    }
}

pub async fn holding_a_pull_request(rig: &Rig, id: &SessionId) {
    let now = String::from("2026-10-18T09:00:00Z");
    rig.fleet
        .store()
        .lock()
        .await
        .attach(
            &KeptAttachment {
                holder: Holder::session(id.as_str()),
                kind: String::from("pr"),
                manifest_id: rig.manifest.as_str().to_string(),
                target: String::from("2430"),
                state: Kept::Standing,
                detail: Default::default(),
                since: now.clone(),
                changed_at: now,
            },
            false,
        )
        .unwrap();
}

pub async fn others(rig: &Rig, old: &SessionId) -> Vec<ipc::SessionRecord> {
    Arc::clone(&rig.fleet)
        .list_sessions(None, None, None)
        .await
        .expect("listed")
        .sessions
        .into_iter()
        .filter(|one| one.id != *old)
        .collect()
}

pub fn standing(record: &ipc::SessionRecord, kind: &str) -> Vec<String> {
    record
        .attachments
        .iter()
        .filter(|one| one.kind == kind && one.state == AttachmentState::Standing)
        .map(|one| one.target.clone())
        .collect()
}

pub fn live(all: &[ipc::SessionRecord]) -> usize {
    all.iter().filter(|one| one.state == SessionState::Live).count()
}

pub async fn all_of(rig: &Rig) -> Vec<ipc::SessionRecord> {
    Arc::clone(&rig.fleet).list_sessions(None, None, None).await.expect("listed").sessions
}

/// Break one step of the next hand, on this test's thread.
pub fn breaking(at: Option<&'static str>) {
    FAULT.with(|one| one.set(at));
}

/// The first process the new Job `id` starts, with nobody writing to it.
pub async fn start_of(rig: &Rig, id: &SessionId) -> Start {
    eventually(|| async { rig.stand_in.starts().iter().any(|one| one.session == id.as_str()) }).await;
    rig.stand_in.starts().into_iter().find(|one| one.session == id.as_str()).unwrap()
}

/// A hand a Fleet left partway, as the one that stopped left it: the new Job made and handed the
/// ledger, the old one live, and `handoff_starting` standing. `named` writes the new Job's id on the
/// mark, as this Fleet does; without it is an older Fleet's mark.
pub async fn left_partway(rig: &Rig, named: bool) -> (SessionId, SessionId) {
    let (old, _) = rig.an_agent_that_has_spoken().await;
    holding_a_pull_request(rig, &old).await;
    let since = rig.fleet.now().as_str().to_string();
    let new = rig
        .fleet
        .start_session(StartSession {
            harness: None,
            project: None,
            manifest_id: rig.manifest.clone(),
            title: Some("The agent".into()),
            model: None,
            effort: None,
            mode: None,
            root: None,
            fork: None,
            request: None,
            after: None,
            held: false,
            project_rows: Vec::new(),
            on_your_words: None,
            workflow: None,
        })
        .await
        .expect("started")
        .id;
    rig.fleet
        .release_session_holds(ReleaseSessionHolds { session_id: old.clone(), to_session_id: Some(new.clone()), rows: None })
        .await
        .expect("handed");
    let detail = match named {
        true => [(String::from("new"), new.as_str().to_string())].into(),
        false => Default::default(),
    };
    rig.fleet
        .store()
        .lock()
        .await
        .attach(
            &KeptAttachment {
                holder: Holder::session(old.as_str()),
                kind: String::from("handoff_starting"),
                manifest_id: rig.manifest.as_str().to_string(),
                target: old.as_str().to_string(),
                state: Kept::Standing,
                detail,
                since: since.clone(),
                changed_at: since,
            },
            false,
        )
        .unwrap();
    assert_eq!(live(&all_of(rig).await), 2, "broken as the owner found it");
    (old, new)
}

pub async fn rolled_back_at_boot(named: bool) {
    let rig = rig(None);
    let (old, new) = left_partway(&rig, named).await;

    assert_eq!(rig.fleet.handoffs_healed().await, 1);

    assert_eq!(live(&all_of(&rig).await), 1, "exactly one live job");
    let old_record = rig.record(&old).await;
    assert_eq!(old_record.state, SessionState::Live, "the old job stands");
    assert_eq!(rig.record(&new).await.state, SessionState::Ended, "the new one is closed");
    assert_eq!(standing(&old_record, "pr"), vec!["2430"], "the ledger came back");
    assert!(standing(&old_record, "handoff_starting").is_empty());
    let reason = kind(&old_record, "handoff_failed").and_then(|one| one.detail.get("reason").cloned());
    assert_eq!(reason.as_deref(), Some("fleet stopped during the hand off"));
    assert_eq!(standing(&old_record, "handoff_failed").len(), 1, "for its Retry");
}

// ---- The card, its answers, and the Large context setting ----

/// One main-thread turn of the Job holding `context` tokens, at `minute` past eight, read by the rules.
pub async fn turn_heard(rig: &Rig, id: &SessionId, minute: u32, context: u64) {
    // The telling waits for a quiet moment: the Job's turn has ended. A turn an answered card holds open does not end here.
    for _ in 0..20 {
        if !matches!(rig.fleet.hosts().of(id.as_str()).state().turn, ipc::SessionTurn::Working { .. }) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    let turn = store::KeptTurnUsage {
        message_id: format!("m{minute}"),
        at: format!("2026-10-18T{:02}:{:02}:00.000Z", 8 + minute / 60, minute % 60),
        model: "model-a".into(),
        input_tokens: 0,
        cache_creation_tokens: 0,
        cache_creation_1h_tokens: 0,
        cache_read_tokens: context,
        output_tokens: 1_000,
        tools: vec!["Edit".into()],
        subagent: false,
        bash_use: None,
    };
    rig.fleet.store().lock().await.keep_turn_usage(id.as_str(), &turn).unwrap();
    rig.fleet.usage_rules_read(&[id.as_str().to_string()]).await;
}

/// What Fleet said in the Job's thread that starts with `opening`.
pub async fn fleet_said(rig: &Rig, id: &SessionId, opening: &str) -> Vec<String> {
    rig.rows(id)
        .await
        .into_iter()
        .filter_map(|row| match row {
            ipc::SessionRow::Message { text, from: ipc::SessionVoice::Session { .. }, .. } if text.starts_with(opening) => Some(text),
            _ => None,
        })
        .collect()
}

pub async fn handoff_set(rig: &Rig, value: &str) {
    let changes = [(String::from("plan.contextHandoff"), Some(ipc::SettingValue::Text(value.into())))].into();
    api::Settings::save_settings(rig.fleet.as_ref(), ipc::SaveSettings { changes }).await.expect("saved");
}

/// The Job's call standing on `id`, once one is raised whose question is `question`.
pub async fn asked_card(rig: &Rig, id: &SessionId, question: &str) -> ipc::CallInFlight {
    let found = std::sync::Mutex::new(None);
    eventually(|| async {
        let asked = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session.hosted.unwrap().asked;
        let here = asked.filter(|one| one.questions.iter().any(|asked| asked.question == question));
        let held = here.is_some();
        *found.lock().unwrap() = here;
        held
    })
    .await;
    found.into_inner().unwrap().unwrap()
}

/// The Context rule raises the card on `id`, over the line at 312k.
pub async fn told_at_312k(rig: &Rig, id: &SessionId) {
    turn_heard(rig, id, 0, 312_000).await;
}

/// `id` at 312k, asked for a brief with `handoff_asked`, which the Context rule no longer calls, so a
/// `handoff_brief` raises the card. The setting is never, so the rule raises none of its own.
pub async fn asked_at_312k(rig: &Rig, id: &SessionId) {
    handoff_set(rig, "never").await;
    turn_heard(rig, id, 0, 312_000).await;
    rig.fleet.handoff_asked(id.as_str()).await;
}

/// The handoff cards on `id`'s thread, answered or not.
pub async fn cards(rig: &Rig, id: &SessionId) -> Vec<ipc::SessionRow> {
    rig.rows(id).await.into_iter().filter(|row| matches!(row, ipc::SessionRow::Handoff { .. })).collect()
}

pub const KEPT_ASK: &str = r#"{"tool_name":"AskUserQuestion","tool_use_id":"toolu_k","input":{"questions":[
  {"question":"Carry on in a new Job?","header":"Context","multiSelect":false,
   "options":[{"label":"Carry on in a new Job","description":"The fix is on branch fix/reader. The lint run is open."},
              {"label":"Stay here","description":""},
              {"label":"Don't ask again","description":""}]}]}}"#;

/// A question kept for a walk, as a Fleet that refused questions during one wrote it. Fleet no
/// longer writes the state, but a thread that holds one still reads, and answers, as it did.
pub async fn kept_for_a_walk(rig: &Rig, id: &SessionId) {
    kept_ask(rig, id, KEPT_ASK, "Carry on in a new Job?").await;
}

pub async fn kept_ask(rig: &Rig, id: &SessionId, call: &'static str, question: &str) {
    let (fleet, session) = (Arc::clone(&rig.fleet), id.as_str().to_string());
    let held = tokio::spawn(async move { fleet.session_permission(&session, asking(call)).await });
    let card = asked_card(rig, id, question).await;
    held.abort();
    let row = ipc::SessionRow::Ask {
        id: format!("ask-{}-{}", card.call, id.as_str()),
        at: rig.fleet.instant(),
        ask: card,
        state: ipc::SessionAskState::Kept,
        via: None,
    };
    rig.fleet.row_put(id.as_str(), row).await;
}

pub const OTHER_ASK: &str = r#"{"tool_name":"AskUserQuestion","tool_use_id":"toolu_o","input":{"questions":[
  {"question":"Which night?","header":"Night","multiSelect":false,
   "options":[{"label":"Friday","description":""},{"label":"Thursday","description":""}]}]}}"#;

/// How many lines the parent's process was sent that contain `text`.
pub fn parent_told(rig: &Rig, parent: &SessionId, text: &str) -> usize {
    rig.stand_in.process_of(parent.as_str()).map_or(0, |one| one.sent.lock().unwrap().iter().filter(|line| line.contains(text)).count())
}

/// Wait for `check`, naming `what` where it never comes true.
pub async fn until<F: std::future::Future<Output = bool>>(what: &str, mut check: impl FnMut() -> F) {
    for _ in 0..500 {
        if check().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("{what}: not within five seconds");
}

/// The links `start_another_session` writes for `group`: `started_by` on the child, `started_to` on the parent.
pub async fn linked_under(rig: &Rig, parent: &SessionId, child: &SessionId, group: &str) {
    let now = String::from("2026-08-26T08:00:00Z");
    let mut store = rig.fleet.store().lock().await;
    for (holder, kind, target) in [(child, "started_by", parent), (parent, "started_to", child)] {
        let link = KeptAttachment {
            holder: Holder::session(holder.as_str()),
            kind: kind.to_string(),
            manifest_id: rig.manifest.as_str().to_string(),
            target: target.as_str().to_string(),
            state: Kept::Spent,
            detail: [(String::from("group"), group.to_string())].into(),
            since: now.clone(),
            changed_at: now.clone(),
        };
        store.attach(&link, false).unwrap();
    }
}

/// A sketch of two boxes that asks `question`, shown for Job `id` under `title`.
pub fn sketch_shown(id: &SessionId, title: &str, question: &str) -> ipc::ShowSketch {
    let scene = r#"{"nodes":[{"id":"a","kind":"box","x":0,"y":0,"title":"Bridge"},{"id":"b","kind":"box","x":300,"y":0,"title":"Fleet"}],"edges":[{"id":"e1","from":"a","to":"b"}]}"#;
    ipc::decode(
        "a sketch to show",
        format!(r#"{{"title":"{title}","question":"{question}","session_id":"{}","scene":{scene}}}"#, id.as_str()).as_bytes(),
    )
    .unwrap()
}

pub fn waiting_ids(record: &ipc::SessionRecord) -> Vec<&str> {
    record.waiting_for.iter().map(|one| one.id.as_str()).collect()
}

pub const WALK_DONE: &str = "http://localhost:5173/done";
pub const WALK_OPEN: &str = "http://localhost:5173/open";
