//! The retro pane: ticks, the foot bar's press both ways, and Resolve alone.

use gpui::{px, size, Role};
use ipc::StartLessonsSession;

use super::super::parts_fold::{drawn, redraw, rooted_job};
use super::super::wire::encoded;
use super::super::JobView;

const JOB: &str = "mock-42";
const STRANDED: &str = "A stranded write names no slot";
const WORDS: &str = "The row's words were asked for twice";
const SHOTS: &str = "The walk's shots were not looked at";
const BAR: &str = "Ticked items";
const STARTED: &str = "Started Retro fixes for Snooze a Job until a pull request lands";
/// Two items whose fixes land in Armada, whose repository keeps a cleanup queue.
const NOTICE: &str = "A notice named a slot nobody held";
const WRONG_SLOT: &str = "The walk was built from the wrong slot";

/// `done-card`'s Job with its retro open beside the thread.
fn opened(cx: &mut gpui::TestAppContext) -> (gpui::Entity<JobView>, &mut gpui::VisualTestContext) {
    let (view, cx) = rooted_job(cx, "done-card", JOB, size(px(1600.), px(1600.)), |_| {});
    view.update_in(cx, |view, window, cx| view.open_retro(&JOB.into(), window, cx));
    redraw(cx);
    assert!(drawn(cx, Role::List, "Retro items"), "the retro is open");
    (view, cx)
}

fn press(cx: &mut gpui::VisualTestContext, role: Role, name: &str) {
    let at = cx
        .update(|window, cx| cx.try_global::<crate::labels::LabelBook>().and_then(|book| book.find(window.window_handle().window_id(), role, name).map(|one| one.bounds)))
        .unwrap_or_else(|| panic!("{name} is drawn"));
    cx.simulate_click(at.center(), gpui::Modifiers::none());
    redraw(cx);
}

fn keys(cx: &mut gpui::VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    redraw(cx);
}

/// What was posted to `/lessons/session`, each body read.
fn together(view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext) -> Vec<Vec<String>> {
    view.read_with(cx, |view, _| {
        view.mock_posted
            .iter()
            .filter(|(path, _)| path == "/lessons/session")
            .map(|(_, body)| ipc::decode::<StartLessonsSession>("StartLessonsSession", body.as_bytes()).expect("a start_lessons_session body").lesson_ids)
            .collect()
    })
}

fn alone(view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext) -> Vec<String> {
    view.read_with(cx, |view, _| view.mock_posted.iter().map(|(path, _)| path.clone()).filter(|path| path.ends_with("/session") && path != "/lessons/session").collect())
}

#[gpui::test]
fn a_tick_shows_the_bar_and_clear_hides_it(cx: &mut gpui::TestAppContext) {
    let (_, cx) = opened(cx);
    assert!(!drawn(cx, Role::Toolbar, BAR), "no bar while nothing is ticked");
    assert!(!drawn(cx, Role::CheckBox, "Tick The list reads its records through one cache"), "an item for future Jobs has no tick");
    assert!(drawn(cx, Role::Button, "Keep the line: The list reads its records through one cache"), "and keeps its own acts");
    assert!(drawn(cx, Role::Button, &format!("File: {STRANDED}")) && drawn(cx, Role::Button, &format!("Resolve alone: {STRANDED}")));
    assert!(!drawn(cx, Role::Button, &format!("Resolve now: {STRANDED}")), "Resolve now is gone");

    press(cx, Role::CheckBox, &format!("Tick {SHOTS}"));
    assert!(drawn(cx, Role::Toolbar, BAR) && drawn(cx, Role::Button, "Start one Job"));
    press(cx, Role::Button, "Clear");
    assert!(!drawn(cx, Role::Toolbar, BAR), "Clear unticks every item and the bar goes");
}

#[gpui::test]
fn start_one_job_posts_every_ticked_id_and_each_item_names_the_job(cx: &mut gpui::TestAppContext) {
    let (view, cx) = opened(cx);
    press(cx, Role::CheckBox, &format!("Tick {SHOTS}"));
    press(cx, Role::CheckBox, &format!("Tick {STRANDED}"));
    press(cx, Role::Button, "Start one Job");
    assert_eq!(together(&view, cx), [vec!["mock-42:1:0".to_string(), "mock-42:1:4".to_string()]], "one post, every ticked id in the retro's order");
    assert!(alone(&view, cx).is_empty(), "and no Job alone");
    assert!(drawn(cx, Role::Button, STARTED), "each ticked item says the Job it was given");
    assert!(!drawn(cx, Role::CheckBox, &format!("Tick {STRANDED}")), "and takes no tick now");
    assert!(drawn(cx, Role::Toolbar, BAR) && drawn(cx, Role::Button, "Open Retro fixes for Snooze a Job until a pull request lands"), "the bar names the Job");
    assert!(drawn(cx, Role::Button, &format!("Resolve alone: {WORDS}")), "the unticked item is still open");
    press(cx, Role::CheckBox, &format!("Tick {WORDS}"));
    assert!(drawn(cx, Role::Button, "Start one Job"), "a new tick starts a new set");
}

