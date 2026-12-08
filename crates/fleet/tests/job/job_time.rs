//! The fold of a Job's time: values in, a split out, with no Fleet. A second goes to the first
//! bucket in the order that claims it, and the buckets sum to the whole.

use fleet::job_time::{by_build, cuts_inside, fold, named_closes, on_start_card, spans_between, spans_of_waits, stints, Span, Split, Times, Turn};
use fleet::job_timing::turn_of;
use store::KeptTurnTimed;

fn span(from: i64, to: i64) -> Span {
    Span { from, to }
}

fn turn(model_began: i64, at: i64) -> Turn {
    Turn { at, model_began: Some(model_began), ..Default::default() }
}

fn job(ended: i64) -> Times {
    Times { began: 0, ended, ..Default::default() }
}

#[test]
fn every_millisecond_lands_in_one_bucket_so_the_buckets_sum_to_the_whole() {
    let mut times = job(1000);
    times.turns = vec![turn(100, 300), Turn { tools_began: Some(250), tools_ended: Some(500), called_tools: true, ..turn(520, 600) }];
    times.checks = vec![span(550, 700)];
    times.owner = vec![span(650, 900)];
    times.subagents = vec![span(0, 50)];
    let split = fold(&times).split;
    assert_eq!(split.total(), 1000);
    assert_eq!(split.subagents, 50);
    assert_eq!(split.checks, 150);
}

#[test]
fn work_wins_over_waiting_and_a_check_wins_over_a_tool() {
    let mut times = job(100);
    times.turns = vec![Turn { tools_began: Some(10), tools_ended: Some(60), called_tools: true, ..turn(0, 10) }];
    times.checks = vec![span(30, 50)];
    times.owner = vec![span(0, 100)];
    let split = fold(&times).split;
    assert_eq!((split.checks, split.tools, split.model, split.you, split.idle), (20, 30, 10, 40, 0));
}

#[test]
fn what_waits_ranks_you_then_the_pull_request_then_stopped_then_idle() {
    let mut times = job(100);
    times.owner = vec![span(0, 20)];
    times.pull_request = vec![span(10, 50)];
    times.stopped = vec![span(40, 80)];
    let split = fold(&times).split;
    assert_eq!((split.you, split.pull_request, split.stopped, split.idle), (20, 30, 30, 20));
}

#[test]
fn a_model_wait_does_not_run_across_a_restart() {
    let mut times = job(100);
    times.turns = vec![turn(10, 90)];
    times.restarts = vec![60];
    let split = fold(&times).split;
    assert_eq!((split.model, split.idle), (30, 70));
}

#[test]
fn a_turn_with_no_start_is_guessed_last_and_the_fold_says_so() {
    let mut times = job(10 * 60 * 1000);
    times.turns = vec![Turn { at: 8 * 60 * 1000, ..Default::default() }];
    times.owner = vec![span(0, 4 * 60 * 1000)];
    let folded = fold(&times);
    assert!(folded.model_starts_guessed);
    assert_eq!(folded.split.you, 4 * 60 * 1000);
    assert_eq!(folded.split.model, 4 * 60 * 1000, "the guess is the last five minutes less what the owner holds");
}

#[test]
fn tools_with_no_end_are_missing_except_on_the_last_turn() {
    let mut times = job(100);
    let called = Turn { called_tools: true, ..turn(0, 10) };
    times.turns = vec![called.clone(), Turn { at: 40, ..called.clone() }];
    assert!(fold(&times).tool_times_missing);
    times.turns = vec![turn(0, 10), called];
    assert!(!fold(&times).tool_times_missing);
}

#[test]
fn a_job_that_ends_before_it_began_has_nothing_and_a_claim_is_cut_to_the_job() {
    assert_eq!(fold(&Times { began: 50, ended: 40, ..Default::default() }).split.total(), 0);
    let mut times = job(100);
    times.pull_request = vec![span(-50, 500)];
    assert_eq!(fold(&times).split.pull_request, 100);
}

#[test]
fn an_open_closes_at_the_next_close_after_it_or_at_the_end() {
    assert_eq!(spans_between(&[10, 30], &[20, 50], 100), [span(10, 20), span(30, 50)]);
    assert_eq!(spans_between(&[60], &[20, 50], 100), [span(60, 100)]);
}

/// Two waits open at once each end at their own resolve (armada-5pv0). Paired with the first close of
/// any kind, the second wait would end when the first was resolved, and his time would read short.
#[test]
fn two_waits_open_at_once_each_end_at_their_own_resolve() {
    let a = || Some("a".to_string());
    let b = || Some("b".to_string());
    let opens = [(0, a()), (5, b())];
    let closes = [(10, a()), (20, b())];
    assert_eq!(spans_of_waits(&opens, &closes, 100), [span(0, 10), span(5, 20)]);
    assert_eq!(spans_between(&[0, 5], &[10, 20], 100), [span(0, 10), span(5, 10)], "the pairing that read short");

    let message = [(8, None), (20, b())];
    assert_eq!(spans_of_waits(&opens, &message, 100), [span(0, 8), span(5, 8)], "an unnamed close, such as his message, ends any wait");
    assert_eq!(spans_of_waits(&[(0, None)], &closes, 100), [span(0, 10)], "an unnamed open ends at the first close");
    assert_eq!(spans_of_waits(&[(30, b())], &closes, 100), [span(30, 100)], "a wait never resolved runs to the end");
}

