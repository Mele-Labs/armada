//! What an agent is told after it acts on its own Session, against a row that has grown long.
//!
//! The row of a long Session weighs 36 to 62 KB and every answer was pasted into the agent's
//! context for good. Through the door the four acts answer a receipt; Bridge's route, the same
//! handler without the door's mark, answers the row as it was.

use std::collections::BTreeMap;

use axum::body::Body;
use axum::http::Request;
use http_body_util::BodyExt;
use ipc::{
    Attachment, AttachmentState, Instant, ManifestId, SessionId, SessionOrigin, SessionRecord,
    SessionState, SessionUsage, WaitingItem, WaitingSource, WindowPlace,
};
use serde::Deserialize;
use tower::ServiceExt;

use crate::tests::fake::FakeDaemon;
use crate::tests::shapes::run_id;
use crate::{router, Broadcaster, Served, DOOR_PATH};

/// A receipt for a normal call is well under this, whatever the row weighs.
const MOST_A_RECEIPT_MAY_WEIGH: usize = 600;

fn at() -> Instant {
    Instant::carried("2026-10-13T09:00:00.000Z")
}

fn waiting(id: &str, text: &str, source: WaitingSource, place: Option<WindowPlace>) -> WaitingItem {
    WaitingItem {
        order: 0,
        why: String::new(),
        approves: false,
        id: id.to_string(),
        text: text.to_string(),
        since: at(),
        source,
        act: None,
        options: Vec::new(),
        steps: Vec::new(),
        place,
        confirmed: false,
        holders: Vec::new(),
        creating_since: None,
        create_refused: None,
        artifact: None,
        goal_met: None,
        done: None,
        quiz: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
        check_leftovers: None,
        check_ask: None,
        first_mate: None,
    }
}

/// A Session with a long past: forty merged pull requests, each carrying the body the forge gave.
pub(super) fn long_lived() -> SessionRecord {
    let attachments = (0..40)
        .map(|old| Attachment {
            kind: "pr".to_string(),
            manifest_id: Some(ManifestId::carried("armada")),
            target: format!("{}", 1_000 + old),
            state: AttachmentState::Spent,
            detail: BTreeMap::from([
                ("title".to_string(), format!("An earlier change number {old}")),
                ("body".to_string(), "What this changes, and why. ".repeat(80)),
            ]),
            since: at(),
            changed_at: at(),
        })
        .collect();
    SessionRecord {
        id: SessionId::carried("session-1"),
        mac: None,
        harness: "a-harness".to_string(),
        origin: SessionOrigin::Terminal,
        manifest_id: Some(ManifestId::carried("armada")),
        cwd: "/work/armada".to_string(),
        title: Some("A long Session".to_string()),
        state: SessionState::Live,
        started_at: at(),
        last_seen_at: at(),
        last_turn_at: Some(at()),
        ended_at: None,
        end_reason: None,
        usage: SessionUsage::default(),
        attachments,
        hosted: None,
        terminal: None,
        mod_out_of_date: false,
        mod_version: None,
        tools_missing: None,
        running: Vec::new(),
        with_parent: Vec::new(),
        with_first_mate: Vec::new(),
        waiting_for: vec![
            WaitingItem {
                act: Some(ipc::WaitingAct { kind: ipc::WaitingActKind::Run, target: "scripts/restart".into(), on: None }),
                steps: vec!["Quit Bridge".into(), "Run `scripts/restart`".into()],
                ..waiting("merge", "Approve the pull request", WaitingSource::Agent, None)
            },
            WaitingItem {
                options: vec![
                    ipc::WaitingOption { label: "The first".into(), description: None, picture: None },
                    ipc::WaitingOption { label: "The second".into(), description: Some("Slower".into()), picture: None },
                ],
                ..waiting("pick", "Which of the two", WaitingSource::Agent, None)
            },
            waiting("walk:http://localhost:5173/", "Walk the page", WaitingSource::Walk, None),
            waiting(
                "window_ask:7",
                "Is this the right label?",
                WaitingSource::WindowAsk,
                Some(WindowPlace {
                    url: "http://localhost:5173/".to_string(),
                    selector: ".label".to_string(),
                    text: None,
                }),
            ),
            WaitingItem {
                artifact: Some("draft:Pull request description for the label".into()),
                ..waiting("draft:9", "Pull request description for the label", WaitingSource::Draft, None)
            },
        ],
        done_since: Some(at()),
        done_summary: None,
        done_sign_off: None,
        so_far: None,
        standing: None,
        held_until: None,
        pace_held: None,
        snoozed_until: None,
        prioritised: false,
        context_breakdown: None,
        loadout_summary: None,
        on_your_words: false,
        r#mod: false,
        from_job: None,
        from_tab: None,
        mod_of_bay: false,
        operator: false,
        side_job: false,
        auto_land: false,
        activity: None,
        build: None,
        workflow: None,
        proposal: None,
        plan: None,
        touches: Vec::new(),
        workflow_step: None,
        judge_readings: Vec::new(),
        closed: Vec::new(),
        answers: Vec::new(),
        waits: None,
        also_waits: Vec::new(),
        queued_for_place: false,
        live_wait: None,
        later: Vec::new(),
        held_open_by: Vec::new(),
        slot_wait: None,
        stopped: None,
        repairing: None,
        stop_told_by: None,
        turn_since: None,
        last_heard_at: None,
        started: None,
        workflow_visits: Vec::new(),
        skipped_steps: Vec::new(),
        workflow_waiting_on: Vec::new(),
        workflow_strip: None,
        workflow_copy: None,
        in_flight: Vec::new(),
        mark: None,
        viewed_at: None,
        compact: None,
        lanes: None,
        pull_request_drafts: Vec::new(),
        claim_waits: Vec::new(),
        clashes: Vec::new(),
        claims_unsent: false,
        answer_unread: false,
        features: Vec::new(),
    }
}

