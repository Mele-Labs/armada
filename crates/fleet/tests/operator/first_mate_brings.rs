//! What a first mate's contract gained: **nights**, which Fleet keeps and tells and never acts on, and **the examples** the first
//! mate writes under each line of what it brings him, which are its reading and so sit apart from the contract.

use api::{Admitting, Projects};
use ipc::{FirstMateContract, FirstMateNights, WriteBringsExample};

use crate::project_gate::{call, two};

fn contract(brings: &[&str]) -> FirstMateContract {
    FirstMateContract { brings: brings.iter().map(|line| line.to_string()).collect(), ..FirstMateContract::default() }
}

fn example(line: &str) -> WriteBringsExample {
    WriteBringsExample { line: line.into(), would_bring: "a new screen".into(), would_not: "a rename".into() }
}

/// **Nights are kept whole, told to the first mate, and only a time of day is kept.**
#[tokio::test]
async fn nights_are_kept_told_and_a_bad_time_is_refused() {
    let two = two().await;
    let fleet = two.rig.fleet.as_ref();
    let told = || async { fleet.operator_prompt_of(&two.a).await.extra };

    let default = Projects::get_first_mate(fleet, two.a.clone()).await.expect("read");
    assert_eq!(default.nights, FirstMateNights::KeepRunning);
    assert!(told().await.contains("Nights: keep his Jobs running."), "{}", told().await);

    let at = |at: &str| FirstMateContract { nights: FirstMateNights::PauseAt { at: at.into() }, ..contract(&[]) };
    Projects::save_first_mate(fleet, two.a.clone(), at("22:30")).await.expect("kept");
    let read = Projects::get_first_mate(fleet, two.a.clone()).await.expect("read");
    assert_eq!(read.nights, FirstMateNights::PauseAt { at: "22:30".into() }, "round trip");
    assert!(told().await.contains("Nights: pause his Jobs at 22:30, and resume them in the morning when he is back."), "{}", told().await);

    for bad in ["25:00", "22:60", "9:30", "22-30", "2230", "", "22:30pm", "+2:30"] {
        let refused = Projects::save_first_mate(fleet, two.a.clone(), at(bad)).await.expect_err("not HH:MM");
        assert!(format!("{refused:?}").contains("fleet.first_mate_refused"), "{bad}: {refused:?}");
    }
    assert_eq!(Projects::get_first_mate(fleet, two.a.clone()).await.expect("read").nights, read.nights, "nothing bad was kept");
}

/// **An example is written for a line of the contract only**, and one for a line he has since removed is left out of the list.
#[tokio::test]
async fn an_example_needs_a_line_of_the_contract_and_a_removed_line_is_left_out() {
    let two = two().await;
    let fleet = two.rig.fleet.as_ref();
    Projects::save_first_mate(fleet, two.a.clone(), contract(&["ui", "database"])).await.expect("kept");

    let refused = Projects::write_brings_example(fleet, two.a.clone(), example("billing")).await.expect_err("not a line of the contract");
    assert!(format!("{refused:?}").contains("fleet.brings_example_refused"), "{refused:?}");
    for blank in [WriteBringsExample { would_bring: "  ".into(), ..example("ui") }, WriteBringsExample { would_not: String::new(), ..example("ui") }, example("  ")] {
        let refused = Projects::write_brings_example(fleet, two.a.clone(), blank).await.expect_err("blank");
        assert!(format!("{refused:?}").contains("fleet.brings_example_refused"), "{refused:?}");
    }
    assert!(Projects::list_brings_examples(fleet, two.a.clone()).await.expect("listed").examples.is_empty(), "nothing was kept");

    let kept = Projects::write_brings_example(fleet, two.a.clone(), example("database")).await.expect("kept");
    Projects::write_brings_example(fleet, two.a.clone(), WriteBringsExample { would_bring: "a dropped table".into(), ..example("database") }).await.expect("written again");
    Projects::write_brings_example(fleet, two.a.clone(), example("ui")).await.expect("kept");
    assert_eq!((kept.line.as_str(), kept.would_not.as_str()), ("database", "a rename"));
    let listed = Projects::list_brings_examples(fleet, two.a.clone()).await.expect("listed").examples;
    assert_eq!(listed.iter().map(|one| one.line.as_str()).collect::<Vec<_>>(), ["ui", "database"], "in the contract's order, one a line");
    assert_eq!(listed[1].would_bring, "a dropped table", "written again replaces");
    assert!(Projects::list_brings_examples(fleet, two.b.clone()).await.expect("listed").examples.is_empty(), "none of Beta's");

    let mut changed = Projects::get_first_mate(fleet, two.a.clone()).await.expect("read");
    changed.brings = vec!["ui".into()];
    Projects::save_first_mate(fleet, two.a.clone(), changed).await.expect("he removed a line");
    let listed = Projects::list_brings_examples(fleet, two.a.clone()).await.expect("listed").examples;
    assert_eq!(listed.iter().map(|one| one.line.as_str()).collect::<Vec<_>>(), ["ui"], "the removed line's examples are left out");
    assert_eq!(Projects::get_first_mate(fleet, two.a.clone()).await.expect("read").brings, ["ui"], "and the contract is his, untouched by them");
}

/// **The first mate writes examples for its own project only**, and the examples are in its record.
#[tokio::test]
async fn an_example_for_another_project_is_held_at_the_gate() {
    let two = two().await;
    let path = |project: &str| format!("/projects/project/{project}/first_mate/brings_examples");
    let body = r#"{"line":"ui","would_bring":"a new screen","would_not":"a rename"}"#.to_string();
    let write = |project: &str| call("write_brings_example", "POST", path(project), Some(body.clone()));
    let list = |project: &str| call("list_brings_examples", "GET", path(project), None);

    for own in [write(&two.a), list(&two.a)] {
        assert_eq!(two.rig.fleet.call_held(two.caller_a, &own).await, None, "`{}` on its own project", own.operation);
    }
    for (other, words) in [(write(&two.b), "write a brings example for the first mate of Beta"), (list(&two.b), "read the brings examples of the first mate of Beta")] {
        let held = two.rig.fleet.call_held(two.caller_a, &other).await.expect("held");
        assert!(held.starts_with("fleet.operator_other_project"), "{held}");
        assert!(held.ends_with(words), "`{}` is held with what it asked: {held}", other.operation);
    }
    two.rig.fleet.first_mate_acted(two.caller_a, &write(&two.a), None, Ok(b"{}")).await;
    let acts = Projects::list_first_mate_acts(two.rig.fleet.as_ref(), two.a.clone(), None).await.expect("listed").acts;
    assert_eq!(acts.iter().map(|act| act.operation.as_str()).collect::<Vec<_>>(), ["write_brings_example"], "a write is kept in the record");
}
