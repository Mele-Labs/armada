//! What a Job proposes for the Project tab, pinned commands and open decisions, on the mock project Shop: what is drawn, and
//! what each press sends.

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
    assert_eq!(sent(&board, cx), [Sent::RunPinned { id: "seed".into(), confirmed: true }]);
    assert!(!drawn(cx, Role::Dialog, "Run Seed the shop?"));
    press(cx, Role::Button, "Run Seed the shop");
    assert!(!drawn(cx, Role::Dialog, "Run Seed the shop?"), "confirmed once, one press runs it");
    assert_eq!(sent(&board, cx).last(), Some(&Sent::RunPinned { id: "seed".into(), confirmed: false }));
}

#[gpui::test]
fn a_pin_that_does_not_ask_runs_on_the_press(cx: &mut TestAppContext) {
    let (board, cx) = shop(cx);
    press(cx, Role::Button, "Run Open the storybook");
    assert!(!drawn(cx, Role::Dialog, "Run Open the storybook?"));
    assert_eq!(sent(&board, cx), [Sent::RunPinned { id: "storybook".into(), confirmed: false }]);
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