fn a_fleet() -> (axum::Router, SessionRecord) {
    let row = long_lived();
    let daemon = FakeDaemon::new(Broadcaster::new());
    *daemon.session_row.lock().expect("session row") = Some(row.clone());
    (router(Served::by(daemon, run_id(), Broadcaster::new())), row)
}

async fn text_of(response: axum::response::Response) -> String {
    let bytes = response.into_body().collect().await.expect("a readable body").to_bytes();
    String::from_utf8_lossy(&bytes).to_string()
}

#[derive(Deserialize)]
struct Message {
    result: Outcome,
}

#[derive(Deserialize)]
struct Outcome {
    content: Vec<Block>,
}

#[derive(Deserialize)]
struct Block {
    text: String,
}

/// The tool's answer as the agent reads it.
async fn through_the_door(app: &axum::Router, tool: &str, body: &str) -> String {
    let request = Request::builder()
        .method("POST")
        .uri(DOOR_PATH)
        .header("content-type", "application/json")
        .body(Body::from(format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"{tool}","arguments":{{"body":{body}}}}}}}"#
        )))
        .expect("a well-formed request");
    let answered = text_of(app.clone().oneshot(request).await.expect("the router answers")).await;
    let message: Message = ipc::decode("a tool answer", answered.as_bytes()).expect("JSON-RPC");
    message.result.content.into_iter().next().expect("text content").text
}

/// Bridge's route, or any caller the door did not make.
async fn on_the_route(app: &axum::Router, path: &str, body: &str) -> String {
    let request = Request::builder()
        .method("POST")
        .uri(path)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .expect("a well-formed request");
    text_of(app.clone().oneshot(request).await.expect("the router answers")).await
}

const SHOW: &str = r#"{"url":"http://localhost:5173/","title":"The label"}"#;
const SKETCH: &str = r#"{"title":" Request flow ","question":"Does this read right?","scene":{"nodes":[{"id":"a","kind":"box","x":0,"y":0}],"edges":[]}}"#;
const WITHDRAW: &str = r#"{"url":"http://localhost:5173/"}"#;

