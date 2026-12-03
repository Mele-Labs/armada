//! The errands he hands a project's first mate, kept in Fleet's store: **set, listed open first and ended with a reason**, for the
//! first mate's own project only, and in its record like any act through the door.

use api::{Admitting, Projects};
use ipc::{EndErrand, ErrandState, SetErrand};

use crate::project_gate::{call, two, Two};

fn errand(words: &str) -> SetErrand {
    SetErrand { words: words.into(), ..SetErrand::default() }
}

fn end(why: &str) -> EndErrand {
    EndErrand { why: why.into() }
}

async fn set(two: &Two, project: &str, words: &str) -> ipc::Errand {
    Projects::set_errand(two.rig.fleet.as_ref(), project.to_string(), errand(words)).await.expect("kept")
}

/// **An errand is kept as he said it, listed, and ended with a reason**, and `until` and `every` are kept as text.
#[tokio::test]
async fn an_errand_is_kept_listed_and_ended_with_why() {
    let two = two().await;
    let fleet = two.rig.fleet.as_ref();
    assert!(Projects::list_errands(fleet, two.a.clone()).await.expect("listed").errands.is_empty());

    let kept = Projects::set_errand(
        fleet,
        two.a.clone(),
        SetErrand { words: "  pause all Jobs until the migration lands  ".into(), until: Some("when it lands".into()), every: Some("  ".into()) },
    )
    .await
    .expect("kept");
    assert_eq!((kept.words.as_str(), kept.until.as_deref(), kept.every.as_deref(), kept.state), ("pause all Jobs until the migration lands", Some("when it lands"), None, ErrandState::Open));
    assert!(kept.ended_at.is_none() && kept.ended_why.is_none(), "{kept:?}");

    let listed = Projects::list_errands(fleet, two.a.clone()).await.expect("listed").errands;
    assert_eq!(listed, vec![kept.clone()], "read back as kept");
    assert!(Projects::list_errands(fleet, two.b.clone()).await.expect("listed").errands.is_empty(), "none of Beta's");

    let ended = Projects::end_errand(fleet, two.a.clone(), kept.id.clone(), end(" the migration landed ")).await.expect("ended");
    assert_eq!((ended.state, ended.ended_why.as_deref()), (ErrandState::Ended, Some("the migration landed")));
    assert!(ended.ended_at.is_some(), "{ended:?}");
    assert_eq!(Projects::list_errands(fleet, two.a.clone()).await.expect("listed").errands, vec![ended], "an ended errand stays listed");
}

/// **Words are needed, and so is a reason**, and nothing is kept for the blank.
#[tokio::test]
async fn an_errand_with_blank_words_or_a_blank_why_is_refused() {
    let two = two().await;
    let fleet = two.rig.fleet.as_ref();

    let blank = Projects::set_errand(fleet, two.a.clone(), errand("   ")).await.expect_err("blank words");
    assert!(format!("{blank:?}").contains("fleet.errand_refused"), "{blank:?}");
    let unknown = Projects::set_errand(fleet, "nobody".into(), errand("pause")).await.expect_err("no such project");
    assert!(format!("{unknown:?}").contains("fleet.no_such_project"), "{unknown:?}");
    assert!(Projects::list_errands(fleet, two.a.clone()).await.expect("listed").errands.is_empty(), "nothing kept");

    let open = set(&two, &two.a, "pause all Jobs").await;
    let without = Projects::end_errand(fleet, two.a.clone(), open.id.clone(), end("  ")).await.expect_err("no reason");
    assert!(format!("{without:?}").contains("fleet.errand_refused"), "{without:?}");
    let missing = Projects::end_errand(fleet, two.a.clone(), "nope".into(), end("done")).await.expect_err("no such errand");
    assert!(format!("{missing:?}").contains("fleet.no_such_errand"), "{missing:?}");
    let elsewhere = Projects::end_errand(fleet, two.b.clone(), open.id.clone(), end("not his")).await.expect_err("Beta keeps none of Alpha's");
    assert!(format!("{elsewhere:?}").contains("fleet.no_such_errand"), "{elsewhere:?}");
    assert_eq!(Projects::list_errands(fleet, two.a.clone()).await.expect("listed").errands[0].state, ErrandState::Open, "still open");
}

