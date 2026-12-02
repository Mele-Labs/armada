//! **A walk is a tab beside the thread, and the Job may ask while it is open.** A question is put to
//! the person as it is at any other time. `docs/concepts/session.md`, *Showing a window*.

use std::sync::Arc;
use std::time::Duration;

use api::{HostedSessions, Next, Sessions};
use ipc::{
    Event, SessionFact, SessionId, SessionReport, SessionRow, SessionVoice, ShowWindow, WindowClosed,
    WindowFailed, WindowTake,
};

use fleet_support::session_host::{rig_placing, Rig};

const QUESTION: &str = r#"{"tool_name":"AskUserQuestion","tool_use_id":"t1","input":{"questions":[
  {"question":"Which clock?","header":"Clock","multiSelect":false,
   "options":[{"label":"Fake","description":""},{"label":"Frozen","description":""}]}]}}"#;

const ONE: &str = "http://localhost:5173/one";
const TWO: &str = "http://localhost:5173/two";

async fn show(rig: &Rig, id: &SessionId, url: &str) {
    rig.fleet
        .show_window(None, ShowWindow { url: url.into(), title: None, session_id: Some(id.clone()), variations: Vec::new(), ..Default::default() })
        .await
        .expect("shown");
}

async fn closed(rig: &Rig, id: &SessionId, url: &str) {
    rig.fleet
        .window_closed(WindowClosed { session_id: id.clone(), url: url.into() })
        .await
        .expect("told");
}

async fn walking(rig: &Rig, id: &SessionId) -> Option<String> {
    rig.fleet.walk_open(id.as_str()).await
}

#[tokio::test]
async fn a_question_while_a_walk_is_open_is_put_to_the_person_and_notes_still_reach_the_agent() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    show(&rig, &id, ONE).await;

    let (fleet, session) = (Arc::clone(&rig.fleet), id.as_str().to_string());
    let asking = ipc::decode("an ask", QUESTION.as_bytes()).unwrap();
    let held = tokio::spawn(async move { fleet.session_permission(&session, asking).await });
    let card = std::sync::Mutex::new(None);
    fleet_support::session_host::eventually(|| async {
        let asked = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session.hosted.and_then(|hosted| hosted.asked);
        let up = asked.is_some();
        *card.lock().unwrap() = asked;
        up
    })
    .await;
    assert!(!held.is_finished(), "the question is held for his answer, not refused");
    let card = card.into_inner().unwrap().expect("a card is up");
    assert_eq!(card.questions[0].question, "Which clock?");
    let labels: Vec<&str> = card.questions[0].options.iter().map(|one| one.label.as_str()).collect();
    assert_eq!(labels, ["Fake", "Frozen"]);
    let now = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap();
    assert!(
        !now.rows.iter().any(|row| matches!(row, SessionRow::Ask { state: ipc::SessionAskState::Kept, .. })),
        "nothing is kept aside: {:?}",
        now.rows
    );
    assert_eq!(walking(&rig, &id).await.as_deref(), Some(ONE), "the walk stays open while he is asked");

    rig.send(&id, "The header is off\nOn header, top, at http://localhost:5173/one").await;
    assert_eq!(walking(&rig, &id).await.as_deref(), Some(ONE), "a note is not the walk's end");
    held.abort();
}

#[tokio::test]
async fn a_walk_is_open_until_it_is_approved_its_window_is_closed_or_a_newer_one_replaces_it() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    assert_eq!(walking(&rig, &id).await, None, "nothing shown, nothing open");

    show(&rig, &id, ONE).await;
    assert_eq!(walking(&rig, &id).await.as_deref(), Some(ONE));
    closed(&rig, &id, ONE).await;
    assert_eq!(walking(&rig, &id).await, None, "the person closed it");

    show(&rig, &id, ONE).await;
    assert_eq!(walking(&rig, &id).await.as_deref(), Some(ONE), "shown again, open again");
    show(&rig, &id, TWO).await;
    // Bridge closes the window it replaces, and says so after the newer one is shown.
    closed(&rig, &id, ONE).await;
    assert_eq!(walking(&rig, &id).await.as_deref(), Some(TWO), "the newer window stands");

    rig.send(&id, &format!("Approved: {TWO}")).await;
    assert_eq!(walking(&rig, &id).await, None, "approved");

    let rows = rig.rows(&id).await;
    let ended = rows
        .iter()
        .filter(|row| matches!(row, SessionRow::Window { ended_at: Some(_), .. }))
        .count();
    assert_eq!(ended, 3, "each walk that ended says so on its row: {rows:?}");
}

