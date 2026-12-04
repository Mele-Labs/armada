//! A project's first mate's record, and his Undo of an act in it. **Every call of the first mate that is not a read is kept
//! as the door tells Fleet of it**, per project, and he undoes one by its id: Fleet reverses it, or sends the Job his real
//! answer, or refuses with why and the act stays as it was. `fleet::project_session::{record, undo}`.

use std::sync::Arc;

use api::{Admitting, HostedSessions, Projects};
use ipc::{FirstMateAct, FirstMateActOutcome, PauseSession, SessionId, SetHold, SetReminder, UndoChoice, UndoFirstMateAct};

use fleet_support::session_host::eventually;

use crate::project_gate::{call, job_in, two, Two};

/// What a done call's answer says when the record reads nothing from it.
const NOTHING: &[u8] = b"{}";
const RULE: &str = "no local builds, CI only";

/// A Job of `project` with its process running, mid-turn.
async fn running_in(two: &Two, project: &str, title: &str) -> String {
    let id = job_in(&two.rig, &two.rig.manifest, Some(project), title).await;
    two.rig.send(&SessionId::carried(&id), "go").await;
    eventually(|| async { two.rig.stand_in.process_of(&id).is_some() }).await;
    id
}

fn on_job(operation: &'static str, path: &str, job: &str, more: &str) -> ipc::door::Call {
    call(operation, "POST", path.to_string(), Some(format!(r#"{{"session_id":"{job}"{more}}}"#)))
}

async fn acts_of(two: &Two, project: &str) -> Vec<FirstMateAct> {
    Projects::list_first_mate_acts(two.rig.fleet.as_ref(), project.to_string(), None).await.expect("listed").acts
}

async fn undo(two: &Two, act: &str, undo: UndoFirstMateAct) -> Result<FirstMateAct, api::Refusal> {
    Projects::undo_first_mate_act(Arc::clone(&two.rig.fleet), two.a.clone(), act.to_string(), undo).await
}

async fn sent_to(two: &Two, job: &str) -> String {
    two.rig.stand_in.process_of(job).expect("running").sent.lock().unwrap().join("\n")
}

/// **A first mate's call is kept in its own project's record**, done or refused, with the Job it named and what it said.
/// The other project's first mate keeps its own, and a caller that is no first mate keeps nothing.
#[tokio::test]
async fn a_first_mates_call_is_kept_in_its_projects_record_only() {
    let two = two().await;
    let job = job_in(&two.rig, &two.rig.manifest, Some(&two.a), "Alpha's Job").await;
    let tell = on_job("tell_session", "/sessions/tell", &job, r#","text":"look at the tests""#);

    two.rig.fleet.first_mate_acted(two.caller_a, &tell, None, Ok(NOTHING)).await;
    two.rig.fleet.first_mate_acted(two.caller_a, &tell, None, Err("fleet.operator_other_project: held")).await;
    two.rig.fleet.first_mate_acted(two.caller_b, &tell, None, Ok(NOTHING)).await;
    let nobody = api::Caller::at("127.0.0.1:52999".parse().expect("an address"));
    two.rig.fleet.first_mate_acted(nobody, &tell, None, Ok(NOTHING)).await;

    let alphas = acts_of(&two, &two.a).await;
    assert_eq!(alphas.len(), 2, "its two, and none of Beta's or the stranger's: {alphas:?}");
    let (done, refused) = (&alphas[0], &alphas[1]);
    assert_eq!((done.operation.as_str(), done.job.as_deref(), done.words.as_str()), ("tell_session", Some(job.as_str()), "look at the tests"));
    assert_eq!((done.outcome, done.why.as_deref(), done.undone_at.as_deref()), (FirstMateActOutcome::Done, None, None));
    assert_eq!((refused.outcome, refused.why.as_deref()), (FirstMateActOutcome::Refused, Some("fleet.operator_other_project: held")));
    assert_eq!(acts_of(&two, &two.b).await.len(), 1, "Beta's own");
}

/// **A first mate reads its own project's record and another's is held at the door**, with what it asked.
#[tokio::test]
async fn the_record_of_another_project_is_held_at_the_gate() {
    let two = two().await;
    let list = |project: &str| call("list_first_mate_acts", "GET", format!("/projects/project/{project}/first_mate/acts?since=2026-01-01T00:00:00Z"), None);

    assert_eq!(two.rig.fleet.call_held(two.caller_a, &list(&two.a)).await, None, "its own");
    let held = two.rig.fleet.call_held(two.caller_a, &list(&two.b)).await.expect("held");
    assert!(held.starts_with("fleet.operator_other_project"), "{held}");
    assert!(held.ends_with("read the acts of the first mate of Beta"), "{held}");
}

/// **Undo of a pause resumes the Job**, and the act is marked undone once: a second Undo, an unknown id and another
/// project's act are refused.
#[tokio::test]
async fn undoing_a_pause_resumes_the_job_and_a_second_undo_is_refused() {
    let two = two().await;
    let job = running_in(&two, &two.a, "Alpha's Job").await;
    let pause = PauseSession { session_id: SessionId::carried(&job) };
    api::asked_by(Some(two.caller_a), two.rig.fleet.pause_session(pause)).await.expect("asked");
    let acted = on_job("pause_session", "/sessions/pause", &job, "");
    two.rig.fleet.first_mate_acted(two.caller_a, &acted, None, Ok(NOTHING)).await;
    let act = acts_of(&two, &two.a).await.pop().expect("kept");
    assert!(two.rig.fleet.store().lock().await.first_mate_pause(&job).expect("read").is_some(), "its pause stands");

    let undone = undo(&two, &act.id, UndoFirstMateAct::default()).await.expect("undone");
    assert!(undone.undone_at.is_some(), "{undone:?}");
    assert!(two.rig.fleet.store().lock().await.first_mate_pause(&job).expect("read").is_none(), "the pause is lifted");
    assert!(acts_of(&two, &two.a).await[0].undone_at.is_some(), "and the record says so");

    let again = format!("{:?}", undo(&two, &act.id, UndoFirstMateAct::default()).await.expect_err("once"));
    assert!(again.contains("fleet.first_mate_act_not_undone") && again.contains("already undone"), "{again}");
    let unknown = format!("{:?}", undo(&two, "nope", UndoFirstMateAct::default()).await.expect_err("no such act"));
    assert!(unknown.contains("fleet.no_such_first_mate_act"), "{unknown}");
    let elsewhere = Projects::undo_first_mate_act(Arc::clone(&two.rig.fleet), two.b.clone(), act.id, UndoFirstMateAct::default()).await.expect_err("Beta keeps none of Alpha's");
    assert!(format!("{elsewhere:?}").contains("fleet.no_such_first_mate_act"), "{elsewhere:?}");
}

/// **Undo of an answer the first mate gave for him needs his real answer**, and sends the Job it.
#[tokio::test]
async fn undoing_an_answer_needs_his_answer_and_sends_it_to_the_job() {
    let two = two().await;
    let job = running_in(&two, &two.a, "Alpha's Job").await;
    let body = format!(r#"{{"commands":[{{"session_id":"{job}","act":"answer","item_id":"i1","text":"yes"}}]}}"#);
    let answered = call("command_started_sessions", "POST", "/sessions/command_started".into(), Some(body));
    two.rig.fleet.first_mate_acted(two.caller_a, &answered, None, Ok(NOTHING)).await;
    let act = acts_of(&two, &two.a).await.pop().expect("kept");
    assert_eq!((act.job.as_deref(), act.words.as_str()), (Some(job.as_str()), "yes"));

    let without = format!("{:?}", undo(&two, &act.id, UndoFirstMateAct::default()).await.expect_err("his answer is needed"));
    assert!(without.contains("fleet.first_mate_act_not_undone") && without.contains("`answer`"), "{without}");
    assert!(acts_of(&two, &two.a).await[0].undone_at.is_none(), "still standing");
    assert!(!sent_to(&two, &job).await.contains("His real answer"), "the Job was told nothing");

    undo(&two, &act.id, UndoFirstMateAct { answer: Some("no, use postgres".into()), choice: None }).await.expect("undone");
    let said = "The first mate answered for him. His real answer: no, use postgres. Reverse what you did on the first mate's answer.";
    eventually(|| async { sent_to(&two, &job).await.contains(said) }).await;
    assert!(acts_of(&two, &two.a).await[0].undone_at.is_some());
}

/// **A message is undone by telling the Job to set it aside**, with his words where he gives them.
#[tokio::test]
async fn undoing_a_message_tells_the_job_to_set_it_aside() {
    let two = two().await;
    let job = running_in(&two, &two.a, "Alpha's Job").await;
    let tell = on_job("tell_session", "/sessions/tell", &job, r#","text":"drop the migration""#);
    two.rig.fleet.first_mate_acted(two.caller_a, &tell, None, Ok(NOTHING)).await;
    let act = acts_of(&two, &two.a).await.pop().expect("kept");

    undo(&two, &act.id, UndoFirstMateAct { answer: Some("keep the migration".into()), choice: None }).await.expect("undone");
    // The process is sent one line of JSON, so the blank line between the two parts reads as an escape there.
    let (aside, words) = ("He undid the first mate's message to you: drop the migration. Set it aside.", "His words: keep the migration");
    eventually(|| async { sent_to(&two, &job).await.contains(words) }).await;
    assert!(sent_to(&two, &job).await.contains(aside), "{}", sent_to(&two, &job).await);
}

/// **A stop cannot be undone**, and neither can anything else the record cannot reverse: refused with why, and the act
/// is not marked.
#[tokio::test]
async fn undoing_a_stop_is_refused_and_the_act_stands() {
    let two = two().await;
    let job = job_in(&two.rig, &two.rig.manifest, Some(&two.a), "Alpha's Job").await;
    two.rig.fleet.first_mate_acted(two.caller_a, &on_job("stop_session", "/sessions/stop", &job, ""), None, Ok(NOTHING)).await;
    let act = acts_of(&two, &two.a).await.pop().expect("kept");

    let refused = format!("{:?}", undo(&two, &act.id, UndoFirstMateAct::default()).await.expect_err("a stop stays"));
    assert!(refused.contains("fleet.first_mate_act_not_undone") && refused.contains("`stop_session` can't be undone"), "{refused}");
    assert!(acts_of(&two, &two.a).await[0].undone_at.is_none());
}

/// **A hold the first mate set is lifted by Undo, and one it lifted is set again**, with the rule it dropped.
#[tokio::test]
async fn undoing_a_hold_lifts_it_and_undoing_a_lift_sets_it_again() {
    let two = two().await;
    let fleet = two.rig.fleet.as_ref();
    let hold = api::asked_by(Some(two.caller_a), Projects::set_hold(fleet, two.a.clone(), SetHold { rule: RULE.into() })).await.expect("set");
    let set = call("set_hold", "POST", format!("/projects/project/{}/holds", two.a), Some(format!(r#"{{"rule":"{RULE}"}}"#)));
    fleet.first_mate_acted(two.caller_a, &set, None, Ok(format!(r#"{{"id":"{}"}}"#, hold.id).as_bytes())).await;
    let act = acts_of(&two, &two.a).await.pop().expect("kept");
    assert_eq!((act.operation.as_str(), act.words.as_str()), ("set_hold", RULE));

    undo(&two, &act.id, UndoFirstMateAct::default()).await.expect("lifted");
    assert!(Projects::list_holds(fleet, two.a.clone()).await.expect("listed").holds.is_empty(), "the hold is gone");

    let kept = Projects::set_hold(fleet, two.a.clone(), SetHold { rule: "nothing merges on Friday".into() }).await.expect("his own");
    let lift = call("lift_hold", "POST", format!("/projects/project/{}/holds/{}/lift", two.a, kept.id), None);
    let foreseen = fleet.first_mate_foresaw(two.caller_a, &lift).await;
    assert_eq!(foreseen.as_deref(), Some("nothing merges on Friday"), "the rule is read before the lift drops it");
    Projects::lift_hold(fleet, two.a.clone(), kept.id).await.expect("lifted");
    fleet.first_mate_acted(two.caller_a, &lift, foreseen, Ok(NOTHING)).await;
    let lifted = acts_of(&two, &two.a).await.pop().expect("kept");

    undo(&two, &lifted.id, UndoFirstMateAct::default()).await.expect("set again");
    let holds = Projects::list_holds(fleet, two.a.clone()).await.expect("listed").holds;
    assert_eq!(holds.iter().map(|one| one.rule.as_str()).collect::<Vec<_>>(), ["nothing merges on Friday"]);
}

/// **A Job the first mate started needs a choice to undo**: with none it is refused naming the three, and `end` ends it.
#[tokio::test]
async fn undoing_a_start_needs_a_choice_and_end_ends_the_job() {
    let two = two().await;
    let job = job_in(&two.rig, &two.rig.manifest, Some(&two.a), "Started by the first mate").await;
    let start = call("start_another_session", "POST", "/sessions/start_another".into(), Some(r#"{"title":"Started by the first mate","message":"go"}"#.into()));
    let answer = format!(r#"{{"session_id":"{job}","title":"Started by the first mate","fork":false,"held":false}}"#);
    two.rig.fleet.first_mate_acted(two.caller_a, &start, None, Ok(answer.as_bytes())).await;
    let act = acts_of(&two, &two.a).await.pop().expect("kept");
    assert_eq!((act.job.as_deref(), act.words.as_str()), (Some(job.as_str()), "Started by the first mate"));

    let without = format!("{:?}", undo(&two, &act.id, UndoFirstMateAct::default()).await.expect_err("a choice is needed"));
    assert!(without.contains("`end`") && without.contains("`keep`") && without.contains("`let_go`"), "{without}");
    assert!(acts_of(&two, &two.a).await[0].undone_at.is_none());

    undo(&two, &act.id, UndoFirstMateAct { answer: None, choice: Some(UndoChoice::End) }).await.expect("ended");
    let row = two.rig.fleet.store().lock().await.session(&job).expect("read").expect("kept");
    assert_eq!(row.state, store::SessionState::Ended, "the Job is ended");
}

/// **A reminder the first mate sets is kept with its words and its time as given**, `at` for once and `daily_at` for daily,
/// so the record tells a wake at 14:00 from one tomorrow.
#[tokio::test]
async fn a_reminder_set_is_kept_with_its_words_and_its_time_as_given() {
    let two = two().await;
    let path = format!("/projects/project/{}/first_mate/reminders", two.a);
    let daily = call("set_reminder", "POST", path.clone(), Some(r#"{"words":"look at the deploy","daily_at":"14:00"}"#.into()));
    let once = call("set_reminder", "POST", path, Some(r#"{"words":"read the retro","at":"2026-12-04T09:00:00Z","for_him":true}"#.into()));
    two.rig.fleet.first_mate_acted(two.caller_a, &daily, None, Ok(NOTHING)).await;
    two.rig.fleet.first_mate_acted(two.caller_a, &once, None, Ok(NOTHING)).await;

    let acts = acts_of(&two, &two.a).await;
    let read: Vec<_> = acts.iter().map(|one| (one.operation.as_str(), one.words.as_str(), one.detail.as_deref(), one.job.as_deref())).collect();
    assert_eq!(read, [("set_reminder", "look at the deploy", Some("14:00"), None), ("set_reminder", "read the retro", Some("2026-12-04T09:00:00Z"), None)]);
}

/// **A reminder the first mate drops is kept with the words it dropped**, read before the drop, and with its id where
/// the project kept none of that id.
#[tokio::test]
async fn a_reminder_dropped_is_kept_with_its_words_read_before_the_drop() {
    let two = two().await;
    let fleet = two.rig.fleet.as_ref();
    let set = SetReminder { words: "look at the deploy".into(), at: None, daily_at: Some("14:00".into()), for_him: false };
    let kept = Projects::set_reminder(fleet, two.a.clone(), set).await.expect("kept");
    let drop = |id: &str| call("drop_reminder", "POST", format!("/projects/project/{}/first_mate/reminders/{id}/drop", two.a), None);

    let foreseen = fleet.first_mate_foresaw(two.caller_a, &drop(&kept.id)).await;
    assert_eq!(foreseen.as_deref(), Some("look at the deploy"), "the words are read before the drop");
    Projects::drop_reminder(fleet, two.a.clone(), kept.id.clone()).await.expect("dropped");
    fleet.first_mate_acted(two.caller_a, &drop(&kept.id), foreseen, Ok(NOTHING)).await;
    let gone = drop("r-gone");
    let none = fleet.first_mate_foresaw(two.caller_a, &gone).await;
    fleet.first_mate_acted(two.caller_a, &gone, none, Err("fleet.no_such_reminder: none")).await;

    let acts = acts_of(&two, &two.a).await;
    let read: Vec<_> = acts.iter().map(|one| (one.operation.as_str(), one.words.as_str(), one.detail.as_deref())).collect();
    assert_eq!(read, [("drop_reminder", "look at the deploy", Some("dropped")), ("drop_reminder", "r-gone", Some("dropped"))]);
}

/// **What changes nothing is no act, and an act Fleet has no reading for keeps words, never its raw call.** Its hook asking
/// whether a tool call may run, the way every read of a first mate comes, and joining a talk keep nothing. A sketch keeps
/// its title, and a call with no field a person reads keeps its name. One kept before that is never read back.
#[tokio::test]
async fn a_first_mates_reads_are_no_acts_and_an_act_with_no_reading_keeps_its_words() {
    let two = two().await;
    let asked = call("ask_the_person", "POST", String::from("/calls/permission"), Some(String::from(r#"{"tool_name":"mcp__armada-fleet__list_notes","input":{}}"#)));
    let joined = call("join_talk", "POST", String::from("/sessions/talk"), Some(String::from("{}")));
    let sketch = call("show_sketch", "POST", String::from("/sessions/sketch"), Some(String::from(r#"{"title":"Where your issues go","asks":false,"scene":{"nodes":[]}}"#)));
    let bare = call("finish_up", "POST", String::from("/sessions/finish_up"), Some(String::from("{}")));

    for each in [&asked, &joined, &sketch, &bare] {
        two.rig.fleet.first_mate_acted(two.caller_a, each, None, Ok(NOTHING)).await;
    }
    // One kept before Fleet stopped keeping them is never read back.
    let old = store::KeptFirstMateAct {
        id: String::from("old-read"),
        project: two.a.clone(),
        at: String::from("2026-12-03T10:00:00Z"),
        operation: String::from("ask_the_person"),
        job: None,
        words: String::from(r#"{"tool_name":"mcp__armada-fleet__list_jobs"}"#),
        outcome: String::from("done"),
        why: None,
        detail: None,
        undone_at: None,
        start: None,
    };
    two.rig.fleet.store().lock().await.keep_first_mate_act(&old).expect("kept");

    let acts = acts_of(&two, &two.a).await;
    let kept: Vec<(&str, &str)> = acts.iter().map(|act| (act.operation.as_str(), act.words.as_str())).collect();
    assert_eq!(kept, vec![("show_sketch", "Where your issues go"), ("finish_up", "finish up")]);
}