/// **The ended ones list after the open ones**, the newest ended first, and an errand ends once.
#[tokio::test]
async fn an_ended_errand_lists_after_the_open_ones_and_ends_once() {
    let two = two().await;
    let fleet = two.rig.fleet.as_ref();
    let first = set(&two, &two.a, "first").await;
    let second = set(&two, &two.a, "second").await;
    let third = set(&two, &two.a, "third").await;

    Projects::end_errand(fleet, two.a.clone(), first.id.clone(), end("done")).await.expect("ended");
    Projects::end_errand(fleet, two.a.clone(), second.id.clone(), end("done")).await.expect("ended");
    let order = |listed: ipc::Errands| listed.errands.into_iter().map(|one| (one.words, one.state)).collect::<Vec<_>>();
    let words = order(Projects::list_errands(fleet, two.a.clone()).await.expect("listed"));
    assert_eq!(words[0], ("third".to_string(), ErrandState::Open), "the open one first: {words:?}");
    assert!(words[1..].iter().all(|(_, state)| *state == ErrandState::Ended), "{words:?}");
    assert_eq!(words[1].0, "second", "the newest ended first: {words:?}");

    let twice = Projects::end_errand(fleet, two.a.clone(), first.id.clone(), end("again")).await.expect_err("already ended");
    assert!(format!("{twice:?}").contains("fleet.errand_ended"), "{twice:?}");
    let kept = Projects::list_errands(fleet, two.a.clone()).await.expect("listed").errands;
    assert_eq!(kept.iter().find(|one| one.id == first.id).and_then(|one| one.ended_why.as_deref()), Some("done"), "the first reason stands");
    assert_eq!(kept.iter().filter(|one| one.id == third.id && one.state == ErrandState::Open).count(), 1);
}

/// **The first mate keeps and ends errands on its own project only**, and each act is kept in its record.
#[tokio::test]
async fn an_errand_of_another_project_is_held_at_the_gate_and_the_first_mates_own_are_recorded() {
    let two = two().await;
    let base = |project: &str| format!("/projects/project/{project}/first_mate/errands");
    let keep = |project: &str| call("set_errand", "POST", base(project), Some(r#"{"words":"pause all Jobs"}"#.to_string()));
    let ending = |project: &str| call("end_errand", "POST", format!("{}/e-1/end", base(project)), Some(r#"{"why":"done"}"#.to_string()));
    let list = |project: &str| call("list_errands", "GET", base(project), None);

    for own in [keep(&two.a), ending(&two.a), list(&two.a)] {
        assert_eq!(two.rig.fleet.call_held(two.caller_a, &own).await, None, "`{}` on its own project", own.operation);
    }
    for (other, words) in [
        (keep(&two.b), "keep an errand for the first mate of Beta"),
        (ending(&two.b), "end an errand of the first mate of Beta"),
        (list(&two.b), "read the errands of the first mate of Beta"),
    ] {
        let held = two.rig.fleet.call_held(two.caller_a, &other).await.expect("held");
        assert!(held.starts_with("fleet.operator_other_project"), "{held}");
        assert!(held.ends_with(words), "`{}` is held with what it asked: {held}", other.operation);
    }

    two.rig.fleet.first_mate_acted(two.caller_a, &keep(&two.a), None, Ok(b"{}")).await;
    two.rig.fleet.first_mate_acted(two.caller_a, &ending(&two.a), None, Ok(b"{}")).await;
    let acts = Projects::list_first_mate_acts(two.rig.fleet.as_ref(), two.a.clone(), None).await.expect("listed").acts;
    assert_eq!(
        acts.iter().map(|act| (act.operation.as_str(), act.words.as_str())).collect::<Vec<_>>(),
        [("set_errand", "pause all Jobs"), ("end_errand", "done")],
        "setting and ending are kept in its record"
    );
}
