//! The claim, written before the code: **his comment on a line of the Job's plan opens a margin thread on that line,
//! named by group and field, never by position. A new version that reorders the groups keeps the thread on its line,
//! and one that rewrites the line marks it gone. The agent's suggested edit waits on his Accept only while the plan
//! waits on his approval, and Accept records the next version with the edit, pending under the same one ask.**
//! `crates/ipc/operations/comment_margin.toml` and its neighbours, `docs/concepts/document.md`, *Margin threads*.

use std::sync::Arc;

use api::{HostedSessions, Margins, Refusal, Sessions};
use ipc::{
    ActOnMargin, AnswerThread, ApprovePlan, CommentMargin, GetMarginThreads, MarginAct, MarginAnchor, MarginOn, MarginState, MarginThread,
    MarginThreads, PlanField, PlanGroupInput, PlanSpot, RecordPlan, SessionId, SuggestEdit, ThreadItem, WaitingSource,
};

use fleet_support::document_answers::sent;
use fleet_support::session_host::{rig_placing, Rig};
use fleet_support::session_plan::{group, plan, read, recorded, running};

const GIVES: &str = "Notices wait until eight in the morning";
const TASK: &str = "Hold the notices";

/// The store's group and Fleet's, in the order given, Fleet's gives line as `gives`.
fn groups(fleet_first: bool, gives: &str) -> Vec<PlanGroupInput> {
    let store = PlanGroupInput { gives: Some("The rota keeps quiet hours".into()), ..group(None, "Store", "rust-engineer", &["crates/store"], &[(None, "Add the tables")]) };
    let fleet = PlanGroupInput { gives: Some(gives.into()), ..group(None, "Fleet", "rust-engineer", &["crates/fleet"], &[(None, TASK)]) };
    if fleet_first { vec![fleet, store] } else { vec![store, fleet] }
}

fn quiet_plan(id: &SessionId, fleet_first: bool, gives: &str) -> RecordPlan {
    RecordPlan { headline: Some("You get quiet hours for notices.".into()), summary: String::new(), ..plan(id, groups(fleet_first, gives)) }
}

fn spot(version: u32, group: Option<&str>, field: PlanField, task: Option<&str>) -> PlanSpot {
    PlanSpot { version, group: group.map(String::from), field, task: task.map(String::from) }
}

fn on_line(id: &SessionId, quote: &str, line: Option<PlanSpot>, text: &str, hold: bool) -> CommentMargin {
    CommentMargin {
        session_id: id.clone(),
        document: ipc::PLAN_DOCUMENT.into(),
        on: MarginOn::Passage { anchor: MarginAnchor { quote: quote.into(), block: None, section: None, plan: line } },
        text: text.into(),
        hold,
    }
}

fn act(id: &SessionId, thread: &str, act: MarginAct) -> ActOnMargin {
    ActOnMargin { session_id: id.clone(), thread: thread.into(), act }
}

fn thread<'a>(threads: &'a MarginThreads, id: &str) -> &'a MarginThread {
    threads.threads.iter().find(|one| one.id == id).expect("the thread")
}

async fn threads(rig: &Rig, id: &SessionId) -> MarginThreads {
    rig.fleet.get_margin_threads(GetMarginThreads { session_id: id.clone(), document: ipc::PLAN_DOCUMENT.into() }).await.unwrap()
}

/// The lines sent to the Job's process holding `containing`, as they read encoded on the wire.
fn told(rig: &Rig, id: &SessionId, containing: &str) -> usize {
    let encoded = containing.replace('"', "\\\"");
    rig.stand_in.process_of(id.as_str()).map_or(0, |process| process.sent.lock().unwrap().iter().filter(|line| line.contains(&encoded)).count())
}

fn code(refused: Result<impl std::fmt::Debug, Refusal>) -> String {
    match refused {
        Err(Refusal::Unacceptable(why)) => why.code,
        other => panic!("refused as unacceptable: {other:?}"),
    }
}

#[tokio::test]
async fn a_thread_on_a_plan_line_follows_it_by_group_and_field_and_is_gone_where_the_line_is_rewritten() {
    let rig = rig_placing(None);
    let id = running(&rig).await;
    let fleet = || Arc::clone(&rig.fleet);
    let nothing = fleet().comment_margin(on_line(&id, "eight", Some(spot(1, Some("g2"), PlanField::Gives, None)), "Why eight?", false)).await;
    assert_eq!(code(nothing), "fleet.margin_no_page", "no plan is recorded yet");
    recorded(&rig, quiet_plan(&id, false, GIVES)).await;

    // A comment on Fleet's gives line, sent now: the thread holds its line, and the agent reads the group and the line.
    let gives = spot(1, Some("g2"), PlanField::Gives, None);
    let sent_now = fleet().comment_margin(on_line(&id, "until eight", Some(gives.clone()), "Why eight?", false)).await.unwrap();
    assert_eq!(sent_now.document, "plan");
    let m1 = thread(&sent_now, "m1");
    assert_eq!((m1.state, m1.gone, m1.anchor.plan.as_ref(), m1.anchor.section.as_deref()), (MarginState::Open, false, Some(&gives), None));
    assert_eq!(told(&rig, &id, "His margin comments on your plan:"), 1);
    assert_eq!(told(&rig, &id, "Thread m1, Plan, group \"Fleet\", gives line: \"until eight\": Why eight?"), 1);
    assert_eq!(sent(&rig.rows(&id).await).last().unwrap(), "Comments on Plan\nOn \"until eight\": Why eight?");

    // A task by its title, held; the headline, which has no group.
    let task = spot(1, Some("g2"), PlanField::Task, Some(TASK));
    fleet().comment_margin(on_line(&id, "the notices", Some(task.clone()), "Which notices?", true)).await.unwrap();
    let headline = fleet().comment_margin(on_line(&id, "quiet hours", Some(spot(1, None, PlanField::Headline, None)), "Only notices?", true)).await.unwrap();
    assert!(!thread(&headline, "m3").gone);
    assert_eq!(code(fleet().comment_margin(on_line(&id, "eight", None, "No line", false)).await), "fleet.margin_plan_line");
    assert_eq!(code(fleet().comment_margin(on_line(&id, "eight", Some(spot(1, None, PlanField::Gives, None)), "No group", false)).await), "fleet.margin_plan_line");

    // Version 2 puts Fleet's group first: each thread stays on its line.
    recorded(&rig, quiet_plan(&id, true, GIVES)).await;
    let now = threads(&rig, &id).await;
    assert!(now.threads.iter().all(|one| !one.gone), "{:?}", now.threads);
    assert_eq!(thread(&now, "m1").anchor.plan.as_ref(), Some(&gives));
    assert_eq!(thread(&now, "m2").anchor.plan.as_ref(), Some(&task));

    // Version 3 rewrites the gives line: m1 keeps its quote and is gone, and the task's thread is not.
    recorded(&rig, quiet_plan(&id, true, "Notices wait until nine in the morning")).await;
    let now = threads(&rig, &id).await;
    let m1 = thread(&now, "m1");
    assert_eq!((m1.anchor.quote.as_str(), m1.gone), ("until eight", true));
    assert!(!thread(&now, "m2").gone);

    // Version 4 holds the words again: the mark clears.
    recorded(&rig, quiet_plan(&id, false, GIVES)).await;
    assert!(!thread(&threads(&rig, &id).await, "m1").gone);
}

