//! The claim, written before the code: **a Session's agent starts or forks a Session, and it waits
//! for the owner.** The new Session is listed at once with no process, held on its start card; the
//! agent's first message is the card's, off the thread, and reads as a waiting item of its own; Start
//! sends it, his edit of it where he made one, and settles the item; and the caller is placed by its
//! connection, never named. `docs/concepts/session.md`, *A Session an agent
//! started*. The stand-in process is `session_host`'s.

use std::sync::Arc;
use std::time::Duration;

use api::{HostedSessions, Refusal, Sessions};
use ipc::{
    CloseSession, ForkThisSession, HandToSession, LinkedEvent,
    RenameSession, SessionFact, SessionHeld, SessionRecord, SessionRow, SessionState,
    SessionVoice, SetWaitingFor, StartAnotherSession, WaitingActKind, WaitingInput, WaitingSource,
};
use testkit::FakeJudge;

use fleet_support::peer::Placing;
use fleet_support::session_host::eventually;
#[allow(unused_imports)]
use fleet_support::agent_starts::*;


#[tokio::test]
async fn a_started_session_is_listed_at_once_holding_the_message_and_starts_no_process() {
    let rig = rig(None);
    let agent = rig.an_agent().await;
    let processes = rig.stand_in.starts().len();

    let held = Arc::clone(&rig.fleet).start_another_session(caller(), begins(&rig, "Check the reader", FIRST)).await.expect("held");
    assert_eq!((held.title.as_str(), held.fork), ("Check the reader", false));

    let listed = rig.listed().await;
    let record = listed.iter().find(|one| one.id == held.session_id).expect("it is listed at once");
    assert_eq!(record.title.as_deref(), Some("Check the reader"));
    assert_eq!(record.state, SessionState::Live);
    assert!(!record.hosted.as_ref().expect("Bridge hosts it").running, "no process");
    assert_eq!(rig.stand_in.starts().len(), processes, "nothing was started");
    assert!(rig.rows(&held.session_id).await.is_empty(), "no turn, no row");

    assert_eq!(rig.card_message(&held.session_id).await.as_deref(), Some(FIRST), "held on its card with the message");
    assert!(kind(record, "unsent").is_none(), "no attachment stands for it");

    let [item] = &record.waiting_for[..] else { panic!("one item waits: {:?}", record.waiting_for) };
    assert_eq!(item.id, format!("unsent:{}", held.session_id.as_str()));
    assert_eq!((item.text.as_str(), item.source), ("First message", WaitingSource::FirstMessage));
    let act = item.act.as_ref().expect("an act of its own");
    assert_eq!((act.kind, act.target.as_str()), (WaitingActKind::Message, held.session_id.as_str()));
    assert!(item.options.is_empty(), "no reply is drawn for it");

    assert_eq!(kind(record, "started_by").expect("it names its starter").target, agent.as_str());
}

#[tokio::test]
async fn the_callers_thread_and_ledger_name_the_session_it_started() {
    let rig = rig(None);
    let agent = rig.an_agent().await;
    let held = Arc::clone(&rig.fleet).start_another_session(caller(), begins(&rig, "Check the reader", FIRST)).await.expect("held");

    let rows = rig.rows(&agent).await;
    let started = rows
        .iter()
        .find_map(|row| match row {
            SessionRow::Started { session, fork, .. } => Some((session.clone(), *fork)),
            _ => None,
        })
        .expect("the thread says it");
    assert_eq!((started.0.id, started.0.title.as_str(), started.1), (held.session_id.clone(), "Check the reader", false));

    let record = rig.record(&agent).await;
    assert_eq!(kind(&record, "started_to").expect("the caller names it").target, held.session_id.as_str());
    assert_eq!(kind(&record, "started_to").unwrap().state, ipc::AttachmentState::Spent, "a fact that stays");
}

/// Approved 30 Nov 2026: a Job started to land last says so on its `started_by` row, where the claims pass reads it.
#[tokio::test]
async fn a_job_started_to_yield_carries_it_on_its_started_by_row_and_one_that_does_not_carries_none() {
    let rig = rig(None);
    let agent = rig.an_agent().await;
    let yields = StartAnotherSession { yields: true, ..begins(&rig, "Sweep the names", FIRST) };
    let sweep = Arc::clone(&rig.fleet).start_another_session(caller(), yields).await.expect("held");
    let plain = Arc::clone(&rig.fleet).start_another_session(caller(), begins(&rig, "Check the reader", FIRST)).await.expect("held");

    let detail = |record: &SessionRecord| kind(record, "started_by").expect("it names its starter").detail.get("yields").cloned();
    assert_eq!(detail(&rig.record(&sweep.session_id).await).as_deref(), Some("true"));
    assert_eq!(detail(&rig.record(&plain.session_id).await), None);
    assert!(kind(&rig.record(&agent).await, "started_to").is_some_and(|to| !to.detail.contains_key("yields")), "the starter does not yield");
}

