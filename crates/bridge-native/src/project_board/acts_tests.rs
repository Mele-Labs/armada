//! What a Job proposes for the Project tab, pinned commands and open decisions, on the mock project Shop: what is drawn, and
//! what each press sends.

use std::collections::BTreeMap;

use gpui::{prelude::*, Entity, Role, TestAppContext, VisualTestContext};

use super::acts::{with_layout, Sent};
use super::board::Board;
use super::layout::BlockKind;
use super::presets;
use super::tests::{drawn, press, ready, redraw, Rooted};

/// The mock board of Shop, read and drawn in a window tall enough for every block.
fn shop(cx: &mut TestAppContext) -> (Entity<Board>, &mut VisualTestContext) {
    ready(cx);
    let mut held = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let board = cx.new(|cx| Board::mock_shop(None, window, cx));
        held = Some(board.clone());
        Rooted(board.into())
    });
    cx.update(|window, _| window.activate_window());
    cx.simulate_resize(gpui::size(gpui::px(1280.), gpui::px(2600.)));
    redraw(cx);
    (held.expect("the board was made"), cx)
}

fn sent(board: &Entity<Board>, cx: &mut VisualTestContext) -> Vec<Sent> {
    board.read_with(cx, |board, _| board.acts.sent.clone())
}

#[gpui::test]
fn a_proposed_panel_is_drawn_with_the_jobs_name_and_approve_and_dismiss_send_its_answer(cx: &mut TestAppContext) {
    let (board, cx) = shop(cx);
    assert!(drawn(cx, Role::Region, "Orders per hour"), "the proposed panel stands on the board");
    assert!(drawn(cx, Role::Label, "Proposed by Add order metrics"));
    assert!(drawn(cx, Role::Button, "Approve the panel Orders per hour"));
    press(cx, Role::Button, "Dismiss the panel Orders per hour");
    assert_eq!(sent(&board, cx), [Sent::Dismiss("proposal-orders".into())]);
    assert!(!drawn(cx, Role::Region, "Orders per hour"), "a dismissed panel leaves the board");

    assert!(!drawn(cx, Role::Button, "Run Clear the cache"), "a proposed pin has no Run until it is approved");
    press(cx, Role::Button, "Approve the pinned command Clear the cache");
    assert_eq!(sent(&board, cx).last(), Some(&Sent::Approve("proposal-cache".into())));
    assert!(drawn(cx, Role::Button, "Run Clear the cache"), "approved, it is a pinned command with Run");
    assert!(!drawn(cx, Role::Label, "Proposed by Speed up the product page"));
}

#[gpui::test]
fn a_pin_that_asks_first_shows_its_line_and_once_run_runs_on_one_press(cx: &mut TestAppContext) {
    let (board, cx) = shop(cx);
    press(cx, Role::Button, "Run Seed the shop");
    assert!(drawn(cx, Role::Dialog, "Run Seed the shop?"), "the first run asks");
    assert!(drawn(cx, Role::Label, "npm run seed -- --products 50"), "with the exact line it runs");
    assert!(sent(&board, cx).is_empty(), "nothing has run");
    press(cx, Role::Button, "Run");
    assert_eq!(sent(&board, cx), [Sent::RunPinned { id: "seed".into(), confirmed: true, inputs: BTreeMap::new() }]);
    assert!(!drawn(cx, Role::Dialog, "Run Seed the shop?"));
    press(cx, Role::Button, "Run Seed the shop");
    assert!(!drawn(cx, Role::Dialog, "Run Seed the shop?"), "confirmed once, one press runs it");
    assert_eq!(sent(&board, cx).last(), Some(&Sent::RunPinned { id: "seed".into(), confirmed: false, inputs: BTreeMap::new() }));
}

#[gpui::test]
fn a_pin_that_does_not_ask_runs_on_the_press(cx: &mut TestAppContext) {
    let (board, cx) = shop(cx);
    press(cx, Role::Button, "Run Open the storybook");
    assert!(!drawn(cx, Role::Dialog, "Run Open the storybook?"));
    assert_eq!(sent(&board, cx), [Sent::RunPinned { id: "storybook".into(), confirmed: false, inputs: BTreeMap::new() }]);
}

