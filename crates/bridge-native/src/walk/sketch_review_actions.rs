//! The sketch review actions walk: a sketch that asks takes Approve and Ask for changes in the review panel. He dismisses
//! it, the Job draws it again under the same title, and the new drawing asks again with both. His Dismiss was of the
//! drawing before (armada-hzdi).

use super::{press_on, step, Step, Verb};

pub static STEPS: [Step; 6] = [
    press_on("A Job that keeps a drawing among its artifacts", "row", "Edit the merge line", "button", "Add tab: Job column"),
    press_on("Its Artifacts tab", "button", "Add tab: Job column", "menuitem", "Artifacts"),
    press_on("", "menuitem", "Artifacts", "list", "Artifacts"),
    press_on("The drawing asks you. Approve and Ask for changes stand in its answer bar", "button", "Open sketch Step flow", "button", "Ask for changes"),
    press_on("Dismiss: the drawing asks no more", "button", "Dismiss", "list", "Artifacts"),
    step("The Job draws it again under the same title. The new drawing asks you, with Approve and Ask for changes", Verb::Answer("sheet-redrawn"), "button", "Ask for changes"),
];