#[gpui::test]
fn resolve_alone_posts_one_item(cx: &mut gpui::TestAppContext) {
    let (view, cx) = opened(cx);
    press(cx, Role::CheckBox, &format!("Tick {STRANDED}"));
    press(cx, Role::Button, &format!("Resolve alone: {WORDS}"));
    assert_eq!(alone(&view, cx), [format!("/lessons/{}/session", encoded("mock-42:1:1"))]);
    assert!(together(&view, cx).is_empty());
    assert!(drawn(cx, Role::Toolbar, BAR), "the ticked item stays ticked");
}

#[gpui::test]
fn space_ticks_the_focused_card_cmd_return_presses_and_esc_clears_before_it_closes(cx: &mut gpui::TestAppContext) {
    let (view, cx) = opened(cx);
    view.update_in(cx, |view, window, cx| view.retro_key(&JOB.into(), true, window, cx));
    keys(cx, "space");
    assert!(drawn(cx, Role::Toolbar, BAR), "Space ticks the card with the keys");
    keys(cx, "space");
    assert!(!drawn(cx, Role::Toolbar, BAR), "and again unticks it");
    keys(cx, "space");
    keys(cx, "escape");
    assert!(!drawn(cx, Role::Toolbar, BAR) && drawn(cx, Role::List, "Retro items"), "Esc clears the ticks and the retro stays");
    keys(cx, "space");
    keys(cx, "cmd-enter");
    assert_eq!(together(&view, cx), [vec!["mock-42:1:0".to_string()]], "⌘↩ presses the bar");
    keys(cx, "escape");
    keys(cx, "escape");
    assert!(!drawn(cx, Role::List, "Retro items"), "with nothing to clear, Esc closes the retro");
}

#[gpui::test]
fn the_press_reads_file_for_cleanup_while_every_ticked_item_has_a_cleanup_queue(cx: &mut gpui::TestAppContext) {
    let (_, cx) = opened(cx);
    press(cx, Role::CheckBox, &format!("Tick {NOTICE}"));
    assert!(drawn(cx, Role::Button, "File for cleanup") && !drawn(cx, Role::Button, "Start one Job"));
    press(cx, Role::CheckBox, &format!("Tick {SHOTS}"));
    assert!(drawn(cx, Role::Button, "Start one Job"), "an item in a repository with no queue goes to one Job");
    press(cx, Role::CheckBox, &format!("Tick {SHOTS}"));
    assert!(drawn(cx, Role::Button, "File for cleanup"));
}

#[gpui::test]
fn file_for_cleanup_posts_the_ticked_ids_and_each_item_wears_its_issue(cx: &mut gpui::TestAppContext) {
    let (view, cx) = opened(cx);
    press(cx, Role::CheckBox, &format!("Tick {NOTICE}"));
    press(cx, Role::CheckBox, &format!("Tick {WRONG_SLOT}"));
    press(cx, Role::Button, "File for cleanup");
    assert_eq!(together(&view, cx), [vec!["mock-42:1:5".to_string(), "mock-42:1:6".to_string()]], "the same one post");
    assert!(drawn(cx, Role::Label, "armada-x1k3") && drawn(cx, Role::Label, "armada-c7q2"), "each item wears its issue");
    assert!(!drawn(cx, Role::Status, "Filed as armada-x1k3"), "the chip says it once");
    assert!(!drawn(cx, Role::Toolbar, BAR), "no Job to name, so the bar goes");
    assert!(!drawn(cx, Role::CheckBox, &format!("Tick {NOTICE}")), "and the item takes no tick now");
}

#[test]
fn an_issue_chip_says_whether_the_item_was_filed_or_added() {
    let filed = |how| ipc::LessonFiled { lesson_id: "mock-42:1:5".into(), issue: "armada-c7q2".into(), how };
    assert_eq!(super::filed_tip(&filed(ipc::FiledHow::Filed)), "Filed for the Cleanup Job");
    assert_eq!(super::filed_tip(&filed(ipc::FiledHow::Added)), "Added to armada-c7q2");
}
