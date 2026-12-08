//! The claim: **a message to a live Job whose agent is between turns is kept and delivered, and the
//! sender is told it was queued**, never "not reachable". The CLI's own `SendMessage` reaches only a
//! live process; Fleet carries the rest. The mod's ask (`message_reach`) and Fleet's reading of the
//! sender's call settle one carrier between them, in whichever order they come, so the message is
//! carried once. 17 Nov 2026: three sends to a Job between turns, two told "not reachable" and
//! delivered anyway.

use std::sync::Arc;
use std::time::Duration;

use adapter_traits::{CallDetail, DroneEvent};
use api::{HostedSessions, Sessions};
use ipc::{MessageReach, QuietJobsOf, QuietWhy, SessionFact, SessionId, SessionMode, SessionOrigin, SessionReport, SessionRow, SessionTurn, SessionVoice, TuneSession};

use fleet_support::session_host::{eventually, rig_placing, Rig};
use fleet::session_host::address_of;

/// The connection of the first agent the stand-in starts, pid 1000: the sender's.
fn sender() -> api::Caller {
    api::Caller::at("127.0.0.1:50999".parse().unwrap())
}

/// A rig where only the sender's connection is placed, so no ask is read as another Job's.
fn placed() -> Rig {
    let peers = fleet_support::peer::Placing::nothing();
    peers.holding(1000, 50999, 12345);
    rig_placing(Some(peers))
}

/// `Sender` with a live process (the stand-in's first) and `Reader`, whose process Fleet let go after
/// its turn, as a quiet spell does.
async fn reader_between_turns(rig: &Rig) -> (SessionId, SessionId) {
    let from = rig.start_titled(Some("Sender")).await;
    let to = rig.start_titled(Some("Reader")).await;
    rig.send(&from, "go").await;
    rig.send(&to, "go").await;
    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "ready");
    rig.stand_in.init(1);
    rig.stand_in.finishes(1, "ready");
    eventually(|| async { rig.turn(&to).await == SessionTurn::Idle }).await;
    let tune = TuneSession { harness: None, session_id: to.clone(), model: None, effort: None, mode: SessionMode::Auto };
    rig.fleet.tune_session(tune).await.unwrap();
    assert!(rig.stand_in.process(1).ended.load(std::sync::atomic::Ordering::SeqCst));
    (from, to)
}

async fn asked(rig: &Rig, to: &SessionId, words: &str) -> MessageReach {
    let to = ipc::MessageTo { to: address_of(to.as_str()), message: Some(words.to_string()), session_id: None };
    Arc::clone(&rig.fleet).message_reach(sender(), to).await.expect("answered")
}

/// The sender's `SendMessage` call, as Fleet reads it off the sender's stream.
fn call_read(rig: &Rig, to: &SessionId, words: &str) {
    let detail = CallDetail::of(&format!("to {}: {words}", address_of(to.as_str())));
    rig.stand_in.says(0, vec![DroneEvent::Called { tool: "SendMessage".into(), call: "toolu_q".into(), detail }]);
}

/// The lines Fleet wrote to the reader's processes that carry `words`.
fn lines_carrying(rig: &Rig, words: &str) -> usize {
    (2..rig.stand_in.starts().len())
        .map(|index| rig.stand_in.process(index).sent.lock().unwrap().iter().filter(|line| line.contains(words)).count())
        .sum()
}

async fn rows_carrying(rig: &Rig, id: &SessionId, words: &str) -> usize {
    rig.rows(id)
        .await
        .iter()
        .filter(|row| matches!(row, SessionRow::Message { from: SessionVoice::Session { .. }, text, .. } if text == words))
        .count()
}

/// Until the sender's call is on its thread, and a little past, so a second delivery would have come.
async fn call_heard(rig: &Rig, from: &SessionId) {
    eventually(|| async { rig.rows(from).await.iter().any(|row| matches!(row, SessionRow::Tool { text, .. } if text.starts_with("SendMessage"))) }).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
}