const FILE: &str = r#"{"path":"/work/armada/notes/plan.md"}"#;
const ASK: &str = r#"{"question":"Is this the right label?","url":"http://localhost:5173/","selector":".label"}"#;
const DRAFT: &str = r#"{"title":" Pull request description for the label ","text":"Renames the label.","before":"WIP"}"#;
const WITHDRAW_SKETCH: &str = r#"{"title":" Request flow "}"#;
const WITHDRAW_DOCUMENT: &str = r#"{"path":" .armada/documents/lease.html "}"#;
const WITHDRAW_DRAFT: &str = r#"{"draft":" draft:9 "}"#;
const WITHDRAW_QUIZ: &str = r#"{"round":" 01abc "}"#;
const BRIEF: &str = r#"{"brief":"The fix is on branch fix/reader."}"#;
const WAIT: &str = r#"{"items":[{"id":"merge","text":"Approve the pull request"}]}"#;

#[tokio::test]
async fn waiting_for_answers_each_item_as_it_was_kept_with_its_act_steps_and_options() {
    let (app, row) = a_fleet();
    assert!(ipc::encode(&row).expect("a row encodes").len() > 40_000, "the fixture is too light");
    let said = through_the_door(&app, "waiting_for", WAIT).await;
    assert!(said.len() < MOST_A_RECEIPT_MAY_WEIGH, "{} bytes: {said}", said.len());
    assert_eq!(
        said,
        r#"{"session_id":"session-1","waiting_for":[{"id":"merge","text":"Approve the pull request","act":{"kind":"run","target":"scripts/restart"},"steps":["Quit Bridge","Run `scripts/restart`"]},{"id":"pick","text":"Which of the two","options":[{"label":"The first"},{"label":"The second","description":"Slower"}]}],"fleet":[{"id":"walk:http://localhost:5173/","kind":"walk","text":"Walk the page"},{"id":"window_ask:7","kind":"window_ask","text":"Is this the right label?"},{"id":"draft:9","kind":"draft","text":"Pull request description for the label"}]}"#
    );
}