fn takes() -> Vec<WindowTake> {
    [("Every state", ONE), ("Needs you first", TWO)]
        .map(|(name, url)| WindowTake { name: name.into(), url: url.into() })
        .into()
}

#[tokio::test]
async fn takes_reach_the_row_bridge_opens_and_the_ledger_a_reopen_reads_and_a_take_that_is_no_page_shows_nothing() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let mut watching = rig.fleet.events().subscribe();
    let shown = ShowWindow { url: ONE.into(), title: None, session_id: Some(id.clone()), variations: takes(), ..Default::default() };
    let record = rig.fleet.show_window(None, shown).await.expect("shown");

    let kept = record
        .attachments
        .iter()
        .find(|one| one.detail.get("form").map(String::as_str) == Some("window"))
        .expect("the window is on the ledger");
    let on_ledger = kept.detail.get("variations").expect("and its takes with it");
    assert!(on_ledger.contains("Needs you first") && on_ledger.contains(TWO), "{on_ledger}");

    let arrived = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match watching.next().await {
                Some(Next::Send(delivered)) => {
                    if let Event::SessionRow(ipc::SessionRowChanged { row: SessionRow::Window { variations, .. }, .. }) = delivered.event {
                        return variations;
                    }
                }
                other => panic!("the stream ended or dropped: {other:?}"),
            }
        }
    })
    .await
    .expect("the window row arrives");
    assert_eq!(arrived, takes(), "Bridge opens the window on the row, with the takes it carries");

    let refused = |url: &str, variations: Vec<WindowTake>| ShowWindow {
        url: url.into(),
        title: None,
        session_id: Some(id.clone()),
        variations,
        ..Default::default()
    };
    let bad = |name: &str, url: &str| WindowTake { name: name.into(), url: url.into() };
    for (url, variations) in [
        (ONE, vec![bad("A", ONE), bad("B", "file:///etc/passwd")]),
        (ONE, vec![bad("A", ONE), bad("B", "javascript:alert(1)")]),
        (ONE, vec![bad("A", ONE), bad("  ", TWO)]),
        (TWO, vec![bad("A", ONE), bad("B", TWO)]),
    ] {
        assert!(rig.fleet.show_window(None, refused(url, variations.clone())).await.is_err(), "{variations:?}");
    }
    let windows = rig.rows(&id).await.into_iter().filter(|row| matches!(row, SessionRow::Window { .. })).count();
    assert_eq!(windows, 1, "a refused call writes no row");
}

const BRIEF: &str = "The header moved under the title. Look at it at 320 px.";

async fn shown_with_brief(rig: &Rig, id: &SessionId, brief: Option<&str>) -> Result<ipc::SessionRecord, api::Refusal> {
    let shown = ShowWindow {
        url: ONE.into(),
        title: None,
        session_id: Some(id.clone()),
        variations: Vec::new(),
        brief: brief.map(str::to_string),
        ..Default::default()
    };
    rig.fleet.show_window(None, shown).await
}

fn window_brief(rows: Vec<SessionRow>) -> Option<Option<String>> {
    rows.into_iter().rev().find_map(|row| match row {
        SessionRow::Window { brief, .. } => Some(brief),
        _ => None,
    })
}

