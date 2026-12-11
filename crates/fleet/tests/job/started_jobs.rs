//! What the pure core of the claim cannot reach: **a Job reads the Jobs it started, and commands them,
//! against a store.** The ruling on values is `acceptance`'s; here the effects are watched: a withdraw
//! runs no agent and clears the Press Start item, an end writes why on the child's thread and hands its issue back, a
//! wait is changed or dropped and the Job waited on has a row of it, and a Job that did not start the other
//! is refused. `docs/concepts/session/a-job-that-started-jobs.md`.

use std::sync::Arc;
use std::time::Duration;

use adapter_traits::Backlog;
use api::{HostedSessions, Refusal, Sessions};
use ipc::{
    AllDone, AnswerHow, AnswerWaiting, ChangePlaces, CloseSession, FinishUp, SessionHeld, SessionId, SessionRecord, SessionRow, SessionState,
    SessionTurn, SetWaitingFor, StartAnotherSession, StartAfter, StartBase, StartCondition, StartedAct, StartedCommand, StartedCommands, StartedJob, StartedSessions, WaiterEvent,
    WaitingInput, WaitingOption,
};
use testkit::{FakeBeads, FakeBeadsRemote, FakeTrackers};

use fleet_support::agent_starts::{begins, caller, rig, rigged, rigged_fitted, Rig};
use fleet_support::session_host::eventually;
use fleet_support::backlog::{actor, BEADS};
use fleet_support::peer::Placing;

const PORT: u16 = 12345;

/// The connection of the first agent the stand-in starts, which is pid 1000.
fn first_agent(peers: &Placing) {
    peers.holding(1000, 50999, PORT);
}

pub(crate) fn at(port: u16) -> Option<api::Caller> {
    Some(api::Caller::at(format!("127.0.0.1:{port}").parse().unwrap()))
}

pub(crate) fn command(id: &SessionId, act: StartedAct) -> StartedCommand {
    StartedCommand { session_id: id.clone(), act, why: None, condition: None, base: None, waits: Vec::new(), item_id: None, choice: None, text: None, model: None, effort: None, workflow: None, delivery: None }
}

fn ending(id: &SessionId, why: &str) -> StartedCommand {
    StartedCommand { why: Some(why.into()), ..command(id, StartedAct::End) }
}

fn code(refused: &Result<StartedJob, Refusal>) -> String {
    format!("{:?}", refused.as_ref().expect_err("refused"))
}

pub(crate) trait RigStartedJobs {
    async fn started(&self, title: &str) -> SessionId;
    async fn begun(&self, id: &SessionId) -> usize;
    async fn waiting_on(&self, on: &SessionId, title: &str) -> SessionId;
    async fn commanded(&self, commands: Vec<StartedCommand>) -> Vec<Result<StartedJob, Refusal>>;
    async fn listed_children(&self) -> StartedSessions;
    async fn items(&self, id: &SessionId) -> Vec<String>;
    async fn held_above(&self, id: &SessionId) -> Vec<String>;
    async fn thread_has_row(&self, id: &SessionId, held: impl Fn(&SessionRow) -> bool) -> bool;
}

impl RigStartedJobs for Rig {
    async fn started(&self, title: &str) -> SessionId {
        Arc::clone(&self.fleet).start_another_session(caller(), begins(self, title, "Read crates/reader.")).await.expect("held").session_id
    }

