//! The retro pane: ticks on its rows, the foot bar's press both ways, and Resolve alone in an opened item.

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
/// The retro's items, in the side panes' list layout.
const ITEMS: &str = "Retro";

/// `done-card`'s Job with its retro open beside the thread.
fn opened(cx: &mut gpui::TestAppContext) -> (gpui::Entity<JobView>, &mut gpui::VisualTestContext) {
    let (view, cx) = rooted_job(cx, "done-card", JOB, size(px(1600.), px(1600.)), |_| {});
    view.update_in(cx, |view, window, cx| view.open_retro(&JOB.into(), window, cx));
    redraw(cx);
    assert!(drawn(cx, Role::List, ITEMS), "the retro is open");
    (view, cx)
}

fn press(cx: &mut gpui::VisualTestContext, role: Role, name: &str) {
    let at = cx
        .update(|window, cx| cx.try_global::<crate::labels::LabelBook>().and_then(|book| book.find(window.window_handle().window_id(), role, name).map(|one| one.bounds)))
        .unwrap_or_else(|| panic!("{name} is drawn"));
    cx.simulate_click(at.center(), gpui::Modifiers::none());
    redraw(cx);
}

/// The list holds the keys, as after a press that is drawn no more.
fn listed(view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext) -> bool {
    view.update_in(cx, |view, window, cx| {
        view.pages.get(JOB).is_some_and(|page| page.keys.spot(&format!("side-list:{}", super::super::side_list::Tab::Retro.id()), cx).focus.is_focused(window))
    })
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
    let (view, cx) = opened(cx);
    assert!(!drawn(cx, Role::Toolbar, BAR), "no bar while nothing is ticked");
    assert!(!drawn(cx, Role::CheckBox, "Tick The list reads its records through one cache"), "an item for future Jobs has no tick");
    press(cx, Role::Button, "The list reads its records through one cache");
    press(cx, Role::Button, STRANDED);
    assert!(drawn(cx, Role::Button, "Keep the line: The list reads its records through one cache"), "and keeps its own acts");
    assert!(drawn(cx, Role::Button, &format!("File: {STRANDED}")) && drawn(cx, Role::Button, &format!("Resolve alone: {STRANDED}")));
    assert!(!drawn(cx, Role::Button, &format!("Resolve now: {STRANDED}")), "Resolve now is gone");

    press(cx, Role::CheckBox, &format!("Tick {SHOTS}"));
    assert!(drawn(cx, Role::Toolbar, BAR) && drawn(cx, Role::Button, "Start one Job"));
    press(cx, Role::Button, "Clear");
    assert!(!drawn(cx, Role::Toolbar, BAR), "Clear unticks every item and the bar goes");
    assert!(listed(&view, cx), "the press went with the bar, so the list has the keys");
}

#[gpui::test]
fn start_one_job_posts_every_ticked_id_and_each_item_names_the_job(cx: &mut gpui::TestAppContext) {
    let (view, cx) = opened(cx);
    press(cx, Role::CheckBox, &format!("Tick {SHOTS}"));
    press(cx, Role::CheckBox, &format!("Tick {STRANDED}"));
    press(cx, Role::Button, "Start one Job");
    assert_eq!(together(&view, cx), [vec!["mock-42:1:0".to_string(), "mock-42:1:4".to_string()]], "one post, every ticked id in the retro's order");
    assert!(alone(&view, cx).is_empty(), "and no Job alone");
    press(cx, Role::Button, SHOTS);
    assert!(drawn(cx, Role::Button, STARTED), "each ticked item says the Job it was given");
    assert!(!drawn(cx, Role::CheckBox, &format!("Tick {STRANDED}")), "and takes no tick now");
    assert!(drawn(cx, Role::Toolbar, BAR) && drawn(cx, Role::Button, "Open Retro fixes for Snooze a Job until a pull request lands"), "the bar names the Job");
    press(cx, Role::Button, WORDS);
    assert!(drawn(cx, Role::Button, &format!("Resolve alone: {WORDS}")), "the unticked item is still open");
    press(cx, Role::CheckBox, &format!("Tick {WORDS}"));
    assert!(drawn(cx, Role::Button, "Start one Job"), "a new tick starts a new set");
}

#[gpui::test]
fn resolve_alone_posts_one_item(cx: &mut gpui::TestAppContext) {
    let (view, cx) = opened(cx);
    press(cx, Role::CheckBox, &format!("Tick {STRANDED}"));
    press(cx, Role::Button, WORDS);
    press(cx, Role::Button, &format!("Resolve alone: {WORDS}"));
    assert_eq!(alone(&view, cx), [format!("/lessons/{}/session", encoded("mock-42:1:1"))]);
    assert!(together(&view, cx).is_empty());
    assert!(drawn(cx, Role::Toolbar, BAR), "the ticked item stays ticked");
}