#[tokio::test]
async fn a_message_asked_before_its_call_is_read_is_queued_and_delivered_once() {
    let rig = placed();
    let (from, to) = reader_between_turns(&rig).await;

    let reach = asked(&rig, &to, "are you there").await;
    let address = address_of(to.as_str());
    assert_eq!(
        reach,
        MessageReach::Queued {
            message: format!("Queued for job \"Reader\" ({address}). Its agent is between turns, and Fleet starts it with your message.")
        },
        "the sender is told it was queued for that Job, and why"
    );
    eventually(|| async { lines_carrying(&rig, "are you there") == 1 }).await;
    let resumed = &rig.stand_in.starts()[2];
    assert_eq!(resumed.session, to.as_str());
    assert!(resumed.resuming, "the reader is resumed with the message");

    call_read(&rig, &to, "are you there");
    call_heard(&rig, &from).await;
    assert_eq!(lines_carrying(&rig, "are you there"), 1, "reading the call carries nothing more");
    assert_eq!(rows_carrying(&rig, &to, "are you there").await, 1, "the reader's thread draws it once");
    assert_eq!(rig.stand_in.starts().len(), 3);
}

#[tokio::test]
async fn a_message_whose_call_is_read_first_is_still_told_as_queued() {
    let rig = placed();
    let (from, to) = reader_between_turns(&rig).await;

    call_read(&rig, &to, "are you there");
    eventually(|| async { lines_carrying(&rig, "are you there") == 1 }).await;
    let reach = asked(&rig, &to, "are you there").await;

    assert!(
        matches!(&reach, MessageReach::Queued { message } if message.contains("between turns")),
        "the ask follows what reading the call settled, though the reader now runs: {reach:?}"
    );
    call_heard(&rig, &from).await;
    assert_eq!(lines_carrying(&rig, "are you there"), 1);
    assert_eq!(rows_carrying(&rig, &to, "are you there").await, 1);
}

#[tokio::test]
async fn a_message_to_a_job_whose_process_runs_is_left_to_the_cli() {
    let rig = placed();
    let from = rig.start_titled(Some("Sender")).await;
    let to = rig.start_titled(Some("Reader")).await;
    rig.send(&from, "go").await;
    rig.send(&to, "go").await;
    rig.stand_in.init(0);
    rig.stand_in.init(1);
    rig.stand_in.finishes(1, "ready");
    eventually(|| async { rig.turn(&to).await == SessionTurn::Idle }).await;
    let before = rig.stand_in.process(1).sent.lock().unwrap().len();

    assert_eq!(asked(&rig, &to, "please review").await, MessageReach::Allowed {});
    call_read(&rig, &to, "please review");
    call_heard(&rig, &from).await;

    assert_eq!(rig.stand_in.process(1).sent.lock().unwrap().len(), before, "the CLI's own delivery wakes it, not Fleet's");
    assert_eq!(rows_carrying(&rig, &to, "please review").await, 1, "the reader's thread still draws it");
}

#[tokio::test]
async fn an_ask_without_the_words_is_only_told_it_may_send() {
    let rig = placed();
    let (_, to) = reader_between_turns(&rig).await;

    let to = ipc::MessageTo { to: address_of(to.as_str()), message: None, session_id: None };
    let reach = Arc::clone(&rig.fleet).message_reach(sender(), to).await.expect("answered");

    assert_eq!(reach, MessageReach::Allowed {}, "an older mod sends no words, and Fleet carries the call it reads as before");
    assert_eq!(rig.stand_in.starts().len(), 2);
}

#[tokio::test]
async fn list_agents_is_told_the_jobs_between_turns_and_not_the_asker() {
    let rig = placed();
    let (_, to) = reader_between_turns(&rig).await;

    let quiet = Arc::clone(&rig.fleet).quiet_jobs(sender(), QuietJobsOf::default()).await.expect("answered");

    assert_eq!(quiet.jobs.len(), 1, "the sender's own live Job is not listed: {quiet:?}");
    assert_eq!(quiet.jobs[0].address, address_of(to.as_str()));
    assert_eq!(quiet.jobs[0].title.as_deref(), Some("Reader"));
    assert_eq!(quiet.jobs[0].why, QuietWhy::BetweenTurns);
    let unplaced = api::Caller::at("127.0.0.1:59999".parse().unwrap());
    let quiet = Arc::clone(&rig.fleet).quiet_jobs(unplaced, QuietJobsOf::default()).await.expect("answered");
    assert!(quiet.jobs.is_empty(), "a caller that is no hosted Job, whose messages Fleet does not carry, is told of none");
}