#[tokio::test]
async fn start_sends_his_edit_of_it_starts_the_first_turn_and_settles_the_item() {
    let rig = rig(None);
    rig.an_agent().await;
    let held = Arc::clone(&rig.fleet).start_another_session(caller(), begins(&rig, "Check the reader", FIRST)).await.expect("held");
    let before = rig.stand_in.starts().len();

    // He may edit it first: what he sends is the box, not what the agent wrote.
    rig.begin(&held.session_id, Some("Read crates/reader and say why it drops blank lines.")).await;

    // The brief was read first, so the turn starts when the reading ends.
    eventually(|| async { rig.stand_in.starts().len() == before + 1 }).await;
    let record = rig.record(&held.session_id).await;
    assert!(record.hosted.as_ref().and_then(|hosted| hosted.start.as_ref()).is_none(), "begun");
    assert!(record.waiting_for.is_empty(), "nothing waits: {:?}", record.waiting_for);
    let sent: Vec<String> = rig
        .rows(&held.session_id)
        .await
        .into_iter()
        .filter_map(|row| match row {
            SessionRow::Message { from: SessionVoice::You, text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(sent, ["Read crates/reader and say why it drops blank lines."]);
}

#[tokio::test]
async fn ending_it_unsent_discards_the_message_and_the_item() {
    let rig = rig(None);
    rig.an_agent().await;
    let held = Arc::clone(&rig.fleet).start_another_session(caller(), begins(&rig, "Check the reader", FIRST)).await.expect("held");
    let ended = Arc::clone(&rig.fleet)
        .close_session(CloseSession { session_id: held.session_id.clone() })
        .await
        .expect("closed");
    assert!(ended.waiting_for.is_empty());
    assert!(kind(&ended, "unsent").is_none());
    assert!(rig.stand_in.starts().len() == 1, "and it never ran");
}

#[tokio::test]
async fn a_fork_at_a_message_of_the_callers_own_live_session_waits_the_same_way() {
    let rig = rig(None);
    let (agent, rows) = rig.an_agent_that_has_spoken().await;
    let before = rig.stand_in.starts().len();

    let held = rig
        .fleet
        .fork_this_session(
            caller(),
            ForkThisSession { title: "The other way".into(), message: "Do it with a map.".into(), at: Some(rows[0].clone()) },
        )
        .await
        .expect("a live session forks itself at a message");
    assert!(held.fork);
    assert_eq!(rig.stand_in.starts().len(), before, "no process yet");

    let record = rig.record(&held.session_id).await;
    let from = kind(&record, "forked_from").expect("the fork links back");
    assert_eq!(from.target, agent.as_str());
    assert_eq!(from.detail.get("at").map(String::as_str), Some(rows[0].as_str()));
    assert!(kind(&record, "started_by").is_none(), "a fork's link is the fork's own");
    assert_eq!(rig.card_message(&held.session_id).await.as_deref(), Some("Do it with a map."), "held on its card");
    assert_eq!(record.waiting_for[0].source, WaitingSource::FirstMessage);
    assert!(kind(&rig.record(&agent).await, "forked_to").is_some());
    assert!(
        rig.rows(&agent).await.iter().any(|row| matches!(row, SessionRow::Started { fork: true, .. })),
        "the callout in the caller's thread"
    );

    rig.begin(&held.session_id, None).await;
    eventually(|| async { rig.stand_in.starts().len() == before + 1 }).await;
    let starts = rig.stand_in.starts();
    assert_eq!(starts[before].forking.as_deref(), Some(agent.as_str()));
    assert_eq!(starts[before].fork_cut.as_deref(), Some("a1"), "the copy ends at that line");
}

#[tokio::test]
async fn a_fork_with_no_message_ends_at_the_callers_latest_of_its_own() {
    let rig = rig(None);
    let (agent, rows) = rig.an_agent_that_has_spoken().await;
    let before = rig.stand_in.starts().len();
    let held = rig
        .fleet
        .fork_this_session(caller(), ForkThisSession { title: "Again".into(), message: "Go.".into(), at: None })
        .await
        .expect("forks");
    let from = kind(&rig.record(&held.session_id).await, "forked_from").cloned().expect("link");
    assert_eq!(from.detail.get("at").map(String::as_str), Some(rows[1].as_str()));
    rig.begin(&held.session_id, None).await;
    eventually(|| async { rig.stand_in.starts().len() == before + 1 }).await;
    assert_eq!(rig.stand_in.starts()[before].fork_cut.as_deref(), Some("a2"));
    assert_eq!(rig.stand_in.starts()[before].forking.as_deref(), Some(agent.as_str()));
}

#[tokio::test]
async fn a_message_the_conversation_does_not_hold_is_refused_and_nothing_is_written() {
    let rig = rig(None);
    let (agent, _) = rig.an_agent_that_has_spoken().await;
    let listed = rig.listed().await.len();
    let refused = code(
        rig.fleet
            .fork_this_session(caller(), ForkThisSession { title: "t".into(), message: "m".into(), at: Some("nowhere".into()) })
            .await,
    );
    assert!(refused.contains("fleet.fork_point_unwritten"), "{refused}");
    assert_eq!(rig.listed().await.len(), listed, "no session was left behind");
    assert!(kind(&rig.record(&agent).await, "forked_to").is_none());
}

#[tokio::test]
async fn a_call_that_places_no_hosted_session_is_refused_and_nothing_is_made() {
    // Nobody holds the connection: the call comes from no Session's process.
    let rig = rig(Some(Placing::nothing()));
    rig.an_agent().await;
    let listed = rig.listed().await.len();

    let refused = code(Arc::clone(&rig.fleet).start_another_session(caller(), begins(&rig, "Check the reader", FIRST)).await);
    assert!(refused.contains("fleet.agent_start_unplaced"), "{refused}");
    let refused = code(
        rig.fleet
            .fork_this_session(caller(), ForkThisSession { title: "t".into(), message: "m".into(), at: None })
            .await,
    );
    assert!(refused.contains("fleet.agent_start_unplaced"), "{refused}");
    // And a call with no connection at all, which is what a person's request is.
    let refused = code(Arc::clone(&rig.fleet).start_another_session(None, begins(&rig, "Check the reader", FIRST)).await);
    assert!(refused.contains("fleet.agent_start_unplaced"), "{refused}");
    assert_eq!(rig.listed().await.len(), listed);
}

#[tokio::test]
async fn a_blank_title_or_message_is_refused() {
    let rig = rig(None);
    rig.an_agent().await;
    for (title, message) in [("  ", FIRST), ("Check", "  ")] {
        let refused = code(Arc::clone(&rig.fleet).start_another_session(caller(), begins(&rig, title, message)).await);
        assert!(refused.contains("fleet.agent_start_empty"), "{refused}");
    }
}

#[tokio::test]
async fn a_batch_starts_each_job_linked_under_the_caller_in_order_and_a_bad_one_fails_alone() {
    let rig = rig(None);
    let agent = rig.an_agent().await;
    let titles = ["Reader", "Writer", "Store"];
    let starts = titles.iter().map(|title| begins(&rig, title, FIRST)).collect();
    let held: Vec<SessionHeld> = Arc::clone(&rig.fleet)
        .start_other_sessions(caller(), starts)
        .await
        .into_iter()
        .map(|answered| answered.expect("held"))
        .collect();
    assert_eq!(held.iter().map(|one| one.title.as_str()).collect::<Vec<_>>(), titles, "in the order given");

    let record = rig.record(&agent).await;
    let started_to: Vec<&str> =
        record.attachments.iter().filter(|one| one.kind == "started_to").map(|one| one.target.as_str()).collect();
    for one in &held {
        assert!(started_to.contains(&one.session_id.as_str()), "the caller names {:?}", one.session_id);
        let child = rig.record(&one.session_id).await;
        assert_eq!(kind(&child, "started_by").expect("it names its starter").target, agent.as_str());
        assert_eq!(rig.card_message(&one.session_id).await.as_deref(), Some(FIRST), "held on its card");
    }

    let answers = Arc::clone(&rig.fleet)
        .start_other_sessions(caller(), vec![begins(&rig, "Before", FIRST), begins(&rig, "  ", FIRST), begins(&rig, "After", FIRST)])
        .await;
    let [before, blank, after] = &answers[..] else { panic!("three answers: {answers:?}") };
    assert!(format!("{:?}", blank.as_ref().expect_err("refused")).contains("fleet.agent_start_empty"));
    for (answered, title) in [(before, "Before"), (after, "After")] {
        let started = answered.as_ref().expect("the others start");
        assert_eq!(started.title, title);
        assert!(rig.listed().await.iter().any(|one| one.id == started.session_id), "{title} is listed");
    }
}

#[tokio::test]
async fn a_grouped_start_is_the_groups_own_and_both_ledgers_keep_the_group() {
    let rig = rig(None);
    let agent = rig.a_parent_with_a_plan().await;

    let held = Arc::clone(&rig.fleet).start_another_session(caller(), handing(&rig, "g1")).await.expect("held");
    assert_eq!(held.title, "Name the migrations", "the group's title, whatever the call said");

    let child = rig.record(&held.session_id).await;
    let unsent = rig.card_message(&held.session_id).await.expect("the brief is held");
    assert!(unsent.contains("- Give each migration a name\n- Record the name with the version"), "the tasks word for word: {unsent}");
    assert!(unsent.contains("Handoff from The agent"), "the parent's handoff: {unsent}");
    assert!(unsent.trim_end().ends_with("Mind the order."), "the caller's words last: {unsent}");

    let by = kind(&child, "started_by").expect("it names its parent");
    assert_eq!((by.target.as_str(), by.detail.get("group").map(String::as_str)), (agent.as_str(), Some("g1")));
    let parent = rig.record(&agent).await;
    let to = kind(&parent, "started_to").expect("the parent names it");
    assert_eq!((to.target.as_str(), to.detail.get("group").map(String::as_str)), (held.session_id.as_str(), Some("g1")));
    assert!(rig.rows(&agent).await.iter().any(|row| matches!(row, SessionRow::Started { session, .. } if session.id == held.session_id)));
}

#[tokio::test]
async fn a_group_is_handed_once_and_must_be_in_the_plan() {
    let rig = rig(None);
    rig.a_parent_with_a_plan().await;
    Arc::clone(&rig.fleet).start_another_session(caller(), handing(&rig, "g2")).await.expect("held");

    let again = code(Arc::clone(&rig.fleet).start_another_session(caller(), handing(&rig, "g2")).await);
    assert!(again.contains("fleet.group_handed"), "{again}");
    let missing = code(Arc::clone(&rig.fleet).start_another_session(caller(), handing(&rig, "g9")).await);
    assert!(missing.contains("fleet.group_unknown"), "{missing}");
}

#[tokio::test]
async fn the_person_handing_a_group_starts_the_session_and_sends_the_brief() {
    let rig = rig(None);
    let agent = rig.a_parent_with_a_plan().await;

    let held = Arc::clone(&rig.fleet)
        .hand_to_session(HandToSession { session_id: agent.clone(), group: "g1".into() })
        .await
        .expect("handed");
    assert_eq!(held.title, "Name the migrations");

    let child = rig.record(&held.session_id).await;
    assert_eq!(kind(&child, "started_by").unwrap().detail.get("group").map(String::as_str), Some("g1"));
    assert!(child.hosted.as_ref().and_then(|hosted| hosted.start.as_ref()).is_none(), "the press is the first send: not held");
    let rows = rig.rows(&held.session_id).await;
    let sent = rows.iter().find_map(|row| match row {
        SessionRow::Message { from: SessionVoice::You, text, .. } => Some(text.clone()),
        _ => None,
    });
    assert!(sent.is_some_and(|text| text.contains("- Give each migration a name")), "the brief is the first message");
}

#[tokio::test]
async fn the_parents_agent_is_told_once_of_each_question_a_linked_session_asks_and_no_row_is_written_for_it() {
    let rig = rig(None);
    let agent = rig.a_parent_with_a_plan().await;
    let held = Arc::clone(&rig.fleet).start_another_session(caller(), handing(&rig, "g1")).await.expect("held");
    let child = held.session_id.as_str().to_string();

    let question = |id: &str, text: &str| WaitingInput { approves: false, id: id.into(), text: text.into(), act: None, options: Vec::new(), steps: Vec::new(), artifact: None, read: None, about_jobs: Vec::new(), area: None };
    let ask = |items: Vec<WaitingInput>| SetWaitingFor { items, session_id: Some(held.session_id.clone()) };
    rig.fleet.waiting_for(None, ask(vec![question("q1", "Sort by name or by version?")])).await.expect("set");
    eventually_told(&rig, "asks you first", 1).await;

    // The same item read again is not news, and a second one is.
    rig.fleet.waiting_for(None, ask(vec![question("q1", "Sort by name or by version?")])).await.expect("set again");
    rig.fleet.waiting_for(None, ask(vec![question("q1", "Sort by name or by version?"), question("q2", "Keep the old column?")])).await.expect("a second");
    eventually_told(&rig, "asks you first", 2).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(rig.told("asks you first"), 2, "once for each item");
    assert_eq!(rig.told("Sort by name or by version?"), 1);
    assert_eq!(rig.told("command_started_jobs"), 2, "it says how to answer");
    assert_eq!(rig.told("`pass_up`"), 2, "and how to hand it to him");
    assert_eq!(rig.told("Do not write to the person about it"), 2, "and that the person is not written to");

    // Ended is told after the need, and no `linked` row stands for the need.
    let attached = SessionFact::Attached { attachment: ipc::AttachmentReport { kind: "pr".into(), target: "2412".into(), detail: Default::default() } };
    rig.report(&held.session_id, attached).await;
    rig.report(&held.session_id, SessionFact::Settled { attachment: ipc::AttachmentNamed { kind: "pr".into(), target: "2412".into() }, state: ipc::AttachmentState::Spent }).await;
    Arc::clone(&rig.fleet).close_session(CloseSession { session_id: held.session_id.clone() }).await.expect("closed");

    let rows = rig.linked_rows(&agent, 2).await;
    assert!(rows.contains(&(child.clone(), LinkedEvent::Merged)) && rows.contains(&(child.clone(), LinkedEvent::Done)), "{rows:?}");
    assert_eq!(rows.len(), 2, "no row for the need: {rows:?}");
    assert_eq!((rig.told("ended"), rig.told("pull request #2412 merged")), (1, 1));
    assert_eq!(rig.told("asks you first"), 2, "an ended Job asks nothing");
}

#[tokio::test]
async fn the_parent_is_told_when_a_linked_session_ends() {
    let rig = rig(None);
    let agent = rig.a_parent_with_a_plan().await;
    let held = Arc::clone(&rig.fleet).start_another_session(caller(), handing(&rig, "g1")).await.expect("held");

    Arc::clone(&rig.fleet).close_session(CloseSession { session_id: held.session_id.clone() }).await.expect("closed");

    assert_eq!(rig.linked_rows(&agent, 1).await, [(held.session_id.as_str().to_string(), LinkedEvent::Done)]);
    assert_eq!(rig.told("ended"), 1);
}

#[tokio::test]
async fn the_parent_is_told_once_when_a_linked_sessions_pull_request_merges() {
    let rig = rig(None);
    let agent = rig.a_parent_with_a_plan().await;
    let held = Arc::clone(&rig.fleet).start_another_session(caller(), handing(&rig, "g1")).await.expect("held");
    let attached = SessionFact::Attached { attachment: ipc::AttachmentReport { kind: "pr".into(), target: "2412".into(), detail: Default::default() } };
    rig.report(&held.session_id, attached).await;
    let merged = || SessionFact::Settled { attachment: ipc::AttachmentNamed { kind: "pr".into(), target: "2412".into() }, state: ipc::AttachmentState::Spent };
    rig.report(&held.session_id, merged()).await;

    assert_eq!(rig.linked_rows(&agent, 1).await, [(held.session_id.as_str().to_string(), LinkedEvent::Merged)]);
    // The same merge seen again is not news.
    rig.report(&held.session_id, merged()).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(rig.linked_rows(&agent, 1).await.len(), 1);
    assert_eq!(rig.told("pull request #2412 merged"), 1);
}

#[tokio::test]
async fn the_parent_is_not_told_of_a_spent_pull_request_the_forge_reads_open_and_is_told_once_when_it_merges() {
    let rig = rig(None);
    let agent = rig.a_parent_with_a_plan().await;
    let held = Arc::clone(&rig.fleet).start_another_session(caller(), handing(&rig, "g1")).await.expect("held");

    // `gh pr merge 3042 --disable-auto` read as a merge: spent, while the forge still says open.
    pull_spent(&rig, &held.session_id, "open").await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(rig.told("pull request #3042 merged"), 0, "an open pull request is not merged");

    pull_spent(&rig, &held.session_id, "merged").await;
    assert_eq!(rig.linked_rows(&agent, 1).await, [(held.session_id.as_str().to_string(), LinkedEvent::Merged)]);
    pull_spent(&rig, &held.session_id, "merged").await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(rig.told("pull request #3042 merged"), 1);
}

#[tokio::test]
async fn a_merge_kept_off_a_pull_request_the_forge_reads_open_is_forgotten_so_the_real_one_is_told() {
    let rig = rig(None);
    let agent = rig.a_parent_with_a_plan().await;
    let held = Arc::clone(&rig.fleet).start_another_session(caller(), handing(&rig, "g1")).await.expect("held");
    pull_spent(&rig, &held.session_id, "open").await;
    // What a Fleet before the fix kept for that row, and a restart that follows the linked again.
    let now = rig.fleet.now();
    rig.fleet.store().lock().await.keep_linked_told(held.session_id.as_str(), "merged", "3042", &now).expect("kept");
    fleet::linked_following::keep_the_linked(Arc::clone(&rig.fleet));
    tokio::time::sleep(Duration::from_millis(200)).await;

    pull_spent(&rig, &held.session_id, "merged").await;
    assert_eq!(rig.linked_rows(&agent, 1).await, [(held.session_id.as_str().to_string(), LinkedEvent::Merged)]);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(rig.told("pull request #3042 merged"), 1, "told once, though two follow the linked");
}

#[tokio::test]
async fn a_session_an_agent_started_is_read_from_its_brief_before_the_person_sends() {
    let judge = Arc::new(FakeJudge::saying(READING).taking(Duration::from_millis(300)));
    let rig = rig_reading(&judge);
    let agent = rig.an_agent().await;
    eventually_read(&rig, &agent).await;
    let before = judge.asked().len();

    let held = Arc::clone(&rig.fleet).start_another_session(caller(), begins(&rig, "Check the reader", FIRST)).await.expect("held");
    assert!(rig.record(&held.session_id).await.proposal.is_some_and(|one| one.reading), "reading at once, unsent");
    eventually_read(&rig, &held.session_id).await;
    assert_eq!(judge.asked().len(), before + 1);
    assert!(judge.asked().last().is_some_and(|asked| asked.contains(FIRST)), "from the brief the agent gave");
    let record = rig.record(&held.session_id).await;
    assert_eq!(record.hosted.as_ref().expect("hosted").model.as_deref(), Some("another-model"));
    assert!(rig.card_message(&held.session_id).await.is_some(), "and the first message is still the person's to send");

    // Start sends it on the reading, and does not read it again.
    rig.begin(&held.session_id, None).await;
    eventually(|| async { rig.stand_in.starts().len() == 2 }).await;
    assert_eq!(judge.asked().len(), before + 1);
}

#[tokio::test]
async fn a_fork_an_agent_made_is_not_read() {
    let judge = Arc::new(FakeJudge::saying(READING));
    let rig = rig_reading(&judge);
    let (agent, _) = rig.an_agent_that_has_spoken().await;
    eventually_read(&rig, &agent).await;

    let held = Arc::clone(&rig.fleet)
        .fork_this_session(caller(), ForkThisSession { title: "Another way".into(), message: FIRST.into(), at: None })
        .await
        .expect("forked");
    rig.begin(&held.session_id, None).await;
    eventually(|| async { rig.stand_in.starts().len() == 2 }).await;
    // Its title alone is asked for (`a_fork_an_agent_titled_is_named_when_start_sends_it`), and nothing else is read.
    let record = rig.record(&held.session_id).await;
    assert!(record.proposal.is_none_or(|one| !one.reading), "a fork carries its source's conversation, and is not read");
    assert_eq!(record.hosted.expect("hosted").model, None, "its settings are not the proposer's");
}

#[tokio::test]
async fn an_agents_title_is_replaced_by_the_proposers() {
    let (rig, id) = an_agent_started(&Arc::new(FakeJudge::saying(READING))).await;
    eventually_read(&rig, &id).await;
    let record = rig.record(&id).await;
    assert_eq!(record.title.as_deref(), Some("Why the reader drops lines"));
    assert!(record.proposal.is_some_and(|one| one.picked.contains(&ipc::ProposedField::Title)), "listed as Armada's pick");
}

#[tokio::test]
async fn an_agents_title_stays_when_the_answer_gives_none() {
    let (rig, id) = an_agent_started(&Arc::new(FakeJudge::saying(UNTITLED))).await;
    eventually_read(&rig, &id).await;
    let record = rig.record(&id).await;
    assert_eq!(record.title.as_deref(), Some("Check the reader"));
    assert_eq!(record.hosted.as_ref().expect("hosted").model.as_deref(), Some("another-model"), "the rest of the answer lands");
}

#[tokio::test]
async fn a_plan_groups_title_is_replaced_by_the_proposers() {
    let judge = Arc::new(FakeJudge::saying(READING));
    let rig = rig_reading(&judge);
    rig.a_parent_with_a_plan().await;

    let held = Arc::clone(&rig.fleet).start_another_session(caller(), handing(&rig, "g1")).await.expect("held");
    assert_eq!(held.title, "Name the migrations", "the group's title is what the card says");
    eventually_read(&rig, &held.session_id).await;
    assert_eq!(rig.record(&held.session_id).await.title.as_deref(), Some("Why the reader drops lines"));
}

#[tokio::test]
async fn a_rename_before_the_answer_keeps_his_title_over_an_agents_hint() {
    let judge = Arc::new(FakeJudge::saying(READING).taking(Duration::from_millis(300)));
    let (rig, id) = an_agent_started(&judge).await;
    assert!(rig.record(&id).await.proposal.is_some_and(|one| one.reading), "the answer is still out");

    Arc::clone(&rig.fleet).rename_session(RenameSession { session_id: id.clone(), title: "Mine".into() }).await.expect("renamed");
    eventually_read(&rig, &id).await;
    let record = rig.record(&id).await;
    assert_eq!(record.title.as_deref(), Some("Mine"));
    assert!(record.proposal.is_none_or(|one| !one.picked.contains(&ipc::ProposedField::Title)));
}

#[tokio::test]
async fn the_question_carries_an_agents_title_as_a_hint() {
    let judge = Arc::new(FakeJudge::saying(READING));
    let (rig, id) = an_agent_started(&judge).await;
    eventually_read(&rig, &id).await;
    let asked = judge.asked().pop().expect("the Job was read");
    let hint = asked.find("The agent that started this Job called it: Check the reader").expect("the hint");
    assert!(hint < asked.find("Answer with nothing but the block below").expect("the format"), "ahead of the format: {asked}");
}

#[tokio::test]
async fn a_fork_an_agent_titled_is_named_when_start_sends_it() {
    let judge = Arc::new(FakeJudge::saying("workflow: none\ntitle: Same fix on a map"));
    let rig = rig_reading(&judge);
    let (agent, _) = rig.an_agent_that_has_spoken().await;
    eventually_read(&rig, &agent).await;
    let before = judge.asked().len();

    let held = Arc::clone(&rig.fleet)
        .fork_this_session(caller(), ForkThisSession { title: "Another way".into(), message: FIRST.into(), at: None })
        .await
        .expect("forked");
    assert_eq!(rig.record(&held.session_id).await.title.as_deref(), Some("Another way"));
    assert_eq!(judge.asked().len(), before, "nothing is asked before Start");

    rig.begin(&held.session_id, None).await;
    eventually(|| async { rig.record(&held.session_id).await.title.as_deref() == Some("Same fix on a map") }).await;
    // Start also wakes the starter with a `started` row, and reading its reply is a call of its own.
    let asked: Vec<String> = judge.asked().into_iter().skip(before).filter(|one| one.contains(FIRST)).collect();
    assert_eq!(asked.len(), 1, "one call, from the words Start sent: {asked:?}");
    assert!(asked[0].contains("called it: Another way"), "with the agent's title as the hint: {}", asked[0]);
}

#[tokio::test]
async fn a_session_an_agent_started_on_a_workflow_gets_no_turn_and_no_process_until_the_person_sends() {
    let rig = rig_on_the_rail();
    let agent = rig.an_agent().await;
    eventually_read(&rig, &agent).await;
    let processes = rig.stand_in.starts().len();

    let held = Arc::clone(&rig.fleet).start_another_session(caller(), begins(&rig, "Check the reader", FIRST)).await.expect("held");
    eventually_read(&rig, &held.session_id).await;
    assert_eq!(rig.record(&held.session_id).await.workflow.as_deref(), Some("rail"), "the brief put it on the workflow");
    rig.rail_has_looked().await;

    assert_eq!(rig.stand_in.starts().len(), processes, "the rail starts nothing for a Job that has not run");
    assert!(rig.rows(&held.session_id).await.is_empty(), "and tells it nothing");
    assert!(rig.card_message(&held.session_id).await.is_some(), "its first message is still the person's to send");
}

#[tokio::test]
async fn the_persons_send_of_the_draft_is_one_first_turn_with_the_message_and_no_step_words() {
    let rig = rig_on_the_rail();
    let agent = rig.an_agent().await;
    eventually_read(&rig, &agent).await;
    let held = Arc::clone(&rig.fleet).start_another_session(caller(), begins(&rig, "Check the reader", FIRST)).await.expect("held");
    eventually_read(&rig, &held.session_id).await;
    rig.rail_has_looked().await;

    rig.begin(&held.session_id, None).await;
    eventually(|| async { rig.stand_in.starts().len() == 2 && !rig.sent_to(1).is_empty() }).await;
    // The rail has nothing to add once the process has run.
    rig.rail_has_acted().await;

    let sent = rig.sent_to(1);
    let [first] = &sent[..] else { panic!("one turn, not {}: {sent:?}", sent.len()) };
    assert!(first.contains(FIRST), "{first}");
    assert_eq!(first.matches(STEP_WORDS).count(), 1, "the step's words come once, in the workflow's groups, and not again as its entry: {first}");
}

#[tokio::test]
async fn a_first_message_that_names_a_delivery_goes_in_one_turn() {
    let message = "Read crates/reader and say why it drops lines, then keep it local.";
    let (rig, id, sent) = sent_on_a_step_that_asks_delivery(message, ipc::DeliveryChoice::KeepLocal).await;

    let [first] = &sent[..] else { panic!("one turn, not {}: {sent:?}", sent.len()) };
    assert!(first.contains(message), "{first}");
    assert_eq!(first.matches(STEP_WORDS).count(), 1, "the step's words come once, in the workflow's groups, and not again as its entry: {first}");
    assert!(!first.contains("choosing how this work is delivered"), "nothing is asked: {first}");
    assert!(
        rig.rows(&id).await.iter().any(|row| matches!(row, SessionRow::Delivery { choice: Some(_), named: true, .. })),
        "and the message's answer is kept"
    );
}

#[tokio::test]
async fn a_first_message_that_names_no_delivery_goes_with_the_landing_chosen_on_the_card() {
    let (rig, id, sent) = sent_on_a_step_that_asks_delivery(FIRST, ipc::DeliveryChoice::OpenPr).await;

    let [first] = &sent[..] else { panic!("one turn, not {}: {sent:?}", sent.len()) };
    assert!(first.contains(FIRST) && first.contains("the owner chose"), "{first}");
    assert!(!first.contains("choosing how this work is delivered"), "nothing is asked: {first}");
    assert_eq!(first.matches(STEP_WORDS).count(), 1, "the step's words come once, in the workflow's groups, and not again as its entry: {first}");
    assert!(
        rig.rows(&id).await.iter().any(|row| matches!(row, SessionRow::Delivery { choice: Some(ipc::DeliveryChoice::OpenPr), named: false, .. })),
        "the card's answer is kept"
    );
}

// ---- An agent keeps a person's own armada.yml for its own repository only --------------------------------

/// A person's own copy wins over the repository's and can replace a Check, so the agent's door keeps
/// one only for the repository of the Job that calls. Bridge's call carries no connection and is not held to it.
#[tokio::test]
async fn an_agent_keeps_an_armada_yml_in_kit_for_its_own_repository_only() {
    let placed = rig(None);
    placed.an_agent().await;
    let mine = placed.fleet.repositories().first().expect("served").root().to_string();
    let saving = |repository: &str| ipc::SaveKitManifest { repository: repository.into(), text: "checks:\n  test:\n    run: make quick\n".into() };
    let said = |refused: Result<ipc::KitManifestSaved, Refusal>| match refused.expect_err("refused") {
        Refusal::Unacceptable(error) | Refusal::NotFound(error) => (error.code, error.message),
        other => panic!("neither a 422 nor a 404: {other:?}"),
    };

    let saved = placed.fleet.kit_manifest_saved(caller(), saving(&mine)).await.expect("its own repository");
    assert_eq!(saved.repository, mine);

    let (code, message) = said(placed.fleet.kit_manifest_saved(caller(), saving("/work/another")).await);
    assert_eq!(code, "fleet.kit_manifest_elsewhere");
    assert!(message.starts_with("Nothing was saved. This Job works in "), "{message}");
    assert!(message.contains("for that repository only, and /work/another is another one."), "{message}");
    assert!(message.ends_with(&format!("Send `repository` as {mine}.")), "says what to send: {message}");
    assert!(!message.replace(&mine, "").contains(['-', '\u{2014}']), "no dash in {message}");

    let (code, _) = said(placed.fleet.kit_manifest_saved(None, saving("/work/another")).await);
    assert_eq!(code, "fleet.run_memory_repository_not_served", "Bridge is not held to a Job's repository, only to a served one");

    let nobody = rig(Some(Placing::nothing()));
    nobody.an_agent().await;
    let (code, message) = said(nobody.fleet.kit_manifest_saved(caller(), saving(&mine)).await);
    assert_eq!(code, "fleet.kit_manifest_elsewhere");
    assert!(message.contains("this call comes from none"), "{message}");
}

/// A hosted Job's reasoning reaches its thread as a row, heard from its stream. Job 20b4e00a, 10 Nov 2026, worked its
/// answer out in its reasoning and asked, and the thread held the question alone.
#[tokio::test]
async fn a_hosted_jobs_reasoning_is_a_row_in_its_thread() {
    let rig = rig(None);
    let id = rig.an_agent().await;
    rig.stand_in.says(
        0,
        vec![adapter_traits::DroneEvent::Reasoned { text: String::from("I recommend the Jobs list, where he already looks.") }],
    );
    eventually(|| async {
        rig.rows(&id).await.iter().any(|row| {
            matches!(row, SessionRow::Reasoning { text, .. } if text == "I recommend the Jobs list, where he already looks.")
        })
    })
    .await;
}

/// **The kind's workflow is the person's pick**: the proposer reads the brief as `chore`, and the Job stays on the
/// workflow the kind names in `story_kinds.toml`, `investigate` on `bug` as much as `bug` itself.
#[tokio::test]
async fn a_job_started_on_a_story_kind_follows_that_kinds_workflow_over_the_proposers_reading() {
    for kind in ["bug", "investigate"] {
        assert_eq!(ipc::story_kinds::story_kind(kind).and_then(|one| one.workflow), Some("bug"), "the file maps {kind}");
        let (_rig, record) = started_as("workflow: chore\ntitle: Why the reader drops lines", Some(kind)).await;
        assert_eq!(record.workflow.as_deref(), Some("bug"), "{kind} starts on its workflow");
    }
}

/// **A kind with no workflow starts a talk Job**, as the sheet's blank does: the proposer reads `bug` into the brief
/// and is not let fill it in. With no kind named, the same reading does, which is the proposer's ordinary work.
#[tokio::test]
async fn an_idea_starts_on_no_workflow_and_the_proposer_does_not_fill_one_in() {
    const READS_A_BUG: &str = "workflow: bug\ntitle: Why the reader drops lines";
    for kind in ["idea", "brainstorm"] {
        assert_eq!(ipc::story_kinds::story_kind(kind).map(|one| one.workflow), Some(None), "the file gives {kind} none");
        let (_rig, record) = started_as(READS_A_BUG, Some(kind)).await;
        assert_eq!(record.workflow, None, "{kind} is a talk Job");
    }
    let (_rig, unnamed) = started_as(READS_A_BUG, None).await;
    assert_eq!(unnamed.workflow.as_deref(), Some("bug"), "with no kind the proposer still picks");
}

#[tokio::test]
async fn a_kind_the_file_does_not_hold_is_refused_and_starts_nothing() {
    let rig = rigged_fitted(None, None, None, two_workflows);
    let agent = rig.an_agent().await;
    let before = rig.fleet.list_sessions(None, None, None).await.expect("listed").sessions.len();
    let start = StartAnotherSession { kind: Some("chore".into()), ..begins(&rig, "Check the reader", FIRST) };
    let refused = Arc::clone(&rig.fleet).start_another_session(caller(), start).await.expect_err("refused");
    let said = format!("{refused:?}");
    assert!(said.contains("fleet.story_kind_unknown") && said.contains("`bug`"), "{said}");
    assert_eq!(rig.fleet.list_sessions(None, None, None).await.expect("listed").sessions.len(), before, "{agent:?} started nothing");
}

/// 6 Dec 2026: a start that names an agent CLI, a model and an effort makes a Job that runs on them, as the composer's
/// same fields would, and one that names none runs on the machine's own.
#[tokio::test]
async fn a_start_naming_a_harness_and_model_makes_a_job_that_runs_on_them() {
    let rig = rig(None);
    rig.an_agent().await;
    rig.stand_in.every_harness.store(true, std::sync::atomic::Ordering::SeqCst);
    let named = StartAnotherSession {
        harness: Some(adapters::HostedHarness::Codex.name().to_string()),
        model: Some("the-model-he-named".into()),
        effort: Some("high".into()),
        ..begins(&rig, "Check the reader", FIRST)
    };
    let held = Arc::clone(&rig.fleet).start_another_session(caller(), named).await.expect("held");
    let plain = Arc::clone(&rig.fleet).start_another_session(caller(), begins(&rig, "Check the writer", FIRST)).await.expect("held");

    let picks = |id: &ipc::SessionId| {
        let id = id.as_str().to_string();
        let fleet = Arc::clone(&rig.fleet);
        async move {
            let hosting = fleet.store().lock().await.hosting(&id).unwrap().expect("hosted");
            (hosting.harness, hosting.model, hosting.effort)
        }
    };
    assert_eq!(
        picks(&held.session_id).await,
        (Some(adapters::HostedHarness::Codex.name().to_string()), Some("the-model-he-named".to_string()), Some("high".to_string())),
        "held on its start card with what was named"
    );
    assert_eq!(picks(&plain.session_id).await, (None, None, None), "naming none is the machine's own");

    let before = rig.stand_in.starts().len();
    rig.begin(&held.session_id, None).await;
    eventually(|| async { rig.stand_in.starts().len() == before + 1 }).await;
    let process = rig.stand_in.starts().pop().expect("started");
    assert_eq!(process.harness, adapters::HostedHarness::Codex);
    assert_eq!((process.model.as_deref(), process.effort.as_deref()), (Some("the-model-he-named"), Some("high")));
}

/// 6 Dec 2026: a harness this machine has not installed, or none Armada knows, is refused as `start_session` refuses it,
/// in a call of its own and in a batch, and no Job is made.
#[tokio::test]
async fn a_start_naming_a_harness_not_installed_or_not_known_is_refused_and_makes_no_job() {
    let rig = rig(None);
    rig.an_agent().await;
    let listed = rig.listed().await.len();
    let on = |harness: &str| StartAnotherSession { harness: Some(harness.to_string()), ..begins(&rig, "Check the reader", FIRST) };
    let code_of = |refused: Refusal| match refused {
        Refusal::Unacceptable(error) => error.code.to_string(),
        other => panic!("refused as unacceptable, not {other:?}"),
    };

    let refused = Arc::clone(&rig.fleet).start_another_session(caller(), on(adapters::HostedHarness::Codex.name())).await.expect_err("refused");
    assert_eq!(code_of(refused), "fleet.session_harness_not_installed");
    let refused = Arc::clone(&rig.fleet).start_another_session(caller(), on("No such CLI")).await.expect_err("refused");
    assert_eq!(code_of(refused), "fleet.session_harness_unknown");

    let batch = Arc::clone(&rig.fleet).start_other_sessions(caller(), vec![on("No such CLI"), begins(&rig, "Check the writer", FIRST)]).await;
    assert_eq!(code_of(batch.into_iter().next().expect("answered").expect_err("refused")), "fleet.session_harness_unknown");
    assert_eq!(rig.listed().await.len(), listed + 1, "only the batch's second Job was made");
}