#[tokio::test]
async fn a_brief_reaches_the_row_and_the_ledger_stays_when_the_walk_ends_and_a_blank_one_is_none() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let record = shown_with_brief(&rig, &id, Some(&format!("  {BRIEF}  "))).await.expect("shown");

    let kept = record
        .attachments
        .iter()
        .find(|one| one.detail.get("form").map(String::as_str) == Some("window"))
        .expect("the window is on the ledger");
    assert_eq!(kept.detail.get("brief").map(String::as_str), Some(BRIEF), "Bridge reads it where it reads the title");
    assert_eq!(window_brief(rig.rows(&id).await), Some(Some(BRIEF.to_string())), "and on the row, trimmed");

    closed(&rig, &id, ONE).await;
    assert_eq!(window_brief(rig.rows(&id).await), Some(Some(BRIEF.to_string())), "an ended walk keeps it");

    let record = shown_with_brief(&rig, &id, Some("   ")).await.expect("shown again");
    let kept = record
        .attachments
        .iter()
        .find(|one| one.detail.get("form").map(String::as_str) == Some("window"))
        .expect("the window is on the ledger");
    assert_eq!(kept.detail.get("brief"), None, "a blank brief is none, and none replaces the last");
    assert_eq!(window_brief(rig.rows(&id).await), Some(None));
}

#[tokio::test]
async fn a_brief_over_four_hundred_characters_is_refused_and_writes_nothing() {
    let rig = rig_placing(None);
    let id = rig.start().await;

    assert!(shown_with_brief(&rig, &id, Some(&"x".repeat(401))).await.is_err(), "401 characters");
    let windows = rig.rows(&id).await.into_iter().filter(|row| matches!(row, SessionRow::Window { .. })).count();
    assert_eq!(windows, 0, "a refused call writes no row");
    let kept = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session.attachments;
    assert!(!kept.iter().any(|one| one.detail.get("form").map(String::as_str) == Some("window")), "nor an artifact");

    shown_with_brief(&rig, &id, Some(&"é".repeat(400))).await.expect("400 characters, counted as characters and not bytes");
}

#[tokio::test]
async fn approving_any_take_ends_the_walk_and_a_sentence_that_only_begins_with_the_word_does_not() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let shown = ShowWindow { url: ONE.into(), title: None, session_id: Some(id.clone()), variations: takes(), ..Default::default() };
    rig.fleet.show_window(None, shown).await.expect("shown");

    let waiting = || async { Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session.waiting_for.len() };
    assert_eq!(waiting().await, 1, "the walk waits on him");
    rig.send(&id, &format!("Approved the second one: {TWO}")).await;
    assert_eq!(walking(&rig, &id).await.as_deref(), Some(ONE), "his own words are not an Approve");
    rig.send(&id, &format!("Approved B, Needs you first: {TWO}")).await;
    assert_eq!(walking(&rig, &id).await, None, "the take on screen was approved");
    assert_eq!(waiting().await, 0, "and the walk no longer waits on him");
}

#[tokio::test]
async fn a_question_may_be_about_a_take_on_another_origin_than_the_first() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let other = "http://localhost:6006/two";
    let takes = vec![
        WindowTake { name: "A".into(), url: ONE.into() },
        WindowTake { name: "B".into(), url: other.into() },
    ];
    let shown = ShowWindow { url: ONE.into(), title: None, session_id: Some(id.clone()), variations: takes, ..Default::default() };
    rig.fleet.show_window(None, shown).await.expect("shown");
    let ask = |url: &str| ipc::AskInWindow {
        question: "Beside or under?".into(),
        options: Vec::new(),
        url: url.into(),
        selector: "main > h1".into(),
        text: None,
        session_id: Some(id.clone()),
    };
    rig.fleet.ask_in_window(None, ask(other)).await.expect("on a take's origin");
    assert!(rig.fleet.ask_in_window(None, ask("http://localhost:7000/")).await.is_err(), "on no take's origin");
    let window = rig.rows(&id).await.into_iter().find_map(|row| match row {
        SessionRow::WindowAsk { window, .. } => Some(window),
        _ => None,
    });
    assert_eq!(window.as_deref(), Some(ONE), "the window it is asked in is the one the Session showed");
}