#[tokio::test]
async fn waiting_for_lists_fleets_items_apart_from_the_agents_own() {
    let (app, _) = a_fleet();
    let said = through_the_door(&app, "waiting_for", WAIT).await;
    let (own, fleet) = said.split_once(r#""fleet":"#).expect("the receipt lists Fleet's items");
    assert!(own.contains(r#""id":"merge""#) && own.contains(r#""id":"pick""#), "{said}");
    assert!(!own.contains("walk:"), "{said}");
    assert!(fleet.contains(r#"{"id":"walk:http://localhost:5173/","kind":"walk","text":"Walk the page"}"#), "{said}");
    assert!(!fleet.contains(r#""id":"merge""#), "{said}");
}

/// A Job another Job started asked a question after a Fleet notice: Fleet kept it for the Job above, and the
/// receipt that read `[]` made the agent ask the person a second time.
#[tokio::test]
async fn waiting_for_lists_a_question_held_for_the_job_above_as_kept() {
    let held = WaitingItem {
        act: Some(ipc::WaitingAct { kind: ipc::WaitingActKind::Answer, target: "harbour-key".into(), on: None }),
        options: vec![
            ipc::WaitingOption { label: "Yes".into(), description: None, picture: None },
            ipc::WaitingOption { label: "No".into(), description: None, picture: None },
        ],
        ..waiting("harbour-key", "May I open the harbour test site as you?", WaitingSource::Agent, None)
    };
    let daemon = FakeDaemon::new(Broadcaster::new());
    *daemon.session_row.lock().expect("session row") = Some(SessionRecord { waiting_for: Vec::new(), with_parent: vec![held], ..long_lived() });
    let app = router(Served::by(daemon, run_id(), Broadcaster::new()));
    let said = through_the_door(&app, "waiting_for", WAIT).await;
    assert_eq!(
        said,
        r#"{"session_id":"session-1","waiting_for":[{"id":"harbour-key","text":"May I open the harbour test site as you?","act":{"kind":"answer","target":"harbour-key"},"options":[{"label":"Yes"},{"label":"No"}],"with_parent":true}]}"#
    );
}

#[tokio::test]
async fn show_window_answers_the_address_it_showed() {
    let (app, _) = a_fleet();
    let said = through_the_door(&app, "show_window", SHOW).await;
    assert!(said.len() < MOST_A_RECEIPT_MAY_WEIGH, "{} bytes: {said}", said.len());
    assert_eq!(
        said,
        r#"{"session_id":"session-1","window":"http://localhost:5173/","title":"The label"}"#
    );
}

#[tokio::test]
async fn withdraw_window_answers_the_address_it_took_back() {
    let (app, _) = a_fleet();
    let said = through_the_door(&app, "withdraw_window", WITHDRAW).await;
    assert!(said.len() < MOST_A_RECEIPT_MAY_WEIGH, "{} bytes: {said}", said.len());
    assert_eq!(said, r#"{"session_id":"session-1","withdrawn":"http://localhost:5173/"}"#);
}

#[tokio::test]
async fn withdraw_sketch_answers_the_title_it_took_back() {
    let (app, _) = a_fleet();
    let said = through_the_door(&app, "withdraw_sketch", WITHDRAW_SKETCH).await;
    assert!(said.len() < MOST_A_RECEIPT_MAY_WEIGH, "{} bytes: {said}", said.len());
    assert_eq!(said, r#"{"session_id":"session-1","withdrawn":"Request flow"}"#);
}

#[tokio::test]
async fn withdraw_document_answers_the_page_it_took_back() {
    let (app, _) = a_fleet();
    let said = through_the_door(&app, "withdraw_document", WITHDRAW_DOCUMENT).await;
    assert!(said.len() < MOST_A_RECEIPT_MAY_WEIGH, "{} bytes: {said}", said.len());
    assert_eq!(said, r#"{"session_id":"session-1","withdrawn":".armada/documents/lease.html"}"#);
}

#[tokio::test]
async fn show_sketch_answers_the_title_it_kept() {
    let (app, _) = a_fleet();
    let said = through_the_door(&app, "show_sketch", SKETCH).await;
    assert!(said.len() < MOST_A_RECEIPT_MAY_WEIGH, "{} bytes: {said}", said.len());
    assert_eq!(said, r#"{"session_id":"session-1","sketch":"Request flow"}"#);
}

const PLAN: &str = r#"{"groups":[{"title":"Rotate","agent":"rust-engineer","paths":["crates/store"],"tasks":[{"title":"Rotate at midnight"}]}]}"#;

fn pending_plan() -> ipc::SessionPlan {
    ipc::SessionPlan {
        sketches: Vec::new(),
        version: 2,
        headline: None,
        you_see: None,
        summary: String::new(),
        recorded_at: at(),
        approved: false,
        approved_at: None,
        set_aside_at: None,
        scope: vec!["crates/store".to_string()],
        groups: vec![ipc::SessionPlanGroup {
            sketches: Vec::new(),
            id: "g1".to_string(),
            agent: "rust-engineer".to_string(),
            title: "Rotate".to_string(),
            gives: None,
            look: None,
            preview: false,
            rounds: 0,
            paths: vec!["crates/store".to_string()],
            issue: None,
            lands_in: ipc::PlanLandsIn::default(),
            own_job: false,
            gate: Default::default(),
            gate_closed: None,
            gate_checks: None,
            tasks: vec![ipc::SessionPlanTask {
                id: "t1".to_string(),
                text: "Rotate at midnight".to_string(),
                state: ipc::PlanTaskState::Open,
                seen: false,
                marked: None,
                stale: None,
                changed_at: None,
            }],
            worked_at: None,
        }],
        changes: None,
        sketch: None,
        held_by: Vec::new(),
        held: None,
        other_macs: Vec::new(),
    }
}

#[tokio::test]
async fn record_plan_answers_the_version_and_each_id_fleet_gave() {
    let called = waiting("plan:2", "Plan to approve", WaitingSource::Plan, None);
    let daemon = FakeDaemon::new(Broadcaster::new());
    *daemon.session_row.lock().expect("session row") = Some(SessionRecord { plan: Some(pending_plan()), waiting_for: vec![called], ..long_lived() });
    let app = router(Served::by(daemon, run_id(), Broadcaster::new()));
    let said = through_the_door(&app, "record_plan", PLAN).await;
    assert!(said.len() < MOST_A_RECEIPT_MAY_WEIGH, "{} bytes: {said}", said.len());
    assert_eq!(
        said,
        r#"{"session_id":"session-1","plan":{"version":2,"task_list":"Your task list is this plan. Keep each task word for word and update its status as you work. In Codex use update_plan. Use TaskCreate and TaskUpdate where the harness provides them.","groups":[{"id":"g1","title":"Rotate","tasks":[{"id":"t1","title":"Rotate at midnight"}]}]}}"#
    );
}

/// 6 Dec 2026: a started Job recorded a plan with no page shown, and was told the owner approves it once he has approved
/// every page, naming none. The plan waited on the Job above (armada-iima).
#[tokio::test]
async fn record_plan_held_for_the_job_above_names_it_and_no_page() {
    let daemon = FakeDaemon::new(Broadcaster::new());
    let called = waiting("plan:2", "Plan to approve", WaitingSource::Plan, None);
    *daemon.session_row.lock().expect("session row") =
        Some(SessionRecord { plan: Some(pending_plan()), waiting_for: Vec::new(), with_parent: vec![called], ..long_lived() });
    let app = router(Served::by(daemon, run_id(), Broadcaster::new()));
    let said = through_the_door(&app, "record_plan", PLAN).await;
    assert!(!said.contains(r#""held""#), "no page holds it: {said}");
    assert!(said.contains(r#""waits_on":"This plan waits on the Job that started you: it approves it, or passes it up to the owner.""#), "{said}");
}

#[tokio::test]
async fn record_plan_held_for_the_first_mate_names_it() {
    let daemon = FakeDaemon::new(Broadcaster::new());
    let called = waiting("plan:2", "Plan to approve", WaitingSource::Plan, None);
    *daemon.session_row.lock().expect("session row") =
        Some(SessionRecord { plan: Some(pending_plan()), waiting_for: Vec::new(), with_first_mate: vec![called], ..long_lived() });
    let app = router(Served::by(daemon, run_id(), Broadcaster::new()));
    let said = through_the_door(&app, "record_plan", PLAN).await;
    assert!(!said.contains(r#""held""#), "no page holds it: {said}");
    assert!(said.contains(r#""waits_on":"This plan waits on your project's first mate: it approves it, or passes it up to the owner.""#), "{said}");
}

/// A plan re-recorded after he approved a walk the step lists stands with no card, so the agent must
/// be told to go on: else it waits on an approval he is never shown.
#[tokio::test]
async fn record_plan_says_so_when_the_plan_stands_with_no_card() {
    let daemon = FakeDaemon::new(Broadcaster::new());
    let plan = ipc::SessionPlan { version: 6, approved: true, approved_at: Some(at()), ..pending_plan() };
    *daemon.session_row.lock().expect("session row") =
        Some(SessionRecord { plan: Some(plan), waiting_for: Vec::new(), ..long_lived() });
    let app = router(Served::by(daemon, run_id(), Broadcaster::new()));
    let said = through_the_door(&app, "record_plan", PLAN).await;
    assert!(
        said.contains(r#""stands":"This plan stands approved as recorded: its step does not ask the owner, or he already approved what it lists, so Fleet puts no plan to him. Carry on with its tasks, and do not wait for or ask about its approval.""#),
        "{said}"
    );
    assert!(!said.contains(r#""held""#), "a plan that stands is not held: {said}");
}

#[tokio::test]
async fn record_plan_names_each_window_that_holds_it_and_what_settles_it() {
    let daemon = FakeDaemon::new(Broadcaster::new());
    let held_by = vec![
        ipc::PlanHold { url: "http://localhost:5173/one".into(), why: ipc::PlanHoldWhy::Unapproved },
        ipc::PlanHold { url: "http://localhost:5173/two".into(), why: ipc::PlanHoldWhy::Changed },
    ];
    let plan = ipc::SessionPlan { held_by, ..pending_plan() };
    *daemon.session_row.lock().expect("session row") =
        Some(SessionRecord { plan: Some(plan), waiting_for: Vec::new(), ..long_lived() });
    let app = router(Served::by(daemon, run_id(), Broadcaster::new()));
    let said = through_the_door(&app, "record_plan", PLAN).await;
    assert!(
        said.contains(" http://localhost:5173/one: not approved since you last showed it. It is in his Needs you list, and his Approve settles it. A walk he has moved past is taken back with withdraw_window. http://localhost:5173/two: changed since you last showed it. Show it again with show_window when it is ready, and his Approve settles it.\""),
        "{said}"
    );
}

#[tokio::test]
async fn record_plan_hands_the_daemon_whether_the_agent_said_the_person_would_see_it() {
    let seen_by = |body: &str| {
        let body = body.to_string();
        async move {
            let daemon = FakeDaemon::new(Broadcaster::new());
            let kept = daemon.plans_seen.clone();
            let app = router(Served::by(daemon, run_id(), Broadcaster::new()));
            through_the_door(&app, "record_plan", &body).await;
            let kept = kept.lock().expect("plans seen").clone();
            kept
        }
    };
    let with = PLAN.replacen('{', r#"{"seen":true,"#, 1);
    assert_eq!(seen_by(&with).await, [true]);
    assert_eq!(seen_by(PLAN).await, [false], "left out, it is false");
}

#[tokio::test]
async fn record_plan_hands_the_daemon_each_groups_seen_mark_in_the_plans_order() {
    let daemon = FakeDaemon::new(Broadcaster::new());
    let kept = daemon.groups_seen.clone();
    let app = router(Served::by(daemon, run_id(), Broadcaster::new()));
    let two = r#"{"groups":[{"title":"Rotate","agent":"rust-engineer","paths":["crates/store"],"tasks":[{"title":"Rotate at midnight"}]},{"title":"Show it","seen":true,"agent":"bridge-engineer","paths":["apps/desktop"],"tasks":[{"title":"Draw the rotation"}]}]}"#;
    through_the_door(&app, "record_plan", two).await;
    through_the_door(&app, "record_plan", PLAN).await;
    assert_eq!(*kept.lock().expect("groups seen"), vec![vec![false, true], vec![false]], "left out, a group's is false");
}

#[tokio::test]
async fn show_file_answers_the_path_it_opened() {
    let (app, _) = a_fleet();
    let said = through_the_door(&app, "show_file", FILE).await;
    assert!(said.len() < MOST_A_RECEIPT_MAY_WEIGH, "{} bytes: {said}", said.len());
    assert_eq!(said, r#"{"session_id":"session-1","path":"/work/armada/notes/plan.md"}"#);
}

#[tokio::test]
async fn ask_in_window_answers_the_id_of_the_question() {
    let (app, _) = a_fleet();
    let said = through_the_door(&app, "ask_in_window", ASK).await;
    assert!(said.len() < MOST_A_RECEIPT_MAY_WEIGH, "{} bytes: {said}", said.len());
    assert_eq!(said, r#"{"session_id":"session-1","asked":"window_ask:7"}"#);
}

#[tokio::test]
async fn propose_draft_answers_the_id_of_the_draft() {
    let (app, _) = a_fleet();
    let said = through_the_door(&app, "propose_draft", DRAFT).await;
    assert!(said.len() < MOST_A_RECEIPT_MAY_WEIGH, "{} bytes: {said}", said.len());
    assert_eq!(said, r#"{"session_id":"session-1","draft":"draft:9"}"#);
}

#[tokio::test]
async fn handoff_brief_answers_the_id_of_the_card_it_raised() {
    let mut row = long_lived();
    row.waiting_for.push(waiting("handoff:11", "Carry on in a new Job?", WaitingSource::Handoff, None));
    let daemon = FakeDaemon::new(Broadcaster::new());
    *daemon.session_row.lock().expect("session row") = Some(row);
    let app = router(Served::by(daemon, run_id(), Broadcaster::new()));
    let said = through_the_door(&app, "handoff_brief", BRIEF).await;
    assert!(said.len() < MOST_A_RECEIPT_MAY_WEIGH, "{} bytes: {said}", said.len());
    assert_eq!(said, r#"{"session_id":"session-1","handoff":"handoff:11"}"#);
}

#[tokio::test]
async fn withdraw_draft_answers_the_draft_it_took_back() {
    let (app, _) = a_fleet();
    let said = through_the_door(&app, "withdraw_draft", WITHDRAW_DRAFT).await;
    assert!(said.len() < MOST_A_RECEIPT_MAY_WEIGH, "{} bytes: {said}", said.len());
    assert_eq!(said, r#"{"session_id":"session-1","withdrawn":"draft:9"}"#);
}

#[tokio::test]
async fn withdraw_quiz_answers_the_round_it_took_back() {
    let (app, _) = a_fleet();
    let said = through_the_door(&app, "withdraw_quiz", WITHDRAW_QUIZ).await;
    assert!(said.len() < MOST_A_RECEIPT_MAY_WEIGH, "{} bytes: {said}", said.len());
    assert_eq!(said, r#"{"session_id":"session-1","withdrawn":"01abc"}"#);
}

#[tokio::test]
async fn all_done_answers_that_it_is_done() {
    let (app, _) = a_fleet();
    let said = through_the_door(&app, "all_done", "{}").await;
    assert!(said.len() < MOST_A_RECEIPT_MAY_WEIGH, "{} bytes: {said}", said.len());
    assert_eq!(
        said,
        r#"{"session_id":"session-1","done":true,"done_since":"2026-10-13T09:00:00.000Z"}"#
    );
}

/// The retro's question rides the claim's answer, so no turn of its own asks it.
#[tokio::test]
async fn all_done_asks_what_got_in_its_way_when_the_claims_retro_is_still_to_be_written() {
    let claim = ipc::DoneClaim {
        goal: "Rotate the keys".to_string(),
        open: Vec::new(),
        retro: Some(ipc::ClaimRetro::Pending),
        retro_why: None,
    };
    let item = WaitingItem { done: Some(claim), ..waiting("done", "Was the goal met?", WaitingSource::Done, None) };
    let daemon = FakeDaemon::new(Broadcaster::new());
    *daemon.session_row.lock().expect("session row") = Some(SessionRecord { waiting_for: vec![item], ..long_lived() });
    let app = router(Served::by(daemon, run_id(), Broadcaster::new()));
    let said = through_the_door(&app, "all_done", "{}").await;
    assert!(said.len() < MOST_A_RECEIPT_MAY_WEIGH, "{} bytes: {said}", said.len());
    assert_eq!(
        said,
        r#"{"session_id":"session-1","done":true,"done_since":"2026-10-13T09:00:00.000Z","retro_asks":"What got in your way in this job? Say it in your reply, one line per thing, or 'nothing'."}"#
    );
}

#[tokio::test]
async fn all_done_says_which_gate_held_it() {
    let mut plan = pending_plan();
    plan.groups[0].gate = ipc::PlanGate::Merged;
    plan.held = Some(ipc::GateHeld { group: "g1".to_string(), since: at() });
    let daemon = FakeDaemon::new(Broadcaster::new());
    *daemon.session_row.lock().expect("session row") = Some(SessionRecord { plan: Some(plan), done_since: None, ..long_lived() });
    let app = router(Served::by(daemon, run_id(), Broadcaster::new()));
    let said = through_the_door(&app, "all_done", "{}").await;
    assert!(said.len() < MOST_A_RECEIPT_MAY_WEIGH, "{} bytes: {said}", said.len());
    assert_eq!(
        said,
        r#"{"session_id":"session-1","done":false,"held":"on the gate of \"Rotate\" (merged). Fleet finishes the Job when it closes."}"#
    );
}

/// Bridge, the mod's hook and anything else that is not the door read the row whole.
#[tokio::test]
async fn off_the_door_each_act_answers_the_whole_row_as_it_did() {
    let (app, row) = a_fleet();
    let whole = ipc::encode(&row).expect("a row encodes");
    for (path, body) in [
        ("/sessions/window", SHOW),
        ("/sessions/withdraw_window", WITHDRAW),
        ("/sessions/withdraw_sketch", WITHDRAW_SKETCH),
        ("/sessions/withdraw_document", WITHDRAW_DOCUMENT),
        ("/sessions/window/ask", ASK),
        ("/sessions/draft", DRAFT),
        ("/sessions/withdraw_draft", WITHDRAW_DRAFT),
        ("/sessions/withdraw_quiz", WITHDRAW_QUIZ),
        ("/sessions/handoff_brief", BRIEF),
        ("/sessions/waiting", WAIT),
        ("/sessions/done", "{}"),
    ] {
        assert_eq!(on_the_route(&app, path, body).await, whole, "{path}");
    }
}

const STEPS: &str = r#"{"session_id":"session-1","change":{"kind":"add","label":"Dispatch","after":"plan"}}"#;
const WORKFLOW: &str = r#"{"session_id":"session-1","workflow":"bug"}"#;

#[tokio::test]
async fn change_session_steps_answers_the_ids_and_a_line_for_each_change_and_never_the_text_of_a_piece() {
    let (app, _) = a_fleet();
    let said = through_the_door(&app, "change_session_steps", STEPS).await;
    assert!(said.len() < MOST_A_RECEIPT_MAY_WEIGH, "{} bytes: {said}", said.len());
    assert_eq!(
        said,
        r#"{"session_id":"session-1","workflow":"bug","own":true,"steps":["plan","dispatch","handoff"],"lifecycles":[],"rules":["deploy_watch"],"changes":["Added after plan by the Job"]}"#
    );
}

#[tokio::test]
async fn set_session_workflow_answers_the_workflow_through_the_door_and_the_row_off_it() {
    let row = SessionRecord { workflow: Some("bug".into()), workflow_step: Some(1), skipped_steps: vec![2], ..long_lived() };
    let daemon = FakeDaemon::new(Broadcaster::new());
    *daemon.session_row.lock().expect("session row") = Some(row.clone());
    let app = router(Served::by(daemon, run_id(), Broadcaster::new()));
    let said = through_the_door(&app, "set_session_workflow", WORKFLOW).await;
    assert!(said.len() < MOST_A_RECEIPT_MAY_WEIGH, "{} bytes: {said}", said.len());
    assert_eq!(said, r#"{"session_id":"session-1","workflow":"bug","workflow_step":1,"skipped_steps":[2]}"#);
    assert_eq!(on_the_route(&app, "/sessions/workflow", WORKFLOW).await, ipc::encode(&row).expect("a row encodes"));
}

/// A body missing two fields is refused once, naming the whole body, rather than once a field.
#[tokio::test]
async fn a_body_the_door_refuses_names_its_whole_shape() {
    let (app, _) = a_fleet();
    let said = through_the_door(&app, "waiting_for", r#"{"items":[{"id":"merge","act":"run"}]}"#).await;
    assert!(said.contains("missing field `text`") || said.contains("invalid type"), "{said}");
    assert!(
        said.contains(
            "The body is {items: [{id: string, text: string, act?: {kind: walk|answer|approve_pr|run|message|queue_stuck|component, target: string, on?: string}"
        ),
        "{said}"
    );
}