/// A connection no hosted Job's process holds, as a terminal Job's mod calls from.
fn unplaced() -> api::Caller {
    api::Caller::at("127.0.0.1:59999".parse().unwrap())
}

/// A Job a person runs in a terminal, which Fleet hosts nothing of, as its mod reports it.
async fn terminal_job(rig: &Rig) -> SessionId {
    let id = SessionId::carried("terminal-job-1");
    let cwd = rig.fleet.repositories().first().expect("served").root().to_string();
    let fact = SessionFact::Started { cwd, title: Some("Terminal".into()), origin: SessionOrigin::Terminal, mod_version: None };
    rig.fleet.report_session(SessionReport { harness: "a_harness".into(), session_id: id.clone(), fact }).await.expect("kept");
    id
}

/// armada-z140: a terminal Job's CLI reaches no Job between turns, and Fleet reads none of its calls, so the
/// mod's ask carries it. **The id is read only for a terminal Job**: naming a hosted one carries nothing.
#[tokio::test]
async fn a_terminal_jobs_message_to_a_job_between_turns_is_queued_and_delivered() {
    let rig = placed();
    let (from, to) = reader_between_turns(&rig).await;
    let terminal = terminal_job(&rig).await;
    let ask = |words: &str, named: &SessionId| ipc::MessageTo { to: address_of(to.as_str()), message: Some(words.to_string()), session_id: Some(named.clone()) };

    let posing = Arc::clone(&rig.fleet).message_reach(unplaced(), ask("posing as the sender", &from)).await.expect("answered");
    assert_eq!(posing, MessageReach::Allowed {}, "a hosted Job is placed by its connection, never by a name");

    let reach = Arc::clone(&rig.fleet).message_reach(unplaced(), ask("from the terminal", &terminal)).await.expect("answered");
    assert!(matches!(&reach, MessageReach::Queued { message } if message.contains("between turns")), "{reach:?}");
    eventually(|| async { lines_carrying(&rig, "from the terminal") == 1 }).await;
    let rows = rig.rows(&to).await;
    let voiced = rows.iter().any(|row| matches!(row, SessionRow::Message { from: SessionVoice::Session { id, .. }, text, .. } if id == terminal.as_str() && text == "from the terminal"));
    assert!(voiced, "the reader's thread draws it in the terminal Job's voice");
    assert_eq!(lines_carrying(&rig, "posing as the sender"), 0);
}

/// armada-fr6j: a terminal Job's `ListAgents` names the Jobs between turns too, so it can write to one.
#[tokio::test]
async fn a_terminal_jobs_list_agents_is_told_the_jobs_between_turns() {
    let rig = placed();
    let (_, to) = reader_between_turns(&rig).await;
    let terminal = terminal_job(&rig).await;

    let of = QuietJobsOf { session_id: Some(terminal.clone()) };
    let quiet = Arc::clone(&rig.fleet).quiet_jobs(unplaced(), of).await.expect("answered");

    let listed: Vec<_> = quiet.jobs.iter().map(|one| one.address.clone()).collect();
    assert_eq!(listed, [address_of(to.as_str())], "{quiet:?}");
}

/// What `message_job` answers Job `caller` places, or the terminal Job `named`, writing `words` to `to`.
async fn message_job(rig: &Rig, caller: api::Caller, named: Option<&SessionId>, to: &str, words: &str) -> Result<String, api::Refusal> {
    let sent = ipc::MessageJob { to: to.to_string(), message: words.to_string(), session_id: named.cloned() };
    Sessions::message_job(Arc::clone(&rig.fleet), Some(caller), sent).await.map(|messaged| messaged.message)
}