#[tokio::test]
async fn a_window_is_working_from_the_sessions_own_write_or_a_note_and_ready_when_it_shows_again_or_its_turn_ends() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let working = || async {
        let kept = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session.attachments;
        let window = kept.iter().find(|one| one.detail.get("form").map(String::as_str) == Some("window")).expect("shown");
        window.detail.get("working").map(String::as_str) == Some("true")
    };
    let told = |fact| async {
        let report = SessionReport { harness: adapters::HOSTED_HARNESS.into(), session_id: id.clone(), fact };
        rig.fleet.report_session(report).await.expect("kept");
    };
    show(&rig, &id, ONE).await;
    assert!(!working().await, "showing a page says it is ready");

    told(SessionFact::Wrote).await;
    assert!(working().await, "the session wrote a file: it is changing the page");
    told(SessionFact::TurnCompleted { said: None }).await;
    assert!(!working().await, "its turn ended");

    told(SessionFact::Wrote).await;
    show(&rig, &id, ONE).await;
    assert!(!working().await, "it showed the page again mid-turn");

    rig.send(&id, "Too slow\nOn header, top, at http://localhost:5173/one").await;
    assert!(working().await, "a note taken in the window: it will change the page");
    rig.send(&id, "Looks fine").await;
    assert!(working().await, "a message that is no note changes nothing");
}

/// The session hands a note to a subagent and ends its turn: the page is still changing, so the
/// window stays working until a turn ends with none standing. A server left running holds nothing.
#[tokio::test]
async fn a_window_stays_working_through_a_turn_that_ends_with_a_subagent_standing() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let working = || async {
        let kept = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session.attachments;
        let window = kept.iter().find(|one| one.detail.get("form").map(String::as_str) == Some("window")).expect("shown");
        window.detail.get("working").map(String::as_str) == Some("true")
    };
    let told = |fact| async {
        let report = SessionReport { harness: adapters::HOSTED_HARNESS.into(), session_id: id.clone(), fact };
        rig.fleet.report_session(report).await.expect("kept");
    };
    let attached = |kind: &str, target: &str| SessionFact::Attached {
        attachment: ipc::AttachmentReport { kind: kind.into(), target: target.into(), detail: Default::default() },
    };
    let settled = |kind: &str, target: &str| SessionFact::Settled {
        attachment: ipc::AttachmentNamed { kind: kind.into(), target: target.into() },
        state: ipc::AttachmentState::Spent,
    };
    show(&rig, &id, ONE).await;

    rig.send(&id, "Too slow\nOn header, top, at http://localhost:5173/one").await;
    told(attached("subagent", "a1")).await;
    told(SessionFact::TurnCompleted { said: None }).await;
    assert!(working().await, "its turn ended, but the subagent is still changing the page");

    told(settled("subagent", "a1")).await;
    assert!(working().await, "the subagent stopping alone does not say the page is done");
    told(SessionFact::TurnCompleted { said: None }).await;
    assert!(!working().await, "the turn that took its report ended with none standing");

    rig.send(&id, "Still off\nOn header, top, at http://localhost:5173/one").await;
    told(attached("server", "5173")).await;
    told(SessionFact::TurnCompleted { said: None }).await;
    assert!(!working().await, "a dev server left running is no work on the page");

    rig.send(&id, "Again\nOn header, top, at http://localhost:5173/one").await;
    told(attached("subagent", "a2")).await;
    show(&rig, &id, ONE).await;
    assert!(!working().await, "showing the page again says it is ready, subagent or not");
}

#[tokio::test]
async fn a_window_that_could_not_show_its_page_tells_the_session_in_fleets_voice_and_the_walk_stays() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    show(&rig, &id, ONE).await;

    let failed = WindowFailed { session_id: id.clone(), url: ONE.into(), why: "ERR_CONNECTION_REFUSED".into() };
    let told = Arc::clone(&rig.fleet).window_failed(failed).await.expect("told");
    assert!(told.told);
    let rows = rig.rows(&id).await;
    let said = rows.iter().find_map(|row| match row {
        SessionRow::Message { from: SessionVoice::Session { title, .. }, text, .. } if title == "Fleet" => Some(text.clone()),
        _ => None,
    });
    let said = said.expect("Fleet said it, not the person");
    assert!(said.contains(ONE) && said.contains("ERR_CONNECTION_REFUSED"), "{said}");
    assert!(said.contains("show_window"), "{said}");
    assert_eq!(walking(&rig, &id).await.as_deref(), Some(ONE), "the window is still on his screen");

    let unknown = WindowFailed { session_id: SessionId::carried("nobody"), url: ONE.into(), why: "HTTP 500".into() };
    assert!(Arc::clone(&rig.fleet).window_failed(unknown).await.is_err());
}