#[tokio::test]
async fn accept_records_the_plans_next_version_pending_and_an_approved_plan_takes_no_suggested_edit() {
    let rig = rig_placing(None);
    let id = running(&rig).await;
    let fleet = || Arc::clone(&rig.fleet);
    recorded(&rig, quiet_plan(&id, false, GIVES)).await;
    let gives = spot(1, Some("g2"), PlanField::Gives, None);
    fleet().comment_margin(on_line(&id, "until eight", Some(gives), "Eight is late.", false)).await.unwrap();
    let answer = AnswerThread { session_id: Some(id.clone()), thread: "m1".into(), text: "Nine would miss the standup.".into() };
    fleet().answer_thread(None, answer).await.unwrap();

    // Make this change on a pending plan asks for suggest_edit, and the edit must stand in the thread's line.
    fleet().act_on_margin_thread(act(&id, "m1", MarginAct::MakeChange)).await.unwrap();
    assert_eq!(told(&rig, &id, "Call suggest_edit with thread m1"), 1);
    let unfit = SuggestEdit { session_id: Some(id.clone()), thread: "m1".into(), struck: "quiet hours".into(), added: "x".into() };
    assert_eq!(code(fleet().suggest_edit(None, unfit).await), "fleet.margin_edit_unfit", "words of another line");
    let edit = SuggestEdit { session_id: Some(id.clone()), thread: "m1".into(), struck: "eight".into(), added: "seven".into() };
    assert_eq!(fleet().suggest_edit(None, edit).await.unwrap().state, MarginState::Suggested);
    assert_eq!(read(&rig, &id).await.plan.expect("a plan").version, 1, "a suggestion records nothing");

    // Accept: version 2 with the edit, still pending under the one ask, and the agent told which version holds it.
    let accepted = fleet().act_on_margin_thread(act(&id, "m1", MarginAct::Accept)).await.unwrap();
    let m1 = thread(&accepted, "m1");
    assert_eq!((m1.anchor.quote.as_str(), m1.gone, m1.state), ("until seven", false, MarginState::Answered));
    assert_eq!(m1.suggestion.as_ref().and_then(|one| one.decided.as_ref()).and_then(|one| one.revision), Some(2));
    assert_eq!(told(&rig, &id, "Plan v2 holds it"), 1);
    let record = read(&rig, &id).await;
    let plan = record.plan.expect("a plan");
    assert_eq!((plan.version, plan.approved), (2, false));
    let fleet_group = plan.groups.iter().find(|one| one.id == "g2").expect("Fleet's group");
    assert_eq!(fleet_group.gives.as_deref(), Some("Notices wait until seven in the morning"));
    let asks: Vec<&str> = record.waiting_for.iter().filter(|one| one.source == WaitingSource::Plan).map(|one| one.id.as_str()).collect();
    assert_eq!(asks, ["plan:2"], "one ask, for the edited version");

    // The Job's thread draws each round as one on the plan, titled Plan.
    let read = ipc::JobThreadRead { session_id: id.clone(), before: None, limit: None, upto: None };
    let items = fleet().get_job_thread(read).await.unwrap().items;
    let cards: Vec<(&str, &str, &str)> = items
        .iter()
        .filter_map(|item| match item {
            ThreadItem::Margin(card) => Some((card.page.as_str(), card.title.as_str(), card.summary.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(cards.last(), Some(&("plan", "Plan", "The change is in plan v2")), "{cards:?}");

    // Approved, the plan takes no suggested edit: the agent is told to record a new version and ask again.
    Arc::clone(&rig.fleet).approve_plan(ApprovePlan { session_id: id.clone(), version: 2 }).await.unwrap();
    let late = SuggestEdit { session_id: Some(id.clone()), thread: "m1".into(), struck: "seven".into(), added: "six".into() };
    let refused = fleet().suggest_edit(None, late).await;
    let Err(Refusal::Unacceptable(why)) = &refused else { panic!("refused: {refused:?}") };
    assert_eq!(why.code, "fleet.margin_plan_approved");
    assert!(why.message.contains("ask_again"), "{}", why.message);
}