fn values(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect()
}

#[gpui::test]
fn a_pin_with_inputs_opens_its_form_and_the_confirm_shows_the_line_with_his_values_and_where_it_runs(cx: &mut TestAppContext) {
    let (board, cx) = shop(cx);
    press(cx, Role::Button, "Run Deploy to QA");
    assert!(drawn(cx, Role::Form, "Values for Deploy to QA"), "Run opens the form under the pin");
    assert!(drawn(cx, Role::TextInput, "Branch of Deploy to QA"), "a field for an input with no choices");
    assert!(drawn(cx, Role::ComboBox, "Variant of Deploy to QA"), "a select for one with choices, on its default");
    assert!(!drawn(cx, Role::Dialog, "Run Deploy to QA?"));
    press(cx, Role::Button, "Run Deploy to QA with these values");
    assert!(drawn(cx, Role::Form, "Values for Deploy to QA"), "Run waits for a branch, which has no default");

    cx.simulate_input("feature/cart-timer");
    redraw(cx);
    press(cx, Role::ComboBox, "Variant of Deploy to QA");
    press(cx, Role::MenuItemCheckBox, "10");
    press(cx, Role::Button, "Run Deploy to QA with these values");
    assert!(!drawn(cx, Role::Form, "Values for Deploy to QA"), "sent, the form goes");
    assert!(drawn(cx, Role::Dialog, "Run Deploy to QA?"), "its first run asks");
    assert!(drawn(cx, Role::Label, "npm run deploy -- --variant 10"), "with the line his values make");
    let at = super::mock::commit("feature/cart-timer");
    assert!(drawn(cx, Role::Label, &format!("Runs in the copy of branch feature/cart-timer at {at}")), "and where it runs, at the commit the branch is at");
    assert!(sent(&board, cx).is_empty(), "nothing has run");

    press(cx, Role::Button, "Run");
    assert_eq!(sent(&board, cx), [Sent::RunPinned { id: "deploy-qa".into(), confirmed: true, inputs: values(&[("branch", "feature/cart-timer"), ("variant", "10")]) }]);
    press(cx, Role::Button, "Run Deploy to QA");
    cx.simulate_input("feature/cart-timer");
    redraw(cx);
    press(cx, Role::Button, "Run Deploy to QA with these values");
    assert!(!drawn(cx, Role::Dialog, "Run Deploy to QA?"), "confirmed once, the next run goes at once");
    assert_eq!(sent(&board, cx).last(), Some(&Sent::RunPinned { id: "deploy-qa".into(), confirmed: false, inputs: values(&[("branch", "feature/cart-timer"), ("variant", "0")]) }));
}

#[gpui::test]
fn a_pin_that_asks_every_run_shows_its_dry_run_before_each_run_and_cancel_sends_nothing(cx: &mut TestAppContext) {
    let (board, cx) = shop(cx);
    press(cx, Role::Button, "Run Pull scrubbed data");
    assert!(drawn(cx, Role::ComboBox, "Environment of Pull scrubbed data"));
    press(cx, Role::Button, "Run Pull scrubbed data with these values");
    assert!(drawn(cx, Role::Dialog, "Run Pull scrubbed data?"), "it asks");
    assert!(drawn(cx, Role::Label, "npm run data:copy -- --to qa-2"), "the line on the default");
    assert!(drawn(cx, Role::Log, "Dry run of Pull scrubbed data"), "with what its dry run printed");
    assert!(drawn(cx, Role::Image, "Exited with code 0"));
    press(cx, Role::Button, "Cancel");
    assert!(!drawn(cx, Role::Dialog, "Run Pull scrubbed data?"));
    assert!(sent(&board, cx).is_empty(), "Cancel sends nothing");

    for _ in 0..2 {
        press(cx, Role::Button, "Run Pull scrubbed data");
        press(cx, Role::Button, "Run Pull scrubbed data with these values");
        assert!(drawn(cx, Role::Dialog, "Run Pull scrubbed data?"), "every run asks, after a yes too");
        press(cx, Role::Button, "Run");
    }
    let run = Sent::RunPinned { id: "pull-data".into(), confirmed: true, inputs: values(&[("target", "qa-2")]) };
    assert_eq!(sent(&board, cx), [run.clone(), run]);
}