#[test]
fn each_version_of_a_plan_waits_until_its_own_answer_or_the_version_that_replaced_it() {
    let plan = |version: u32| Some(format!("plan:{version}"));
    // v1 asked at 0 and approved at 10; v2 asked at 50 and replaced unanswered by v3 at 70; v3 approved at 90.
    let opens = [(0, plan(1)), (50, plan(2)), (70, plan(3))];
    let mut closes = named_closes(&[(10, "plan:1".to_string()), (90, "plan:3".to_string())], &[(0, 1), (50, 2), (70, 3)]);
    // The latest version's approval, which the store keeps on the plan, names no wait.
    closes.push((90, None));
    assert_eq!(spans_of_waits(&opens, &closes, 200), [span(0, 10), span(50, 70), span(70, 90)]);
}

#[test]
fn a_stint_runs_from_standing_to_the_first_version_that_does_not() {
    let versions = [(10, true), (15, true), (20, false), (30, true)];
    assert_eq!(stints(&versions, 100), [span(10, 20), span(30, 100)]);
}

#[test]
fn a_question_to_the_owner_is_his_time_and_not_a_tool_s() {
    let mut times = job(1000);
    times.turns = vec![Turn { tools_began: Some(100), tools_ended: Some(900), called_tools: true, asked_owner: true, ..turn(0, 100) }];
    let split = fold(&times).split;
    assert_eq!((split.tools, split.you, split.model), (0, 800, 100));
}

#[test]
fn work_still_wins_over_the_wait_on_a_question_so_a_check_running_through_it_is_a_check() {
    let mut times = job(1000);
    times.turns = vec![Turn { tools_began: Some(100), tools_ended: Some(900), called_tools: true, asked_owner: true, ..turn(0, 100) }];
    times.checks = vec![span(300, 400)];
    let split = fold(&times).split;
    assert_eq!((split.checks, split.you), (100, 700));
}

fn kept(tools: &[&str]) -> KeptTurnTimed {
    KeptTurnTimed {
        at: "2026-11-02T09:00:10.000Z".into(),
        tools: tools.iter().map(|name| name.to_string()).collect(),
        model_began: Some("2026-11-02T09:00:00.000Z".into()),
        tools_began: Some("2026-11-02T09:00:10.000Z".into()),
        tools_ended: Some("2026-11-02T09:30:10.000Z".into()),
    }
}

#[test]
fn a_turn_that_called_the_question_tool_is_read_as_waiting_on_the_owner_and_no_other_is() {
    assert!(turn_of(&kept(&["Read", "AskUserQuestion"])).unwrap().asked_owner);
    let shell = turn_of(&kept(&["Bash"])).unwrap();
    assert!(!shell.asked_owner && shell.called_tools);
    assert!(!turn_of(&kept(&[])).unwrap().called_tools);
}

#[test]
fn the_split_is_cut_where_a_build_began_inside_the_job_and_the_slices_sum_to_it() {
    let mut times = job(1000);
    times.turns = vec![turn(100, 300)];
    // The first and last begin outside, and the third as the Job ended: none of them cut it.
    times.builds = vec![-50, 250, 500, 1000, 2000];
    let folded = fold(&times);
    assert_eq!(folded.slices.len(), 3);
    assert_eq!((folded.slices[0].model, folded.slices[0].idle), (150, 100));
    assert_eq!((folded.slices[1].model, folded.slices[1].idle), (50, 200));
    assert_eq!((folded.slices[2].model, folded.slices[2].idle), (0, 500));
    let mut sum = Split::default();
    for slice in &folded.slices {
        sum = Split { model: sum.model + slice.model, idle: sum.idle + slice.idle, ..sum };
    }
    assert_eq!(sum, folded.split);
    assert_eq!(cuts_inside(0, 1000, &times.builds), [250, 500]);
}

#[test]
fn a_stretch_that_crosses_a_build_is_given_to_both_of_them() {
    let mut times = job(1000);
    times.owner = vec![span(100, 900)];
    times.builds = vec![300, 600];
    let slices = fold(&times).slices;
    assert_eq!(slices.iter().map(|slice| slice.you).collect::<Vec<_>>(), [200, 300, 300]);
}

#[test]
fn each_slice_is_named_for_the_build_running_in_it_and_the_stretch_before_any_is_build_0() {
    let mut times = job(1000);
    times.builds = vec![250, 500];
    let folded = fold(&times);
    // A build (began, id) that was running as the Job began, and one that began after the Job.
    let running = by_build(&folded, 0, 1000, &[(-100, 7), (250, 8), (500, 9), (2000, 10)]);
    assert_eq!(running.iter().map(|(id, _)| *id).collect::<Vec<_>>(), [7, 8, 9]);
    let before = by_build(&folded, 0, 1000, &[(250, 8), (500, 9)]);
    assert_eq!(before.iter().map(|(id, _)| *id).collect::<Vec<_>>(), [0, 8, 9]);
}

#[test]
fn the_time_on_the_start_card_is_his_until_start_is_pressed_or_throughout_where_it_never_was() {
    // Started at 0 and ended at 100: pressed at 40, never pressed, and never held.
    assert_eq!(on_start_card(0, 100, false, Some(40)), Some(span(0, 40)));
    assert_eq!(on_start_card(0, 100, true, None), Some(span(0, 100)));
    assert_eq!(on_start_card(0, 100, false, None), None);
}
