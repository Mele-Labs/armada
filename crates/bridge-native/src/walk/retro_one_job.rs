//! The retro's items ticked and given to one Job, on `done-card`: the ticks, the bar at the pane's foot, Start one
//! Job and what it started, and Resolve alone on one item. Then two items whose fixes land in Armada, whose
//! repository keeps a cleanup queue: File for cleanup, each row Filing, and each item's issue as it lands.

use super::{press_on, step, Step, Verb};

const STRANDED: &str = "Tick A stranded write names no slot";
const SHOTS: &str = "Tick The walk's shots were not looked at";
const WORDS_ALONE: &str = "Resolve alone: The row's words were asked for twice";
const STARTED: &str = "Started Retro fixes for Snooze a Job until a pull request lands";
const NOTICE: &str = "Tick A notice named a slot nobody held";
const WRONG_SLOT: &str = "Tick The walk was built from the wrong slot";

pub static STEPS: [Step; 21] = [
    press_on("A Job that said it is done holds its retro on the done card", "row", "Snooze a Job until a pull request lands", "button", "Retro"),
    press_on("The retro opens beside the thread. Each of your items has a tick at its left", "button", "Retro", "checkbox", STRANDED),
    step("Items for future Jobs and the first mate have no tick, and keep their own acts", Verb::Look, "button", "Keep the line: The list reads its records through one cache"),
    step("Your acts are quiet: File, Drop, and Resolve alone apart at the far right", Verb::Hover, "button", WORDS_ALONE),
    press_on("A tick tints the card and brings the bar to the pane's foot", "checkbox", STRANDED, "toolbar", "Ticked items"),
    press_on("A second item ticked", "checkbox", SHOTS, "button", "Start one Job"),
    step("The press reads Start one Job, with its key", Verb::Hover, "button", "Start one Job"),
    press_on("Clear unticks every item, and the bar goes", "button", "Clear", "list", "Retro items"),
    step("No tick, no bar", Verb::Absent("toolbar", "Ticked items"), "list", "Retro items"),
    press_on("Ticked again, one by one", "checkbox", STRANDED, "checkbox", SHOTS),
    press_on("Both are ticked", "checkbox", SHOTS, "button", "Start one Job"),
    press_on("Start one Job gives both to one Job. Each item says so, and the bar names the Job", "button", "Start one Job", "button", STARTED),
    press_on("Resolve alone starts a Job on one item now", "button", WORDS_ALONE, "button", "Started Say which slot a stranded write came from"),
    step("That item takes no tick now", Verb::Absent("checkbox", "Tick The row's words were asked for twice"), "list", "Retro items"),
    step("Two items whose fixes land in Armada, which keeps a cleanup queue", Verb::Lead("list", "Retro items"), "checkbox", NOTICE),
    press_on("Ticked, the press reads File for cleanup", "checkbox", NOTICE, "button", "File for cleanup"),
    press_on("The second ticked, and the press is the same", "checkbox", WRONG_SLOT, "button", "File for cleanup"),
    press_on("The press says Filing at once, with no wait for beads", "button", "File for cleanup", "button", "Filing"),
    step("Each ticked row says Filing until its issue lands", Verb::Look, "status", "Filing The walk was built from the wrong slot"),
    step("Each lands in turn and wears its issue, and no Job starts", Verb::Later(4500), "label", "armada-x1k3"),
    step("One said the same as an open issue, so it was added to that issue", Verb::Hover, "label", "armada-c7q2"),
];