    /// Start pressed on a held child, and its process up.
    async fn begun(&self, id: &SessionId) -> usize {
        let before = self.stand_in.starts().len();
        self.begin(id, None).await;
        for _ in 0..500 {
            if self.stand_in.starts().len() > before {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(self.stand_in.starts().len() > before, "its process started");
        self.stand_in.init(before);
        before
    }

    /// A child of the agent that waits on `on` to end.
    async fn waiting_on(&self, on: &SessionId, title: &str) -> SessionId {
        let mut start = begins(self, title, "Read crates/reader.");
        start.after = Some(StartAfter { session: on.clone(), condition: StartCondition::PrLands, base: StartBase::Main, needs: String::new() });
        Arc::clone(&self.fleet).start_another_session(caller(), start).await.expect("held").session_id
    }

    async fn commanded(&self, commands: Vec<StartedCommand>) -> Vec<Result<StartedJob, Refusal>> {
        Arc::clone(&self.fleet).command_started_sessions(caller(), commands).await.expect("placed")
    }

    async fn listed_children(&self) -> StartedSessions {
        Arc::clone(&self.fleet).list_started_sessions(caller()).await.expect("placed")
    }

    async fn items(&self, id: &SessionId) -> Vec<String> {
        self.record(id).await.waiting_for.into_iter().map(|one| one.id).collect()
    }

    async fn held_above(&self, id: &SessionId) -> Vec<String> {
        self.record(id).await.with_parent.into_iter().map(|one| one.id).collect()
    }

    async fn thread_has_row(&self, id: &SessionId, held: impl Fn(&SessionRow) -> bool) -> bool {
        for _ in 0..500 {
            if self.rows(id).await.iter().any(&held) {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        false
    }
}

/// The ending's words on the child's thread: a row only, since the child is closed on the next line.
async fn ended_row(rig: &Rig, id: &SessionId) -> String {
    let rows = rig.rows(id).await;
    let ended = rows.iter().find_map(|row| match row {
        SessionRow::Message { notice: Some(word), text, .. } if word == "started_job_ended" => Some(text.clone()),
        _ => None,
    });
    ended.unwrap_or_default()
}

pub(crate) fn placing_rig() -> Rig {
    let peers = Placing::nothing();
    first_agent(&peers);
    rig(Some(peers))
}

/// A second child of the agent, which another child can wait on.
async fn a_sibling(rig: &Rig) -> SessionId {
    let held: SessionHeld = Arc::clone(&rig.fleet).start_another_session(caller(), begins(rig, "Another", "Read it.")).await.expect("held");
    held.session_id
}

#[tokio::test]
async fn a_parent_reads_each_child_with_where_it_stands_what_it_waits_on_and_the_items_fleet_raised() {
    let rig = placing_rig();
    let parent = rig.an_agent().await;
    let held = rig.started("Held").await;
    let waiting = rig.waiting_on(&parent, "Waiting").await;
    let running = rig.started("Running").await;
    rig.begun(&running).await;

    let read = rig.listed_children().await;
    let ids: Vec<&str> = read.jobs.iter().map(|one| one.summary.id.as_str()).collect();
    assert_eq!(ids, [held.as_str(), waiting.as_str(), running.as_str()], "oldest first");

    let [held_job, waiting_job, running_job] = &read.jobs[..] else { panic!("three: {:?}", read.jobs) };
    assert!(held_job.held && !held_job.paused && held_job.waits.is_none() && held_job.result.is_none());
    assert!(
        held_job.waiting_for.iter().any(|one| one.id == format!("unsent:{}", held.as_str())),
        "the first message it waits on him to send: {:?}",
        held_job.waiting_for
    );
    let wait = waiting_job.waits.as_ref().expect("it waits");
    assert_eq!((wait.on.id.as_str(), wait.condition.clone()), (parent.as_str(), StartCondition::PrLands));
    assert!(!running_job.held && running_job.waits.is_none());
    assert_eq!(running_job.summary.state, SessionState::Live);
}

#[tokio::test]
async fn an_ended_child_reads_with_why_it_ended_and_what_it_said_it_achieved() {
    let rig = placing_rig();
    rig.an_agent().await;
    let child = rig.started("Done").await;
    rig.begun(&child).await;
    let at = rig.fleet.now().as_str().to_string();
    rig.fleet.store().lock().await.keep_done(child.as_str(), &at, Some("The reader keeps its last line.")).expect("said");
    rig.fleet.closed_and_parked(ipc::CloseSession { session_id: child.clone() }).await.expect("closed");

    let read = rig.listed_children().await;
    let [job] = &read.jobs[..] else { panic!("one: {:?}", read.jobs) };
    assert_eq!(job.summary.state, SessionState::Ended);
    let result = job.result.as_ref().expect("a result once ended");
    assert_eq!(result.summary.as_deref(), Some("The reader keeps its last line."));
    assert!(result.end_reason.is_some(), "{result:?}");
}

#[tokio::test]
async fn a_held_child_and_a_waiting_child_are_withdrawn_with_no_agent_run_and_the_start_item_leaves() {
    let rig = placing_rig();
    let parent = rig.an_agent().await;
    let held = rig.started("Held").await;
    let waiting = rig.waiting_on(&parent, "Waiting").await;
    let processes = rig.stand_in.starts().len();
    let start_item = format!("start:{}", held.as_str());
    assert!(rig.items(&parent).await.contains(&start_item), "{:?}", rig.items(&parent).await);

    let answers = rig.commanded(vec![command(&held, StartedAct::Withdraw), command(&waiting, StartedAct::Withdraw)]).await;

    for (answer, id) in answers.iter().zip([&held, &waiting]) {
        assert_eq!(answer.as_ref().expect("withdrawn").summary.state, SessionState::Ended, "{id:?}");
    }
    assert_eq!(rig.stand_in.starts().len(), processes, "no agent ever ran");
    assert!(!rig.items(&parent).await.contains(&start_item), "Press Start leaves his list");
    assert_eq!(rig.record(&held).await.state, SessionState::Ended);
}

#[tokio::test]
async fn a_child_that_has_begun_is_not_withdrawn_and_stays_live() {
    let rig = placing_rig();
    rig.an_agent().await;
    let child = rig.started("Begun").await;
    rig.begun(&child).await;

    let answers = rig.commanded(vec![command(&child, StartedAct::Withdraw)]).await;

    let refused = code(&answers[0]);
    assert!(refused.contains("fleet.started_begun"), "{refused}");
    assert_eq!(rig.record(&child).await.state, SessionState::Live);
}

#[tokio::test]
async fn ending_a_child_writes_why_on_its_thread_closes_it_and_hands_back_the_issue_it_claimed() {
    let remote = FakeBeadsRemote::new();
    let copy = Arc::new(FakeBeads::on(&remote));
    let peers = Placing::nothing();
    first_agent(&peers);
    let planted = Arc::clone(&copy);
    let rig = rigged_fitted(Some(peers), None, None, move |fittings| {
        fittings.trackers = Arc::new(FakeTrackers::empty().beads_named("beads", planted));
        fittings.starting().manifest = config::Manifest::parse(std::path::Path::new("armada.yml"), BEADS).expect("loads");
    });
    let changes = [("machine.name".to_string(), Some(ipc::SettingValue::Text("mac-a".to_string())))].into_iter().collect();
    api::Settings::save_settings(&*rig.fleet, ipc::SaveSettings { changes }).await.expect("saved");
    let reference = copy.create("Groom the reader");
    copy.sync("/").expect("pushed");
    let parent = rig.an_agent().await;
    let child = rig.started("Grooming").await;
    let process = rig.begun(&child).await;
    let claim = ipc::ClaimIssue { issue: reference.clone(), session_id: Some(child.clone()), pull_requests: Vec::new() };
    rig.fleet.claim_issue(None, claim).await.expect("the child holds it");
    assert_eq!(remote.holder(&reference), Some(actor("mac-a", &child)));

    let answers = rig.commanded(vec![ending(&child, "the reader is out of scope")]).await;

    assert_eq!(answers[0].as_ref().expect("ended").summary.state, SessionState::Ended);
    let told = ended_row(&rig, &child).await;
    assert!(told.contains("ended it: the reader is out of scope"), "{told}");
    assert!(told.contains("stays on your branch"), "{told}");
    let sent = rig.sent_to(process).join("\n");
    assert!(!sent.contains("ended it"), "no line reached its agent: {sent}");
    assert_eq!(remote.holder(&reference), Some(String::new()), "handed back");
    let bead = remote.bead(&reference).expect("still filed");
    assert_eq!(bead.status, "open");
    assert!(bead.reason.contains(parent.as_str()) && bead.reason.contains(child.as_str()), "the note names both Jobs: {}", bead.reason);
}

#[tokio::test]
async fn an_end_without_a_why_is_refused_and_the_child_stays_live() {
    let rig = placing_rig();
    rig.an_agent().await;
    let child = rig.started("Held").await;

    let answers = rig.commanded(vec![command(&child, StartedAct::End)]).await;

    assert!(code(&answers[0]).contains("fleet.started_needs_why"));
    assert_eq!(rig.record(&child).await.state, SessionState::Live);
}

#[tokio::test]
async fn a_child_is_paused_and_resumed_by_the_job_that_started_it() {
    let rig = placing_rig();
    rig.an_agent().await;
    let child = rig.started("Running").await;
    rig.begun(&child).await;

    let paused = rig.commanded(vec![command(&child, StartedAct::Pause)]).await;
    assert!(paused[0].as_ref().expect("paused").paused);
    assert!(rig.record(&child).await.hosted.expect("hosted").paused.is_some());

    let resumed = rig.commanded(vec![command(&child, StartedAct::Resume)]).await;
    assert!(!resumed[0].as_ref().expect("resumed").paused);
}

#[tokio::test]
async fn a_wait_on_a_job_that_is_ending_is_changed_and_the_job_waited_on_is_told() {
    let rig = placing_rig();
    rig.an_agent().await;
    let other = a_sibling(&rig).await;
    rig.begun(&other).await;
    let waiting = rig.waiting_on(&other, "Waiting").await;
    rig.fleet.closed_and_parked(ipc::CloseSession { session_id: other.clone() }).await.expect("closed");

    let change = StartedCommand { condition: Some(StartCondition::Ends), ..command(&waiting, StartedAct::Change) };
    let answers = rig.commanded(vec![change]).await;

    let wait = answers[0].as_ref().expect("changed").waits.clone().expect("still waits");
    assert_eq!((wait.condition, wait.on.id.as_str()), (StartCondition::Ends, other.as_str()), "on the same Job, ended or not");
    let said = rig.thread_has_row(&other, |row| matches!(row, SessionRow::Waiter { event: WaiterEvent::Changed, .. })).await;
    assert!(said, "the Job waited on has the change in its thread");
}

/// Another Job's wait is news about another Job: the change is a row on the thread of the Job waited on, and wakes
/// nothing (owner, 10 Dec 2026).
#[tokio::test]
async fn a_change_is_a_row_on_a_live_job_waited_on_and_wakes_nothing() {
    let rig = placing_rig();
    rig.an_agent().await;
    let other = a_sibling(&rig).await;
    let process = rig.begun(&other).await;
    let waiting = rig.waiting_on(&other, "Waiting").await;
    let before = rig.sent_to(process).len();

    let change = StartedCommand { condition: Some(StartCondition::Ends), ..command(&waiting, StartedAct::Change) };
    rig.commanded(vec![change]).await[0].as_ref().expect("changed");

    let said = rig.thread_has_row(&other, |row| matches!(row, SessionRow::Waiter { event: WaiterEvent::Changed, .. })).await;
    assert!(said, "the Job waited on has the change in its thread");
    assert_eq!(rig.sent_to(process).len(), before, "and no line reached its agent: {:?}", rig.sent_to(process));
}

#[tokio::test]
async fn a_dropped_wait_leaves_the_card_held_on_nothing_and_the_job_waited_on_has_a_row() {
    let rig = placing_rig();
    rig.an_agent().await;
    let other = a_sibling(&rig).await;
    let process = rig.begun(&other).await;
    let waiting = rig.waiting_on(&other, "Waiting").await;
    let before = rig.sent_to(process).len();

    let dropped = rig.commanded(vec![command(&waiting, StartedAct::Drop)]).await;

    let job = dropped[0].as_ref().expect("dropped");
    assert!(job.waits.is_none() && job.held, "held for the person, waiting on nothing: {job:?}");
    let message = rig.card_message(&waiting).await.expect("the brief is the card's");
    assert_eq!(message.trim_end(), "Read crates/reader.", "no handoff from a Job it no longer waits on");
    let said = rig.thread_has_row(&other, |row| matches!(row, SessionRow::Waiter { event: WaiterEvent::Changed, to: Some(to), .. } if to == "No wait")).await;
    assert!(said, "the Job waited on has the drop in its thread");
    assert_eq!(rig.sent_to(process).len(), before, "and no line reached its agent: {:?}", rig.sent_to(process));
    let again = rig.commanded(vec![command(&waiting, StartedAct::Drop)]).await;
    assert!(again[0].is_err(), "a wait that is gone is not dropped twice");
}

#[tokio::test]
async fn a_job_outside_the_tree_is_refused_on_every_act_and_an_unplaced_call_is_refused_whole() {
    let peers = Placing::nothing();
    first_agent(&peers);
    peers.holding(1001, 52001, PORT);
    let rig = rig(Some(Arc::clone(&peers)));
    let top = rig.an_agent().await;
    let child = rig.started("Child").await;
    rig.begun(&child).await;
    let sibling = rig.started("Sibling").await;
    // The child starts a Job of its own: the top Job's grandchild.
    let grandchild: SessionHeld = Arc::clone(&rig.fleet)
        .start_another_session(at(52001), begins(&rig, "Grandchild", "Read it."))
        .await
        .expect("the child starts one");

    // The child is placed by its own connection: its parent and its sibling are outside what is below it.
    for outside in [&top, &sibling] {
        for act in [StartedAct::Withdraw, StartedAct::Pause, StartedAct::Resume, StartedAct::Drop] {
            let refused = Arc::clone(&rig.fleet).command_started_sessions(at(52001), vec![command(outside, act)]).await.expect("placed");
            assert!(code(&refused[0]).contains("fleet.started_not_yours"), "{act:?} on {}: {}", outside.as_str(), code(&refused[0]));
        }
        let refused = Arc::clone(&rig.fleet).command_started_sessions(at(52001), vec![ending(outside, "no longer needed")]).await.expect("placed");
        let said = code(&refused[0]);
        assert!(said.contains("fleet.started_not_yours") && said.contains("is not below this job"), "{said}");
    }
    assert_eq!(rig.record(&sibling).await.state, SessionState::Live, "nothing was done to it, and its start card still waits");
    assert!(rig.items(&sibling).await.iter().any(|one| one.starts_with("unsent:")));
    let read = Arc::clone(&rig.fleet).list_started_sessions(at(52001)).await.expect("placed");
    let ids: Vec<&str> = read.jobs.iter().map(|one| one.summary.id.as_str()).collect();
    assert_eq!(ids, [grandchild.session_id.as_str()]);
    assert_eq!(read.jobs[0].started_by, child, "the child started it");

    // A call from no Job's process, or with no connection, places nobody.
    for unplaced in [at(40404), None] {
        let refused = Arc::clone(&rig.fleet).command_started_sessions(unplaced.clone(), vec![command(&child, StartedAct::Pause)]).await;
        assert!(format!("{:?}", refused.expect_err("refused")).contains("fleet.started_unplaced"));
        let refused = Arc::clone(&rig.fleet).list_started_sessions(unplaced).await;
        assert!(format!("{:?}", refused.expect_err("refused")).contains("fleet.started_unplaced"));
    }
}

#[tokio::test]
async fn a_batch_is_answered_in_order_and_a_refused_entry_leaves_the_others_done() {
    let rig = rigged(None, None, None);
    rig.an_agent().await;
    let first = rig.started("First").await;
    let second = rig.started("Second").await;
    let elsewhere = SessionId::carried("01NOTAJOB");

    let answers = rig
        .commanded(vec![command(&first, StartedAct::Withdraw), command(&elsewhere, StartedAct::Withdraw), command(&second, StartedAct::Withdraw)])
        .await;

    let [one, none, two] = &answers[..] else { panic!("three answers: {answers:?}") };
    assert_eq!(one.as_ref().expect("done").summary.id, first);
    assert!(code(none).contains("fleet.started_not_yours"));
    assert_eq!(two.as_ref().expect("done").summary.id, second);
    let ended = |record: SessionRecord| record.state == SessionState::Ended;
    assert!(ended(rig.record(&first).await) && ended(rig.record(&second).await));
}

/// A Job, its two children, and below the first a grandchild and a great-grandchild, each started by
/// the Job above it from its own connection. Returns the rig, the Job, its children, the grandchild
/// and the great-grandchild.
pub(crate) async fn a_tree() -> (Rig, SessionId, [SessionId; 2], SessionId, SessionId) {
    let peers = Placing::nothing();
    first_agent(&peers);
    peers.holding(1001, 52001, PORT);
    peers.holding(1002, 52002, PORT);
    let rig = rig(Some(Arc::clone(&peers)));
    let top = rig.an_agent().await;
    let first = rig.started("First").await;
    let second = rig.started("Second").await;
    rig.begun(&first).await;
    let grandchild = Arc::clone(&rig.fleet).start_another_session(at(52001), begins(&rig, "Grandchild", "Read it.")).await.expect("held").session_id;
    rig.begun(&grandchild).await;
    let great = Arc::clone(&rig.fleet).start_another_session(at(52002), begins(&rig, "Great", "Read it.")).await.expect("held").session_id;
    (rig, top, [first, second], grandchild, great)
}

#[tokio::test]
async fn a_job_reads_the_whole_tree_below_it_each_child_before_its_own_and_each_with_who_started_it_but_commands_only_its_children() {
    let (rig, top, [first, second], grandchild, great) = a_tree().await;

    let from_the_first = Arc::clone(&rig.fleet).list_started_sessions(at(52001)).await.expect("placed");
    let ids: Vec<&str> = from_the_first.jobs.iter().map(|one| one.summary.id.as_str()).collect();
    assert_eq!(ids, [grandchild.as_str(), great.as_str()], "a Job reads what is below it, not what is beside it");

    // Cycles in the links read once: the grandchild is said to have started the first, the great one the top.
    {
        let mut store = rig.fleet.store().lock().await;
        for (holder, target) in [(&grandchild, &first), (&great, &top)] {
            let at = rig.fleet.now().as_str().to_string();
            let link = store::KeptAttachment {
                holder: store::Holder::session(holder.as_str()),
                kind: "started_to".into(),
                manifest_id: rig.manifest.as_str().to_string(),
                target: target.as_str().into(),
                state: store::AttachmentState::Spent,
                detail: Default::default(),
                since: at.clone(),
                changed_at: at,
            };
            store.attach(&link, false).expect("kept");
        }
    }

    let read = rig.listed_children().await;
    let seen: Vec<(&str, &str)> = read.jobs.iter().map(|one| (one.summary.id.as_str(), one.started_by.as_str())).collect();
    assert_eq!(
        seen,
        [
            (first.as_str(), top.as_str()),
            (grandchild.as_str(), first.as_str()),
            (great.as_str(), grandchild.as_str()),
            (second.as_str(), top.as_str()),
        ],
        "each child followed by its own descendants, oldest first at each level"
    );

}

#[tokio::test]
async fn a_job_commands_a_grandchild_and_a_great_grandchild_as_it_commands_a_child() {
    let (rig, _top, _children, grandchild, great) = a_tree().await;

    let paused = rig.commanded(vec![command(&grandchild, StartedAct::Pause)]).await;
    assert!(paused[0].as_ref().expect("a grandchild is below it").paused);
    let resumed = rig.commanded(vec![command(&grandchild, StartedAct::Resume)]).await;
    assert!(!resumed[0].as_ref().expect("resumed").paused);

    let ended = rig.commanded(vec![ending(&grandchild, "no longer needed")]).await;
    assert_eq!(ended[0].as_ref().expect("ended").summary.state, SessionState::Ended);
    let told = ended_row(&rig, &grandchild).await;
    assert!(told.contains("ended it: no longer needed") && !told.contains("which started this job"), "{told}");

    let withdrawn = rig.commanded(vec![command(&great, StartedAct::Withdraw)]).await;
    assert_eq!(withdrawn[0].as_ref().expect("a great-grandchild is below it").summary.state, SessionState::Ended);
}

/// `message_reach`: a Job writes to any live Job, in its tree or beside it, and is refused an ended
/// Job and a Job address Fleet does not know. A caller that is no Job, and a name that is no Job's
/// address, are allowed.
#[tokio::test]
async fn a_job_may_message_any_live_job_and_is_refused_an_ended_or_unknown_one() {
    use fleet::session_host::address_of;

    let (rig, top, [_, second], grandchild, great) = a_tree().await;
    let reach_to = |from: u16, to: String| {
        let fleet = Arc::clone(&rig.fleet);
        async move {
            let caller = at(from).expect("an address");
            fleet.message_reach(caller, ipc::MessageTo { to, message: None, session_id: None }).await.expect("answered")
        }
    };
    let reach = |from: u16, to: &SessionId| reach_to(from, address_of(to.as_str()));
    let allowed = ipc::MessageReach::Allowed {};

    assert_eq!(reach(52001, &top).await, allowed, "the Job that started it");
    assert_eq!(reach(52001, &grandchild).await, allowed, "a Job it started");
    assert_eq!(reach(52001, &great).await, allowed, "a Job below one it started");
    assert_eq!(reach(52001, &second).await, allowed, "a Job beside it");
    assert_eq!(reach(52002, &second).await, allowed, "a Job in another branch of the tree");

    match reach_to(52001, String::from("s-0badc0de")).await {
        ipc::MessageReach::Refused { message } => {
            assert_eq!(message, "`SendMessage` to s-0badc0de is refused: no Job has that address. ListAgents names the live ones")
        }
        allowed => panic!("an unknown Job is refused, and was {allowed:?}"),
    }
    assert_eq!(reach_to(52001, String::from("researcher")).await, allowed, "a name that is no Job's address");
    assert_eq!(reach(59999, &second).await, allowed, "a caller that is no Job");

    rig.commanded(vec![ending(&second, "no longer needed")]).await;
    match reach(52001, &second).await {
        ipc::MessageReach::Refused { message } => assert_eq!(
            message,
            format!("`SendMessage` to {} is refused: that Job has ended", address_of(second.as_str()))
        ),
        allowed => panic!("an ended Job is refused, and was {allowed:?}"),
    }
}

#[tokio::test]
async fn the_job_map_reads_the_children_by_band_with_the_wait_between_them() {
    let rig = placing_rig();
    let parent = rig.an_agent().await;
    let held = rig.started("Held").await;
    let waiting = rig.waiting_on(&parent, "Waiting").await;
    let running = rig.started("Running").await;
    rig.begun(&running).await;

    let map = Arc::clone(&rig.fleet).get_job_map(parent.clone()).await.expect("a map");
    let seen: Vec<(&str, ipc::JobMapBand, ipc::JobMapState, Option<u32>)> =
        map.nodes.iter().map(|one| (one.id.as_str(), one.band, one.state, one.order)).collect();
    assert_eq!(
        seen,
        [
            (held.as_str(), ipc::JobMapBand::Next, ipc::JobMapState::Held, Some(1)),
            (waiting.as_str(), ipc::JobMapBand::Next, ipc::JobMapState::Queued, Some(2)),
            (running.as_str(), ipc::JobMapBand::Now, ipc::JobMapState::Working, None),
        ]
    );
    let [edge] = &map.edges[..] else { panic!("one edge: {:?}", map.edges) };
    assert_eq!((edge.from.as_str(), edge.to.as_str(), edge.condition.clone(), edge.met), (parent.as_str(), waiting.as_str(), StartCondition::PrLands, false));
    assert!(map.nodes.iter().all(|one| one.parent == parent));

    let nobody = Arc::clone(&rig.fleet).get_job_map(SessionId::carried("nobody")).await;
    assert!(matches!(nobody, Err(Refusal::NotFound(_))));
}

#[tokio::test]
async fn a_child_that_moves_tells_the_job_above_it_to_read_its_map_again() {
    let rig = placing_rig();
    let parent = rig.an_agent().await;
    let told: Arc<std::sync::Mutex<Vec<String>>> = Arc::default();
    let heard = Arc::clone(&told);
    rig.fleet.events().tap(move |event| {
        if let ipc::Event::JobMapChanged(moved) = event {
            heard.lock().unwrap().push(moved.session_id.as_str().to_string());
        }
    });
    fleet::job_map::keep_the_job_maps(Arc::clone(&rig.fleet));
    let child = rig.started("Child").await;
    rig.begun(&child).await;
    for _ in 0..500 {
        if told.lock().unwrap().iter().any(|one| one == parent.as_str()) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(told.lock().unwrap().iter().any(|one| one == parent.as_str()), "the parent was told: {:?}", told.lock().unwrap());
    assert!(!told.lock().unwrap().iter().any(|one| one == child.as_str()), "the child started nothing, so its own map did not move");
}

// ---- Waits on several Jobs, places and the queue ----------------------------------------------------------------

/// A child that begins at once, the project's word being `at_once`.
async fn running(rig: &Rig, title: &str) -> SessionId {
    rig.agents_start("at_once");
    rig.started(title).await
}

/// A child held on its start card.
async fn on_a_card(rig: &Rig, title: &str) -> SessionId {
    rig.agents_start("ask_me");
    rig.started(title).await
}

/// A child that begins by itself once every Job in `on` holds its condition: each `Ends`, and the first is `after`.
async fn begins_after(rig: &Rig, title: &str, on: &[&SessionId]) -> SessionId {
    rig.agents_start("at_once");
    let mut waits = on.iter().map(|one| StartAfter { session: (*one).clone(), condition: StartCondition::Ends, base: StartBase::Main, needs: String::new() });
    let mut start = begins(rig, title, "Read crates/reader.");
    start.after = waits.next();
    start.also_after = waits.collect();
    Arc::clone(&rig.fleet).start_another_session(caller(), start).await.expect("made to wait").session_id
}

async fn ended(rig: &Rig, id: &SessionId) {
    rig.fleet.closed_and_parked(CloseSession { session_id: id.clone() }).await.expect("closed");
}

/// Time for the watcher to act on what it was told, for a thing that must not have happened.
async fn settled() {
    tokio::time::sleep(Duration::from_millis(400)).await;
}

async fn the_map(rig: &Rig, parent: &SessionId) -> ipc::JobMap {
    Arc::clone(&rig.fleet).get_job_map(parent.clone()).await.expect("a map")
}

async fn state_of(rig: &Rig, parent: &SessionId, id: &SessionId) -> ipc::JobMapState {
    the_map(rig, parent).await.nodes.iter().find(|one| one.id == id.as_str()).expect("a node").state
}

fn watching(rig: &Rig) {
    fleet::after_following::keep_the_waiting(Arc::clone(&rig.fleet));
}

#[tokio::test]
async fn a_job_that_waits_on_two_jobs_begins_only_when_both_hold() {
    let rig = placing_rig();
    watching(&rig);
    let parent = rig.an_agent().await;
    let one = on_a_card(&rig, "One").await;
    let two = on_a_card(&rig, "Two").await;
    let both = begins_after(&rig, "Both", &[&one, &two]).await;
    let up = rig.stand_in.starts().len();

    let record = rig.record(&both).await;
    assert_eq!(record.waits.as_ref().map(|wait| wait.on.id.clone()), Some(one.clone()), "the first wait is `after`");
    assert_eq!(record.also_waits.iter().map(|wait| wait.on.id.clone()).collect::<Vec<_>>(), vec![two.clone()]);
    let edges = the_map(&rig, &parent).await.edges;
    assert_eq!(edges.iter().filter(|edge| edge.to == both.as_str()).map(|edge| (edge.from.clone(), edge.met)).collect::<Vec<_>>(), vec![(one.clone(), false), (two.clone(), false)], "an edge for each wait");

    ended(&rig, &one).await;
    settled().await;
    let record = rig.record(&both).await;
    assert!(record.waits.is_some() && rig.stand_in.starts().len() == up, "one holds, so it still waits");
    let edges = the_map(&rig, &parent).await.edges;
    assert_eq!(edges.iter().filter(|edge| edge.to == both.as_str()).map(|edge| edge.met).collect::<Vec<_>>(), vec![true, false]);

    ended(&rig, &two).await;
    eventually(|| async { rig.record(&both).await.waits.is_none() && rig.stand_in.starts().len() == up + 1 }).await;
}

#[tokio::test]
async fn a_start_naming_one_job_twice_is_refused_and_leaves_no_job() {
    let rig = placing_rig();
    rig.an_agent().await;
    let one = on_a_card(&rig, "One").await;
    rig.agents_start("at_once");
    let mut start = begins(&rig, "Twice", "Read crates/reader.");
    let wait = StartAfter { session: one.clone(), condition: StartCondition::Ends, base: StartBase::Main, needs: String::new() };
    start.after = Some(wait.clone());
    start.also_after = vec![StartAfter { condition: StartCondition::PrLands, ..wait }];
    let refused = Arc::clone(&rig.fleet).start_another_session(caller(), start).await.expect_err("refused");
    assert_eq!(refused.error().code, "fleet.wait_twice");
    assert_eq!(rig.listed_children().await.jobs.len(), 1, "only One is below the parent");
}

#[tokio::test]
async fn a_parent_changes_the_waits_of_a_child_to_several_and_a_single_condition_is_refused_for_them() {
    let rig = placing_rig();
    rig.an_agent().await;
    let one = on_a_card(&rig, "One").await;
    let two = on_a_card(&rig, "Two").await;
    let waiting = begins_after(&rig, "Waits", &[&one]).await;

    let waits = vec![
        StartAfter { session: one.clone(), condition: StartCondition::Ends, base: StartBase::Main, needs: String::new() },
        StartAfter { session: two.clone(), condition: StartCondition::PrLands, base: StartBase::Branch, needs: String::new() },
    ];
    let answers = rig.commanded(vec![StartedCommand { waits, ..command(&waiting, StartedAct::Change) }]).await;
    let child = answers[0].as_ref().expect("changed");
    assert_eq!(child.waits.as_ref().map(|wait| wait.on.id.clone()), Some(one.clone()));
    assert_eq!(child.also_waits.len(), 1);
    assert_eq!((child.also_waits[0].on.id.clone(), child.also_waits[0].condition.clone(), child.also_waits[0].base), (two.clone(), StartCondition::PrLands, StartBase::Branch));

    let single = StartedCommand { condition: Some(StartCondition::Ends), ..command(&waiting, StartedAct::Change) };
    let answers = rig.commanded(vec![single]).await;
    assert!(code(&answers[0]).contains("fleet.wait_which"), "{}", code(&answers[0]));

    let back = vec![StartAfter { session: two.clone(), condition: StartCondition::Ends, base: StartBase::Main, needs: String::new() }];
    let answers = rig.commanded(vec![StartedCommand { waits: back, ..command(&waiting, StartedAct::Change) }]).await;
    let child = answers[0].as_ref().expect("changed again");
    assert_eq!((child.waits.as_ref().map(|wait| wait.on.id.clone()), child.also_waits.len()), (Some(two.clone()), 0), "the new set replaces the old");
}

#[tokio::test]
async fn the_cap_holds_a_third_job_as_queued_and_begins_it_when_a_place_frees() {
    let rig = placing_rig();
    watching(&rig);
    let parent = rig.an_agent().await;
    let first = running(&rig, "First").await;
    let second = running(&rig, "Second").await;
    let gate = on_a_card(&rig, "Gate").await;
    let third = begins_after(&rig, "Third", &[&gate]).await;
    // The two that run have their processes up (and the parent's is the first) before the count is taken.
    eventually(|| async { rig.stand_in.starts().len() >= 3 }).await;
    let up = rig.stand_in.starts().len();
    assert_eq!(the_map(&rig, &parent).await.places, 2, "the machine's number, until the parent sets its own");
    assert_eq!(state_of(&rig, &parent, &first).await, ipc::JobMapState::Working, "the first holds a place");
    assert_eq!(state_of(&rig, &parent, &second).await, ipc::JobMapState::Working, "the second holds a place");

    ended(&rig, &gate).await;
    settled().await;
    let queued = rig.record(&third).await;
    assert!(queued.waits.is_some(), "its wait holds while the two places are taken: {queued:?}");
    assert_eq!(rig.stand_in.starts().len(), up, "and no process was started for it");
    assert_eq!(state_of(&rig, &parent, &third).await, ipc::JobMapState::Queued);
    let edges = the_map(&rig, &parent).await.edges;
    assert!(edges.iter().any(|edge| edge.to == third.as_str() && edge.met), "its wait is met and it is still queued: {edges:?}");

    ended(&rig, &first).await;
    eventually(|| async { rig.record(&third).await.waits.is_none() && rig.stand_in.starts().len() == up + 1 }).await;
    assert_eq!(state_of(&rig, &parent, &third).await, ipc::JobMapState::Working);
    assert_eq!(state_of(&rig, &parent, &second).await, ipc::JobMapState::Working);
}

#[tokio::test]
async fn queued_jobs_begin_in_the_order_they_were_started_and_the_map_numbers_them_so() {
    let rig = placing_rig();
    watching(&rig);
    let parent = rig.an_agent().await;
    ipc_places(&rig, Some(&parent), 1).await.expect("one place");
    let runner = running(&rig, "Runner").await;
    eventually(|| async { rig.stand_in.starts().len() >= 2 }).await;
    let gate = on_a_card(&rig, "Gate").await;
    let early = begins_after(&rig, "Early", &[&gate]).await;
    let late = begins_after(&rig, "Late", &[&gate]).await;
    ended(&rig, &gate).await;
    settled().await;

    let map = the_map(&rig, &parent).await;
    let order: Vec<(String, Option<u32>)> = map.nodes.iter().filter(|one| one.band == ipc::JobMapBand::Next).map(|one| (one.id.clone(), one.order)).collect();
    assert_eq!(order, vec![(early.as_str().to_string(), Some(1)), (late.as_str().to_string(), Some(2))]);

    let up = rig.stand_in.starts().len();
    ended(&rig, &runner).await;
    eventually(|| async { rig.record(&early).await.waits.is_none() }).await;
    settled().await;
    assert!(rig.record(&late).await.waits.is_some(), "one place frees one Job, and the first started is it");
    assert_eq!(rig.stand_in.starts().len(), up + 1);
}

#[tokio::test]
async fn a_job_held_on_its_start_card_takes_no_place() {
    let rig = placing_rig();
    watching(&rig);
    let parent = rig.an_agent().await;
    ipc_places(&rig, Some(&parent), 1).await.expect("one place");
    let card = on_a_card(&rig, "Card").await;
    let gate = on_a_card(&rig, "Gate").await;
    let waiting = begins_after(&rig, "Waiting", &[&gate]).await;

    ended(&rig, &gate).await;
    eventually(|| async { rig.record(&waiting).await.waits.is_none() }).await;
    assert_eq!(state_of(&rig, &parent, &card).await, ipc::JobMapState::Held, "the card is still there, and the one place was free");
}

async fn ipc_places(rig: &Rig, session: Option<&SessionId>, places: u8) -> Result<ipc::PlacesChanged, Refusal> {
    Arc::clone(&rig.fleet).change_places(None, ChangePlaces { session_id: session.cloned(), places }).await
}

#[tokio::test]
async fn a_parent_sets_its_own_places_and_the_map_reads_them_and_a_queued_job_begins_on_a_raise() {
    let rig = placing_rig();
    watching(&rig);
    let parent = rig.an_agent().await;
    let moved: Arc<std::sync::Mutex<Vec<String>>> = Arc::default();
    let heard = Arc::clone(&moved);
    rig.fleet.events().tap(move |event| {
        if let ipc::Event::JobMapChanged(one) = event {
            heard.lock().unwrap().push(one.session_id.as_str().to_string());
        }
    });
    let _first = running(&rig, "First").await;
    let _second = running(&rig, "Second").await;
    let gate = on_a_card(&rig, "Gate").await;
    let third = begins_after(&rig, "Third", &[&gate]).await;
    ended(&rig, &gate).await;
    settled().await;
    assert!(rig.record(&third).await.waits.is_some(), "queued behind two");

    let changed = ipc_places(&rig, Some(&parent), 3).await.expect("the person sets it");
    assert_eq!((changed.session_id.clone(), changed.places), (parent.clone(), 3));
    assert_eq!(the_map(&rig, &parent).await.places, 3);
    assert!(moved.lock().unwrap().iter().any(|one| one == parent.as_str()), "job_map.changed went out for the parent");
    eventually(|| async { rig.record(&third).await.waits.is_none() }).await;

    let own = Arc::clone(&rig.fleet).change_places(caller(), ChangePlaces { session_id: None, places: 1 }).await.expect("its agent sets its own");
    assert_eq!((own.session_id, own.places), (parent.clone(), 1));
    assert_eq!(the_map(&rig, &parent).await.places, 1);

    let other = Arc::clone(&rig.fleet).change_places(caller(), ChangePlaces { session_id: Some(SessionId::carried("another")), places: 1 }).await.expect_err("not its own");
    assert_eq!(other.error().code, "fleet.places_not_yours");
    for out in [0, 9] {
        let refused = ipc_places(&rig, Some(&parent), out).await.expect_err("out of range");
        assert_eq!(refused.error().code, "fleet.places_out_of_range", "{out}");
    }
    let unnamed = ipc_places(&rig, None, 2).await.expect_err("names no Job");
    assert_eq!(unnamed.error().code, "fleet.places_unplaced");
    assert!(matches!(ipc_places(&rig, Some(&SessionId::carried("nobody")), 2).await, Err(Refusal::NotFound(_))));
}

#[tokio::test]
async fn a_parent_cannot_finish_up_while_a_job_below_it_runs_and_its_claim_names_the_job() {
    let rig = placing_rig();
    fleet::lifecycles::keep_the_lifecycles(Arc::clone(&rig.fleet));
    let parent = rig.an_agent().await;
    let child = on_a_card(&rig, "Child").await;
    rig.begun(&child).await;
    let finish = |rig: &Rig| {
        let fleet = Arc::clone(&rig.fleet);
        let parent = parent.clone();
        async move { fleet.finish_up(None, FinishUp { session_id: Some(parent) }).await }
    };

    let refused = finish(&rig).await.expect_err("the child runs");
    assert_eq!(refused.error().code, fleet::lifecycles::ending::IN_FLIGHT);
    // Its claim is taken all the same, the child a row of it (owner, 1 Dec 2026).
    rig.fleet.all_done(None, AllDone { session_id: Some(parent.clone()), summary: None, sign_off: None }).await.expect("the claim is taken");
    let claim = fleet_support::done_claims::claim(&rig.fleet, &parent).await.expect("a claim");
    assert!(fleet_support::done_claims::rows(&claim, ipc::OpenFactKind::Job).iter().any(|row| row.starts_with("Child")), "{claim:?}");

    ended(&rig, &child).await;
    eventually(|| async { finish(&rig).await.is_ok() }).await;
}

/// What reaches a parent of its child's end is `linked_following`'s word, once. Nothing is added to it.
#[tokio::test]
async fn the_parent_is_told_once_when_a_child_ends_and_by_nothing_else() {
    let rig = placing_rig();
    watching(&rig);
    fleet::linked_following::keep_the_linked(Arc::clone(&rig.fleet));
    let parent = rig.an_agent().await;
    let child = running(&rig, "Reader").await;
    Arc::clone(&rig.fleet).close_session(CloseSession { session_id: child.clone() }).await.expect("closed");

    assert_eq!(rig.linked_rows(&parent, 1).await, [(child.as_str().to_string(), ipc::LinkedEvent::Done)]);
    settled().await;
    assert_eq!(rig.linked_rows(&parent, 1).await.len(), 1, "one row, and the queue and the places added none");
}

// ---- A start with no wait queues behind the places, and every Job below a parent holds it ------------------------

#[tokio::test]
async fn a_job_started_with_no_wait_queues_while_every_place_is_taken_and_begins_in_start_order() {
    let rig = placing_rig();
    watching(&rig);
    let parent = rig.an_agent().await;
    ipc_places(&rig, Some(&parent), 1).await.expect("one place");
    let runner = running(&rig, "Runner").await;
    eventually(|| async { rig.stand_in.starts().len() >= 2 }).await;
    let up = rig.stand_in.starts().len();

    let early = rig.started("Early").await;
    let late = rig.started("Late").await;
    settled().await;
    for id in [&early, &late] {
        let record = rig.record(id).await;
        assert!(record.queued_for_place && record.waits.is_none(), "no place is free, and it waits on no Job: {}", id.as_str());
        assert_eq!(state_of(&rig, &parent, id).await, ipc::JobMapState::Queued);
    }
    assert_eq!(rig.stand_in.starts().len(), up, "no process was started for either");
    let order: Vec<(String, Option<u32>)> =
        the_map(&rig, &parent).await.nodes.iter().filter(|one| one.band == ipc::JobMapBand::Next).map(|one| (one.id.clone(), one.order)).collect();
    assert_eq!(order, vec![(early.as_str().to_string(), Some(1)), (late.as_str().to_string(), Some(2))]);

    ended(&rig, &runner).await;
    eventually(|| async { !rig.record(&early).await.queued_for_place && rig.stand_in.starts().len() == up + 1 }).await;
    settled().await;
    assert!(rig.record(&late).await.queued_for_place, "one place frees one Job, and the first started is it");
    assert_eq!(state_of(&rig, &parent, &early).await, ipc::JobMapState::Working);
    assert_eq!(rig.stand_in.starts().len(), up + 1);
}

#[tokio::test]
async fn a_queued_job_with_no_wait_is_withdrawn_and_never_begins() {
    let rig = placing_rig();
    watching(&rig);
    let parent = rig.an_agent().await;
    ipc_places(&rig, Some(&parent), 1).await.expect("one place");
    let runner = running(&rig, "Runner").await;
    eventually(|| async { rig.stand_in.starts().len() >= 2 }).await;
    let up = rig.stand_in.starts().len();
    let queued = rig.started("Queued").await;
    settled().await;

    let answers = rig.commanded(vec![command(&queued, StartedAct::Withdraw)]).await;
    assert!(answers[0].is_ok(), "it has not begun, so it is withdrawn: {:?}", answers[0].as_ref().err().map(|why| why.error().code.clone()));
    assert_eq!(rig.record(&queued).await.state, SessionState::Ended);

    ended(&rig, &runner).await;
    settled().await;
    assert_eq!(rig.stand_in.starts().len(), up, "the place that freed began nothing");
}

#[tokio::test]
async fn every_job_below_a_parent_that_has_not_ended_holds_its_finish_up_and_is_a_row_of_its_claim_whether_queued_waiting_on_a_card_or_paused() {
    let rig = placing_rig();
    watching(&rig);
    fleet::lifecycles::keep_the_lifecycles(Arc::clone(&rig.fleet));
    let parent = rig.an_agent().await;
    ipc_places(&rig, Some(&parent), 1).await.expect("one place");
    let runner = running(&rig, "Runner").await;
    eventually(|| async { rig.stand_in.starts().len() >= 2 }).await;
    let queued = rig.started("Queued").await;
    let card = on_a_card(&rig, "Card").await;
    let gate = on_a_card(&rig, "Gate").await;
    let waiting = begins_after(&rig, "Waiting", &[&gate]).await;
    let answers = rig.commanded(vec![command(&runner, StartedAct::Pause)]).await;
    assert!(answers[0].is_ok(), "paused");

    let done = || {
        let fleet = Arc::clone(&rig.fleet);
        let parent = parent.clone();
        async move { fleet.finish_up(None, FinishUp { session_id: Some(parent) }).await }
    };
    eventually(|| async {
        let store = rig.fleet.store().lock().await;
        let held = rig.fleet.lifecycles_flying(&store, parent.as_str());
        ["Runner", "Queued", "Card", "Gate", "Waiting"].iter().all(|title| held.iter().any(|one| one.label == *title))
    })
    .await;
    let refused = done().await.expect_err("five Jobs below it have not ended");
    assert_eq!(refused.error().code, fleet::lifecycles::ending::IN_FLIGHT);
    for title in ["Runner", "Queued", "Card", "Gate", "Waiting"] {
        assert!(refused.error().message.contains(&format!("- {title} is ")), "{title} holds it: {}", refused.error().message);
    }
    // The parent's claim is taken, each Job below it a row.
    rig.fleet.all_done(None, AllDone { session_id: Some(parent.clone()), summary: None, sign_off: None }).await.expect("the claim is taken");
    let claim = fleet_support::done_claims::claim(&rig.fleet, &parent).await.expect("a claim");
    let jobs = fleet_support::done_claims::rows(&claim, ipc::OpenFactKind::Job);
    for title in ["Runner", "Queued", "Card", "Gate", "Waiting"] {
        assert!(jobs.iter().any(|row| row.starts_with(title)), "{title} is a row: {jobs:?}");
    }

    // Each is ended in turn, and the parent is held until the last.
    for (at, id) in [&runner, &queued, &waiting, &card, &gate].into_iter().enumerate() {
        assert!(done().await.is_err(), "still held with {} below it", 5 - at);
        ended(&rig, id).await;
        settled().await;
    }
    eventually(|| async { done().await.is_ok() }).await;
}

#[tokio::test]
async fn a_kits_number_sets_the_places_below_a_job_and_its_own_beats_it() {
    let rig = placing_rig();
    let parent = rig.an_agent().await;
    rig.agents_start("at_once");
    rig.kit_says("version: 1\nvalues:\n  agent_starts: at_once\n  jobs_at_once: 1\n");
    assert_eq!(the_map(&rig, &parent).await.places, 1, "Kit's number, over the machine's two");

    ipc_places(&rig, Some(&parent), 3).await.expect("its own");
    assert_eq!(the_map(&rig, &parent).await.places, 3, "the Job's own is read ahead of Kit's");
}

/// An item the agent of `id` raises for the person, with `options`, asking for his approval where `approves`.
async fn raised(rig: &Rig, id: &SessionId, items: &[(&str, bool, &[&str])]) {
    let items = items
        .iter()
        .map(|(item, approves, options)| WaitingInput {
            id: (*item).into(),
            text: format!("Settle {item}?"),
            act: None,
            options: options.iter().map(|label| WaitingOption { label: (*label).into(), description: None, picture: None }).collect(),
            approves: *approves,
            steps: Vec::new(),
            artifact: None,
            read: None,
            about_jobs: Vec::new(),
            area: None,
        })
        .collect();
    rig.fleet.waiting_for(None, SetWaitingFor { session_id: Some(id.clone()), items }).await.expect("raised");
}

#[tokio::test]
async fn a_job_starts_a_held_job_below_it_as_the_press_on_its_start_card_does() {
    let (rig, _top, _children, _grandchild, great) = a_tree().await;
    assert!(rig.items(&great).await.iter().any(|one| one.starts_with("unsent:")), "it waits on its start card");
    let before = rig.stand_in.starts().len();

    let answers = rig.commanded(vec![command(&great, StartedAct::Start)]).await;
    answers[0].as_ref().expect("started");

    // A press while its request is still being read is queued, and the Job begins when the reading ends.
    for _ in 0..500 {
        if rig.stand_in.starts().len() > before {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(rig.stand_in.starts().len() > before, "its agent ran");
    assert!(rig.record(&great).await.hosted.expect("hosted").start.is_none(), "the hold is lifted");
    let again = rig.commanded(vec![command(&great, StartedAct::Start)]).await;
    assert!(code(&again[0]).contains("fleet.session_waiting_unheld"), "a Job that began is settled already: {}", code(&again[0]));
}

#[tokio::test]
async fn a_job_stops_the_turn_of_a_job_below_it_and_the_job_stays_live() {
    let (rig, _top, _children, grandchild, _great) = a_tree().await;

    let answers = rig.commanded(vec![command(&grandchild, StartedAct::Stop)]).await;

    assert_eq!(answers[0].as_ref().expect("stopped").summary.state, SessionState::Live);
    let hosted = rig.record(&grandchild).await.hosted.expect("hosted");
    assert_eq!(hosted.turn, SessionTurn::Idle, "its turn is stopped");
    assert!(rig.record(&grandchild).await.state == SessionState::Live);
}

#[tokio::test]
async fn a_job_sets_the_model_effort_and_workflow_of_a_job_it_started_and_refuses_what_is_unknown() {
    let rig = fleet_support::agent_starts::rig_on_the_rail();
    let parent = rig.an_agent().await;
    let child = rig.started("Child").await;
    let model = rig.fleet.models_on().into_iter().next().expect("a model is on");
    let set = |one: StartedCommand| StartedCommand { session_id: child.clone(), ..one };

    let answers = rig
        .commanded(vec![set(StartedCommand { model: Some(model.clone()), effort: Some("high".into()), ..command(&child, StartedAct::Set) })])
        .await;
    answers[0].as_ref().expect("set");
    let hosted = rig.record(&child).await.hosted.expect("hosted");
    assert_eq!((hosted.model.as_deref(), hosted.effort.as_deref()), (Some(model.as_str()), Some("high")));

    // One at a time leaves the other as it was, and an empty string clears a pick.
    rig.commanded(vec![set(StartedCommand { effort: Some(String::new()), ..command(&child, StartedAct::Set) })]).await[0].as_ref().expect("cleared");
    let hosted = rig.record(&child).await.hosted.expect("hosted");
    assert_eq!((hosted.model.as_deref(), hosted.effort.as_deref()), (Some(model.as_str()), None));

    let cleared = rig.commanded(vec![set(StartedCommand { workflow: Some(String::new()), ..command(&child, StartedAct::Set) })]).await;
    cleared[0].as_ref().expect("workflow cleared");
    assert_eq!(rig.record(&child).await.workflow, None, "a custom Job");
    rig.commanded(vec![set(StartedCommand { workflow: Some("rail".into()), ..command(&child, StartedAct::Set) })]).await[0].as_ref().expect("workflow set");
    assert_eq!(rig.record(&child).await.workflow.as_deref(), Some("rail"));
    // The change reads as the parent's on the timeline, never as the person's.
    rig.fleet.timeline().settled().await;
    let events = rig.fleet.fleet_timeline(ipc::TimelineAsk::default()).await.expect("a timeline").events;
    let marks: Vec<Option<String>> = events.into_iter().filter(|one| one.kind.as_wire() == "session.workflow").map(|one| one.detail).collect();
    let by_parent = Some(format!("by Job \"The agent\" ({})", parent.as_str()));
    assert!(!marks.is_empty() && marks.iter().all(|one| *one == by_parent), "{marks:?}");

    for (refused, said) in [
        (StartedCommand { model: Some("no-such-model".into()), ..command(&child, StartedAct::Set) }, "fleet.started_unknown_model"),
        (StartedCommand { effort: Some("wild".into()), ..command(&child, StartedAct::Set) }, "fleet.started_unknown_effort"),
        (StartedCommand { workflow: Some("no-such-workflow".into()), ..command(&child, StartedAct::Set) }, "fleet.session_workflow_not_held"),
        (command(&child, StartedAct::Set), "fleet.started_needs_set"),
    ] {
        let answers = rig.commanded(vec![refused]).await;
        assert!(code(&answers[0]).contains(said), "{said}: {}", code(&answers[0]));
    }
    let hosted = rig.record(&child).await.hosted.expect("hosted");
    assert_eq!(hosted.model.as_deref(), Some(model.as_str()), "a refusal changed nothing");
}

#[tokio::test]
async fn a_job_answers_a_question_a_job_below_it_asks_and_the_answer_is_marked_as_its_own() {
    let (rig, top, _children, grandchild, _great) = a_tree().await;
    raised(&rig, &grandchild, &[("which", false, &["Left", "Right"]), ("other", false, &["Yes", "No"])]).await;
    assert!(rig.held_above(&grandchild).await.contains(&"which".to_string()), "it waits on the Job above first");

    let answers = rig.commanded(vec![StartedCommand { item_id: Some("which".into()), choice: Some(1), ..command(&grandchild, StartedAct::Answer) }]).await;

    let done = answers[0].as_ref().expect("answered");
    assert!(!done.waiting_for.iter().chain(&done.with_parent).any(|one| one.id == "which"), "it is settled as if he had answered: {:?}", done.with_parent);
    let record = rig.record(&grandchild).await;
    let [kept] = &record.answers[..] else { panic!("one answer kept: {:?}", record.answers) };
    assert_eq!((kept.item.as_str(), kept.how, kept.pick.as_deref()), ("which", AnswerHow::Picked, Some("Right")));
    assert_eq!(kept.by_job.as_ref(), Some(&top), "marked as the Job above's");
    let told = rig.sent_to(rig.stand_in.starts().len() - 1).join("\n");
    assert!(told.contains("Right") && told.contains("answered this, not the person"), "{told}");

    // His own answer to another item is kept as before, with no Job named.
    let said = AnswerWaiting { session_id: grandchild.clone(), item_id: "other".into(), choice: Some(0), text: None, mode: None, fixed: None, extras: Default::default() };
    Arc::clone(&rig.fleet).answer_waiting(said).await.expect("his answer");
    let record = rig.record(&grandchild).await;
    let his = record.answers.iter().find(|one| one.item == "other").expect("kept");
    assert_eq!(his.by_job, None, "his answers carry no Job");
}

#[tokio::test]
async fn a_job_answers_in_words_under_either_name_and_the_refusal_names_what_it_reads() {
    let (rig, _top, _children, grandchild, _great) = a_tree().await;
    raised(&rig, &grandchild, &[("first", false, &["Yes", "No"]), ("second", false, &["Yes", "No"]), ("third", false, &["Yes", "No"])]).await;
    let body = |item: &str, field: &str| {
        format!(r#"{{"commands":[{{"session_id":"{}","act":"answer","item_id":"{item}","{field}":"No, keep it."}}]}}"#, grandchild.as_str())
    };

    for (item, field) in [("first", "words"), ("second", "text")] {
        let sent = ipc::decode::<StartedCommands>("commands", body(item, field).as_bytes()).expect("decodes");
        let answers = rig.commanded(sent.commands).await;
        let done = answers[0].as_ref().unwrap_or_else(|_| panic!("`{field}` answers: {}", code(&answers[0])));
        assert!(!done.waiting_for.iter().chain(&done.with_parent).any(|one| one.id == item), "`{field}` settled {item}");
        let record = rig.record(&grandchild).await;
        let kept = record.answers.iter().find(|one| one.item == item).expect("kept");
        assert_eq!(kept.words.as_deref(), Some("No, keep it."), "the words are kept under `{field}`");
    }

    let refused = rig.commanded(vec![StartedCommand { item_id: Some("third".into()), ..command(&grandchild, StartedAct::Answer) }]).await;
    let said = code(&refused[0]);
    assert!(said.contains("`choice`") && said.contains("`words`"), "the refusal names the fields it reads: {said}");
}

#[tokio::test]
async fn a_job_approves_what_a_job_below_it_raised_for_his_approval_and_only_that() {
    let (rig, top, _children, grandchild, great) = a_tree().await;
    raised(&rig, &grandchild, &[("design", true, &[]), ("plain", false, &["Yes", "No"])]).await;

    let answers = rig.commanded(vec![StartedCommand { item_id: Some("design".into()), ..command(&grandchild, StartedAct::Approve) }]).await;

    let done = answers[0].as_ref().expect("approved");
    assert!(!done.waiting_for.iter().any(|one| one.id == "design"), "it leaves Needs you");
    let record = rig.record(&grandchild).await;
    let kept = record.answers.iter().find(|one| one.item == "design").expect("kept");
    assert_eq!((kept.how, kept.by_job.as_ref()), (AnswerHow::Approved, Some(&top)));

    for (refused, said) in [
        (StartedCommand { item_id: Some("plain".into()), ..command(&grandchild, StartedAct::Approve) }, "fleet.started_not_approvable"),
        (command(&grandchild, StartedAct::Approve), "fleet.started_needs_item"),
        (StartedCommand { item_id: Some("plain".into()), ..command(&grandchild, StartedAct::Answer) }, "fleet.started_needs_answer"),
        // A Fleet card, here the start card of the held Job below, stays the person's.
        (StartedCommand { item_id: Some(format!("unsent:{}", great.as_str())), choice: Some(0), ..command(&great, StartedAct::Answer) }, "fleet.started_not_answerable"),
    ] {
        let answers = rig.commanded(vec![refused]).await;
        assert!(code(&answers[0]).contains(said), "{said}: {}", code(&answers[0]));
    }
    assert!(rig.held_above(&grandchild).await.contains(&"plain".to_string()), "nothing else was settled");
}

#[tokio::test]
async fn a_job_outside_the_tree_is_refused_start_stop_set_answer_and_approve() {
    let (rig, top, [_first, second], _grandchild, _great) = a_tree().await;
    raised(&rig, &second, &[("design", true, &[])]).await;
    // The first child is placed by its own connection: its sibling and its parent are outside its tree.
    for outside in [&second, &top] {
        for refused in [
            command(outside, StartedAct::Start),
            command(outside, StartedAct::Stop),
            StartedCommand { model: Some("any".into()), ..command(outside, StartedAct::Set) },
            StartedCommand { item_id: Some("design".into()), choice: Some(0), ..command(outside, StartedAct::Answer) },
            StartedCommand { item_id: Some("design".into()), ..command(outside, StartedAct::Approve) },
        ] {
            let act = refused.act;
            let answers = Arc::clone(&rig.fleet).command_started_sessions(at(52001), vec![refused]).await.expect("placed");
            assert!(code(&answers[0]).contains("fleet.started_not_yours"), "{act:?} on {}: {}", outside.as_str(), code(&answers[0]));
        }
    }
    assert!(rig.held_above(&second).await.contains(&"design".to_string()), "nothing was settled");
    assert!(rig.record(&second).await.answers.is_empty());
}

/// 6 Dec 2026 (armada-2xys): a started Job asked a question, which waits on the Job above it first, and ended its turn.
/// Fleet read it as having asked nothing, owed it a word and marked it Stopped while its question waited.
#[tokio::test]
async fn a_job_whose_only_ask_waits_on_the_job_above_is_never_read_as_stopped() {
    let rig = placing_rig();
    let _parent = rig.an_agent().await;
    let child = rig.started("Child").await;
    let index = rig.begun(&child).await;
    let which = WaitingInput { id: "which".into(), text: "Settle which?".into(), act: None, options: Vec::new(), approves: false, steps: Vec::new(), artifact: None, read: None, about_jobs: Vec::new(), area: None };
    rig.fleet.waiting_for(None, SetWaitingFor { session_id: Some(child.clone()), items: vec![which] }).await.expect("raised");
    assert_eq!(rig.held_above(&child).await, ["which"], "the question waits on the Job above");
    rig.stand_in.finishes(index, "Asked the Job above.");
    eventually(|| async { rig.record(&child).await.hosted.expect("hosted").turn == SessionTurn::Idle }).await;
    let long_ago = fleet::clock::rfc3339_utc(rig.fleet.now().epoch_millis().unwrap() - 120_000);
    {
        let mut store = rig.fleet.store().lock().await;
        let mut row = store.session(child.as_str()).unwrap().expect("a row");
        row.last_turn_at = Some(long_ago.clone());
        store.keep_session(&row).unwrap();
    }

    let row = rig.record(&child).await;
    assert!(row.stop_told_by.is_none(), "its question waits: no word is owed");
    rig.fleet.hosts().stops_owed().noted(child.as_str(), Some((&long_ago, 0)));
    rig.fleet.stops_told().await;
    let nudged = rig.rows(&child).await.iter().filter(|row| matches!(row, SessionRow::Message { notice: Some(word), .. } if word == "stop_nudge")).count();
    assert_eq!(nudged, 0, "never nudged");
    assert!(rig.record(&child).await.stopped.is_none(), "never Stopped");
}

#[tokio::test]
async fn what_a_job_below_asks_waits_on_the_job_above_and_never_reaches_his_needs_you_until_it_is_passed_up() {
    let (rig, _top, _children, grandchild, _great) = a_tree().await;
    let run = WaitingInput {
        id: "restart".into(),
        text: "Restart Fleet?".into(),
        act: Some(ipc::WaitingAct { kind: ipc::WaitingActKind::Run, target: "scripts/restart".into(), on: None }),
        options: Vec::new(),
        approves: false,
        steps: Vec::new(),
        artifact: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
    };
    let which = WaitingInput { act: None, id: "which".into(), text: "Settle which?".into(), ..run.clone() };
    rig.fleet.waiting_for(None, SetWaitingFor { session_id: Some(grandchild.clone()), items: vec![which.clone()] }).await.expect("raised");
    let lamp = rig.record(&grandchild).await.mark.map(|mark| mark.lamp);
    assert_ne!(lamp, Some(ipc::JobLamp::Needs), "a Job whose only ask is held does not read as needing him");
    rig.fleet.waiting_for(None, SetWaitingFor { session_id: Some(grandchild.clone()), items: vec![which, run] }).await.expect("raised");

    assert_eq!(rig.held_above(&grandchild).await, ["which"], "a question waits on the Job above first");
    let his = rig.items(&grandchild).await;
    assert!(his.contains(&"restart".to_string()) && !his.contains(&"which".to_string()), "a command only he can run is his at once: {his:?}");
    let needs = rig.fleet.needs_you_read(None, Some(grandchild.clone())).await.expect("read");
    let rows: Vec<String> = needs.sections.iter().flat_map(|one| one.rows.iter().map(|row| row.id.clone())).collect();
    assert!(rows.contains(&"restart".to_string()) && !rows.contains(&"which".to_string()), "the held question is no row of his Needs you: {rows:?}");
    let listed = rig.listed_children().await;
    let job = listed.jobs.iter().find(|one| one.summary.id == grandchild).expect("listed");
    assert!(job.with_parent.iter().any(|one| one.id == "which"), "the Job above reads it: {:?}", job.with_parent);

    let passed = rig.commanded(vec![StartedCommand { item_id: Some("which".into()), ..command(&grandchild, StartedAct::PassUp) }]).await;
    let done = passed[0].as_ref().expect("passed up");
    assert!(done.with_parent.is_empty(), "{:?}", done.with_parent);
    assert!(rig.items(&grandchild).await.contains(&"which".to_string()), "the same item waits on him, on its own row");
    // Raised again, it stays his: the pass is kept.
    let again = WaitingInput { id: "which".into(), text: "Settle which?".into(), act: None, options: Vec::new(), approves: false, steps: Vec::new(), artifact: None, read: None, about_jobs: Vec::new(), area: None };
    rig.fleet.waiting_for(None, SetWaitingFor { session_id: Some(grandchild.clone()), items: vec![again] }).await.expect("raised again");
    assert!(rig.items(&grandchild).await.contains(&"which".to_string()));
    assert!(rig.held_above(&grandchild).await.is_empty());

    for (refused, said) in [
        (StartedCommand { item_id: Some("which".into()), ..command(&grandchild, StartedAct::PassUp) }, "fleet.started_not_held"),
        (command(&grandchild, StartedAct::PassUp), "fleet.started_needs_item"),
    ] {
        let answers = rig.commanded(vec![refused]).await;
        assert!(code(&answers[0]).contains(said), "{said}: {}", code(&answers[0]));
    }
}

#[tokio::test]
async fn a_job_approves_the_plan_of_a_job_below_it_and_the_plan_gate_closes_marked_as_its_own() {
    let (rig, top, _children, grandchild, _great) = a_tree().await;
    rig.fleet.record_plan(None, fleet_support::session_plan::first(&grandchild), false).await.expect("recorded");
    assert!(rig.held_above(&grandchild).await.contains(&"plan:1".to_string()), "its plan waits on the Job above, not on him");
    assert!(!rig.items(&grandchild).await.contains(&"plan:1".to_string()));

    let answered = rig.commanded(vec![StartedCommand { item_id: Some("plan:1".into()), choice: Some(0), ..command(&grandchild, StartedAct::Answer) }]).await;
    assert!(code(&answered[0]).contains("fleet.started_not_answerable"), "a plan is approved, not answered: {}", code(&answered[0]));
    let answers = rig.commanded(vec![StartedCommand { item_id: Some("plan:1".into()), ..command(&grandchild, StartedAct::Approve) }]).await;

    let done = answers[0].as_ref().expect("approved");
    assert!(!done.waiting_for.iter().chain(&done.with_parent).any(|one| one.id == "plan:1"), "the plan item is gone");
    let record = rig.record(&grandchild).await;
    assert!(record.plan.as_ref().is_some_and(|plan| plan.approved), "the plan gate closes");
    let kept = record.answers.iter().find(|one| one.item == "plan:1").expect("kept");
    assert_eq!((kept.how, kept.by_job.as_ref()), (AnswerHow::Approved, Some(&top)));
    let told = rig.rows(&grandchild).await.iter().any(|row| matches!(row, SessionRow::Message { text, .. } if text.contains("which is above this job and not the person, approved plan v1")));
    assert!(told, "the Job is told the Job above approved it");
}

#[tokio::test]
async fn the_plan_a_job_below_asks_its_starter_to_approve_is_read_with_it_until_approved() {
    let (rig, _top, _children, grandchild, _great) = a_tree().await;
    let plan_of = |read: StartedSessions| read.jobs.into_iter().find(|one| one.summary.id == grandchild).expect("listed").plan;
    assert!(plan_of(rig.listed_children().await).is_none(), "no plan recorded, none read");

    rig.fleet.record_plan(None, fleet_support::session_plan::first(&grandchild), false).await.expect("recorded");
    let asked = plan_of(rig.listed_children().await).expect("the plan it asks the Job above to approve");
    let groups: Vec<&str> = asked.groups.iter().map(|group| group.title.as_str()).collect();
    assert_eq!((asked.version, groups), (1, vec!["Store", "Fleet"]));

    rig.commanded(vec![StartedCommand { item_id: Some("plan:1".into()), ..command(&grandchild, StartedAct::Approve) }]).await;
    assert!(plan_of(rig.listed_children().await).is_none(), "an approved plan asks nothing, so it is not carried");
}

#[tokio::test]
async fn a_job_starts_a_job_on_a_workflow_and_a_plan_it_approved_and_a_plan_refused_leaves_no_job() {
    let rig = fleet_support::agent_starts::rig_on_the_rail();
    let parent = rig.an_agent().await;
    let mut plan = fleet_support::session_plan::first(&parent);
    plan.session_id = None;
    let start = StartAnotherSession { workflow: Some("rail".into()), plan: Some(plan.clone()), ..begins(&rig, "Name the migrations", "Give each migration a name.") };

    let held = Arc::clone(&rig.fleet).start_another_session(caller(), start).await.expect("started");

    let record = rig.record(&held.session_id).await;
    assert_eq!(record.workflow.as_deref(), Some("rail"));
    let approved = record.plan.as_ref().expect("a plan");
    assert!(approved.approved && approved.version == 1, "approved before its first turn: {approved:?}");
    let kept = record.answers.iter().find(|one| one.item == "plan:1").expect("kept");
    assert_eq!((kept.how, kept.by_job.as_ref()), (AnswerHow::Approved, Some(&parent)));
    assert!(!record.waiting_for.iter().chain(&record.with_parent).any(|one| one.id == "plan:1"), "nothing waits on a plan");

    let before = rig.listed_children().await.jobs.len();
    let mut naming = plan;
    naming.sketches = vec!["A sketch it never drew".into()];
    let refused = Arc::clone(&rig.fleet)
        .start_another_session(caller(), StartAnotherSession { plan: Some(naming), ..begins(&rig, "Another", "Go.") })
        .await
        .expect_err("refused");
    assert!(refused.error().code.contains("fleet.plan_refused"), "{:?}", refused.error());
    let after = rig.listed_children().await.jobs;
    assert_eq!(after.iter().filter(|one| one.summary.state == SessionState::Live).count(), before, "no Job is left");
    let bad_workflow = StartAnotherSession { workflow: Some("no-such-workflow".into()), ..begins(&rig, "Third", "Go.") };
    let refused = Arc::clone(&rig.fleet).start_another_session(caller(), bad_workflow).await.expect_err("refused");
    assert!(refused.error().code.contains("fleet.session_workflow_not_held"), "{:?}", refused.error());
}

#[test]
fn what_a_job_asks_waits_on_the_job_above_unless_he_wrote_the_words_it_answers_or_it_was_passed_up() {
    use fleet::started_jobs::asks_parent_first;
    let item = |id: &str, source: ipc::WaitingSource, since: &str| ipc::WaitingItem {
        order: 0,
        why: String::new(),
        approves: false,
        id: id.into(),
        text: "Which?".into(),
        since: ipc::Instant::carried(since),
        source,
        act: None,
        options: Vec::new(),
        steps: Vec::new(),
        place: None,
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
    };
    let brief = ("2026-12-01T10:00:00.000Z".to_string(), false);
    let his = ("2026-12-01T11:00:00.000Z".to_string(), true);
    let fleet_after = ("2026-12-01T12:00:00.000Z".to_string(), false);
    let incoming = [brief, his, fleet_after];
    let q = |since| item("q", ipc::WaitingSource::Agent, since);

    assert!(asks_parent_first(&q("2026-12-01T10:30:00.000Z"), &[], &incoming), "after the brief from the Job above");
    assert!(!asks_parent_first(&q("2026-12-01T11:30:00.000Z"), &[], &incoming), "in reply to his own words");
    assert!(asks_parent_first(&q("2026-12-01T12:30:00.000Z"), &[], &incoming), "a later word from Fleet takes it back");
    assert!(!asks_parent_first(&q("2026-12-01T10:30:00.000Z"), &["q".to_string()], &incoming), "passed up, it is his");
    for source in [ipc::WaitingSource::AskCard, ipc::WaitingSource::LapsedAsk, ipc::WaitingSource::Plan] {
        assert!(asks_parent_first(&item("x", source, "2026-12-01T10:30:00.000Z"), &[], &incoming), "{source:?}");
    }
    for source in [ipc::WaitingSource::Permission, ipc::WaitingSource::Walk, ipc::WaitingSource::Sketch, ipc::WaitingSource::FirstMessage, ipc::WaitingSource::Delivery] {
        assert!(!asks_parent_first(&item("x", source, "2026-12-01T10:30:00.000Z"), &[], &incoming), "{source:?} is his");
    }
}

#[tokio::test]
async fn a_parent_that_reaches_for_change_waiting_is_pointed_to_its_own_act() {
    let rig = placing_rig();
    rig.an_agent().await;
    let other = a_sibling(&rig).await;
    rig.begun(&other).await;
    let waiting = rig.waiting_on(&other, "Waiting").await;

    let change = ipc::ChangeWaiting { condition: Some(StartCondition::Ends), base: None, held: None, workflow: None, model: None, effort: None, waiting_session: waiting.clone() };
    let refused = Arc::clone(&rig.fleet).change_waiting(caller(), change).await.expect_err("not the Job waited on");

    let said = format!("{refused:?}");
    assert!(said.contains("wait_not_yours") && said.contains("command_started_jobs, act `change`"), "{said}");
}