#[gpui::test]
fn space_ticks_the_row_with_the_keys_cmd_return_presses_and_esc_clears_before_it_closes(cx: &mut gpui::TestAppContext) {
    let (view, cx) = opened(cx);
    // A press on the row gives the list the keys, on that row.
    press(cx, Role::Button, STRANDED);
    keys(cx, "space");
    assert!(drawn(cx, Role::Toolbar, BAR), "Space ticks the row with the keys");
    keys(cx, "space");
    assert!(!drawn(cx, Role::Toolbar, BAR), "and again unticks it");
    keys(cx, "space");
    keys(cx, "escape");
    assert!(!drawn(cx, Role::Toolbar, BAR) && drawn(cx, Role::List, ITEMS), "Esc clears the ticks and the retro stays");
    keys(cx, "space");
    keys(cx, "cmd-enter");
    assert_eq!(together(&view, cx), [vec!["mock-42:1:0".to_string()]], "⌘↩ presses the bar");
    keys(cx, "escape");
    keys(cx, "escape");
    assert!(!drawn(cx, Role::List, ITEMS), "with nothing to clear, Esc closes the retro");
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

/// The mock's queue takes this long over each item.
fn one_item_files(cx: &mut gpui::VisualTestContext) {
    cx.executor().advance_clock(crate::mock::FILING_EACH);
    cx.run_until_parked();
    redraw(cx);
}

#[gpui::test]
fn file_for_cleanup_shows_filing_at_once_and_each_row_steps_to_its_issue(cx: &mut gpui::TestAppContext) {
    let (view, cx) = opened(cx);
    press(cx, Role::CheckBox, &format!("Tick {NOTICE}"));
    press(cx, Role::CheckBox, &format!("Tick {WRONG_SLOT}"));
    press(cx, Role::Button, "File for cleanup");
    assert_eq!(together(&view, cx), [vec!["mock-42:1:5".to_string(), "mock-42:1:6".to_string()]], "the same one post");
    assert!(drawn(cx, Role::Button, "Filing") && !drawn(cx, Role::Button, "Clear"), "the press says it is working");
    assert!(listed(&view, cx), "Filing takes no keys, so the list has them");
    assert!(drawn(cx, Role::Status, &format!("Filing {NOTICE}")) && drawn(cx, Role::Status, &format!("Filing {WRONG_SLOT}")));
    assert!(!drawn(cx, Role::CheckBox, &format!("Tick {NOTICE}")), "and the item takes no tick now");

    one_item_files(cx);
    assert!(drawn(cx, Role::Label, "armada-x1k3") && !drawn(cx, Role::Status, &format!("Filing {NOTICE}")), "the first lands");
    assert!(drawn(cx, Role::Status, &format!("Filing {WRONG_SLOT}")) && drawn(cx, Role::Button, "Filing"), "the second is still filing");

    one_item_files(cx);
    assert!(drawn(cx, Role::Label, "armada-c7q2"), "each item wears its issue");
    assert!(!drawn(cx, Role::Status, "Filed as armada-x1k3"), "the chip says it once");
    assert!(!drawn(cx, Role::Toolbar, BAR), "no Job to name and nothing filing, so the bar goes");
}

#[test]
fn a_read_that_says_refused_puts_fleets_reason_on_the_row_and_one_still_filing_reads_again() {
    let mut retro = ipc::decode::<ipc::Retro>("Retro", include_bytes!("../../fixtures/done-card-retro.json")).expect("the fixture");
    let filed = |id: &str, how, why: Option<&str>| ipc::LessonFiled { lesson_id: id.into(), how, issue: None, why: why.map(Into::into) };
    for item in &mut retro.items {
        item.cleanup_filing = match item.id.as_str() {
            "mock-42:1:5" => Some(filed("mock-42:1:5", ipc::FiledHow::Refused, Some("bd: database is locked"))),
            "mock-42:1:6" => Some(filed("mock-42:1:6", ipc::FiledHow::Filing, None)),
            _ => None,
        };
    }
    let mut held = super::RetroHeld { read: Some(Ok(retro)), ..Default::default() };
    assert!(held.filing_read(), "one is still filing, so the retro is read again");
    assert_eq!(held.said.get("mock-42:1:5").map(|why| why.to_string()).as_deref(), Some("bd: database is locked"));
    assert!(!held.filed.contains_key("mock-42:1:5"), "the refused row is open again, with no Filing");
}

#[test]
fn an_issue_chip_says_whether_the_item_was_filed_or_added() {
    let filed = |how| ipc::LessonFiled { lesson_id: "mock-42:1:5".into(), how, issue: Some("armada-c7q2".into()), why: None };
    assert_eq!(super::filed_tip(&filed(ipc::FiledHow::Filed)), "Filed for the Cleanup Job");
    assert_eq!(super::filed_tip(&filed(ipc::FiledHow::Added)), "Added to armada-c7q2");
}