/// armada-fr6j: `message_job` reaches a Job between turns from a terminal Job, with no mod in between, and says it
/// was queued. **It refuses what `SendMessage` is refused**, and the sender's own address.
#[tokio::test]
async fn message_job_carries_a_message_to_a_job_between_turns_and_refuses_an_unknown_or_own_address() {
    let rig = placed();
    let (from, to) = reader_between_turns(&rig).await;
    let terminal = terminal_job(&rig).await;
    let address = address_of(to.as_str());

    let said = message_job(&rig, unplaced(), Some(&terminal), &address, "from the act").await.expect("carried");
    assert_eq!(said, format!("Queued for job \"Reader\" ({address}). Its agent is between turns, and Fleet starts it with your message."));
    eventually(|| async { lines_carrying(&rig, "from the act") == 1 }).await;
    assert!(rig.stand_in.starts()[2].resuming, "the reader is resumed with the message");

    let own = message_job(&rig, sender(), None, &address_of(from.as_str()), "to myself").await.expect_err("refused");
    assert_eq!(own.error().code, "fleet.message_refused");
    let nobody = message_job(&rig, sender(), None, "s-00000000", "hello").await.expect_err("refused");
    assert_eq!(nobody.error().message, "`message_job` to s-00000000 is refused: no Job has that address. ListAgents names the live ones");
    let empty = message_job(&rig, sender(), None, &address, "  ").await.expect_err("refused");
    assert_eq!(empty.error().code, "fleet.message_refused");
}

/// armada-fr6j: an agent that runs is sent `message_job`'s words by Fleet, since no CLI delivers them.
#[tokio::test]
async fn message_job_sends_a_running_agent_the_message_as_a_turn() {
    let rig = placed();
    let from = rig.start_titled(Some("Sender")).await;
    let to = rig.start_titled(Some("Reader")).await;
    rig.send(&from, "go").await;
    rig.send(&to, "go").await;
    rig.stand_in.init(0);
    rig.stand_in.init(1);
    rig.stand_in.finishes(1, "ready");
    eventually(|| async { rig.turn(&to).await == SessionTurn::Idle }).await;

    let said = message_job(&rig, sender(), None, to.as_str(), "please review").await.expect("sent");

    let address = address_of(to.as_str());
    assert_eq!(said, format!("Sent to job \"Reader\" ({address}). Its agent is running, and reads it as its next turn."), "named by its whole id");
    let carried = || rig.stand_in.process(1).sent.lock().unwrap().iter().filter(|line| line.contains("please review")).count();
    eventually(|| async { carried() == 1 }).await;
    assert_eq!(rows_carrying(&rig, &to, "please review").await, 1);
}

/// The owner's ruling, 3 Dec 2026: "you definitely shouldn't communicate with a paused job." `message_job` and
/// `SendMessage` refuse a paused Job, **its parent's message included**, and `ListAgents` does not list it. A
/// parent that needs its child resumes it first.
#[tokio::test]
async fn a_paused_job_is_refused_every_message_its_parents_included() {
    let rig = placed();
    let (from, to) = reader_between_turns(&rig).await;
    rig.fleet.started_linked(from.as_str(), to.as_str(), rig.manifest.as_str(), None, false).await.expect("linked");
    let mut hosting = rig.fleet.store().lock().await.hosting(to.as_str()).expect("read").expect("hosted");
    hosting.paused_at = Some(String::from("2026-12-03T09:00:00Z"));
    rig.fleet.store().lock().await.keep_hosting(&hosting).expect("kept");
    let address = address_of(to.as_str());

    let refused = message_job(&rig, sender(), None, &address, "agree who lands first").await.expect_err("refused");
    assert_eq!(refused.error().code, "fleet.message_refused");
    assert_eq!(refused.error().message, format!("`message_job` to {address} is refused: that Job is paused, and nothing reaches it until it is resumed"));
    let reach = asked(&rig, &to, "agree who lands first").await;
    assert_eq!(reach, MessageReach::Refused { message: format!("`SendMessage` to {address} is refused: that Job is paused, and nothing reaches it until it is resumed") });
    let quiet = Arc::clone(&rig.fleet).quiet_jobs(sender(), QuietJobsOf::default()).await.expect("answered");
    assert!(quiet.jobs.is_empty(), "a paused Job is not listed as one to write to: {quiet:?}");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(lines_carrying(&rig, "agree who lands first"), 0);
    assert_eq!(rows_carrying(&rig, &to, "agree who lands first").await, 0, "nothing is kept for its Resume");
}