#[test]
fn the_mock_puts_a_value_in_as_one_shell_word_as_fleet_does() {
    let line = super::mock::filled("deploy {branch} --variant {variant}", &values(&[("branch", "it's mine; rm -rf /"), ("variant", "10")]));
    assert_eq!(line, r#"deploy 'it'"'"'s mine; rm -rf /' --variant 10"#);
}

#[gpui::test]
fn settling_a_decision_sends_the_outcome_typed_and_it_goes_behind_show_settled(cx: &mut TestAppContext) {
    let (board, cx) = shop(cx);
    let question = "Which payment provider takes refunds?";
    press(cx, Role::Button, &format!("Settle {question}"));
    assert!(drawn(cx, Role::TextInput, &format!("Outcome of {question}")), "Settle opens the field");
    cx.simulate_input("The provider that took the payment");
    redraw(cx);
    cx.simulate_keystrokes("enter");
    redraw(cx);
    assert_eq!(sent(&board, cx), [Sent::Settle { id: "refunds".into(), outcome: "The provider that took the payment".into() }]);
    let settled = format!("{question}, The provider that took the payment");
    assert!(!drawn(cx, Role::ListItem, &settled), "settled ones wait behind the toggle");
    press(cx, Role::Button, "Show settled");
    assert!(drawn(cx, Role::ListItem, &settled));
}

#[gpui::test]
fn a_settle_a_job_proposed_is_drawn_with_its_outcome_and_approved_like_any_proposal(cx: &mut TestAppContext) {
    let (board, cx) = shop(cx);
    let question = "Do guest carts expire after a day or a week?";
    assert!(drawn(cx, Role::Label, "Proposed by Cart cleanup"));
    assert!(drawn(cx, Role::Button, &format!("Cart cleanup, Settle {question}")), "Needs you lists it");
    press(cx, Role::Button, &format!("Approve settling {question}"));
    assert_eq!(sent(&board, cx), [Sent::Approve("proposal-carts".into())]);
    press(cx, Role::Button, "Show settled");
    assert!(drawn(cx, Role::ListItem, &format!("{question}, A week, then the cart is emptied")));
    assert!(!drawn(cx, Role::Button, &format!("Cart cleanup, Settle {question}")), "answered, it leaves Needs you");
}

#[test]
fn a_layout_that_only_adds_blocks_keeps_the_board_and_one_that_moves_them_is_drawn_as_proposed() {
    let now = presets::preset(presets::Kind::Web);
    let mut adds = now.clone();
    adds.append_below(&[BlockKind::Decisions]);
    let (shown, added, moved) = with_layout(&now, &adds.to_wire(&[]));
    assert_eq!((added, moved), (vec![BlockKind::Decisions], false));
    assert_eq!(shown.blocks.len(), now.blocks.len() + 1);
    let moves = presets::preset(presets::Kind::Compiled);
    let (shown, added, moved) = with_layout(&now, &moves.to_wire(&[]));
    assert!(added.is_empty() && moved, "a board with its blocks moved is drawn as proposed");
    assert_eq!(shown, moves);
}

#[test]
fn an_act_on_a_proposal_or_a_decision_names_its_project_and_item_encoded() {
    assert_eq!(super::wire::item_path("my shop", "proposals", "a/b", "approve"), "/projects/project/my%20shop/proposals/a%2Fb/approve");
    assert_eq!(super::wire::project_path("shop", "decisions"), "/projects/project/shop/decisions");
}
