//! The walk of Show more on a feature's page: every card stops at five rows and a row at three lines; a card holding more has a
//! footer with Show more, which opens the section on its own with Find; Return opens a row in full; Esc twice comes back. On
//! `features::mock::crowded`.

use super::{step, Step, Verb};
use crate::features::mock::CROWDED_LONG;

pub static STEPS: [Step; 9] = [
    step("Every card stops at five rows. Code holds more, so a band under its fifth row has Show more", Verb::Widen(1280), "region", "Code"),
    step("Tickets holds two, so its card has no footer", Verb::Absent("button", "Show more: Tickets"), "region", "Tickets"),
    step("A row stops at three lines, with an ellipsis", Verb::Wheel("region", "Who worked on it", 760), "option", CROWDED_LONG),
    step("Decisions holds more too. Show more opens the section on its own; Return presses it when the footer has the keys", Verb::Wheel("region", "Decisions", 400), "button", "Show more: Decisions"),
    step("The section in place of the page: Esc back, where it is, Find, and every decision, newest first, each at three lines", Verb::Open("button", "Show more: Decisions"), "heading", "Start a Job › Decisions"),
    step("Find keeps the rows that hold what he types, and keeps the words for next time", Verb::Type("picker"), "searchbox", "Find in Decisions"),
    step("Return takes the keys to the rows", Verb::Key("enter"), "listbox", "Decisions"),
    step("↓ moves, and Return opens the row in full, with the Job it was settled in", Verb::Keys(&["down", "enter"]), "article", CROWDED_LONG),
    step("Esc closes the row, and Esc again goes back to the page, the keys on the card's Show more", Verb::Keys(&["escape", "escape"]), "button", "Show more: Decisions"),
];
