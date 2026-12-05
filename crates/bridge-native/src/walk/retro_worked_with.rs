//! What it worked with, the retro's part after its items, on `done-card`: each feature and design entry with its
//! suggestion, ticks, Talk it over, Send to the Job and the rows the Job then holds, and on `retro-worked-empty` a Job that
//! touched nothing catalogued. Before it, the retro's items in the layout the side panes' lists share: a kind's chip, Find, and an
//! item opened in place.

use super::{part, press_on, step, Screen, Step, Verb};

const JOB: &str = "Snooze a Job until a pull request lands";
const PART: &str = "What it worked with";

pub static STEPS: [Step; 26] = [
    press_on("A Job that said it is done holds its retro on the done card", "row", JOB, "button", "Retro"),
    press_on("The retro opens as a tab beside the thread", "button", "Retro", "tab", "Job column: Retro"),
    step("The items stand in the side panes' layout: Find and the Group menu, a chip for each kind, then the items under BACK AGAIN, YOU, FUTURE JOBS and FIRST MATE, one line each with its state at the right", Verb::Look, "list", "Retro"),
    press_on("A kind's chip lets only its items through", "tab", "Future Jobs", "button", "The list reads its records through one cache"),
    press_on("All again", "tab", "All", "list", "Retro"),
    step("\u{2318}F puts the caret in Find", Verb::Key("cmd-f"), "searchbox", "Find in Retro"),
    step("What is typed narrows the items to those whose title or words hold it", Verb::Typed("cache"), "button", "The list reads its records through one cache"),
    step("Esc clears it and gives the keys back to the rows", Verb::Key("escape"), "button", "The review waited for the build"),
    press_on("A press on an item opens it in place: its kind, its words, the fix, the rows of the record it cites and its acts", "button", "The review waited for the build", "group", "Details: The review waited for the build"),
    step("What it worked with comes after the items: each feature and design entry the Job read or changed", Verb::Lead("region", "Retro"), "region", PART),
    step("Each row carries its kind's glyph, and a chip says Read or Changed. The chip's tooltip says how Fleet knows", Verb::Hover, "label", "Changed: Snooze a Job"),
    step("Under each row, one suggestion: a feature section, a house pattern or a doc, its words, and where it lands", Verb::Look, "listitem", "Jobs list"),
    step("Nothing is ticked, so Send to the Job waits. Its tooltip says the Job writes the ticked updates before it lands", Verb::Hover, "button", "Send to the Job"),
    step("A tick tints the suggestion", Verb::Press, "checkbox", "Tick Test section for Snooze a Job"),
    press_on("A second suggestion ticked, the house pattern", "checkbox", "Tick House pattern for Jobs list", "listitem", "Jobs list"),
    step("A design entry's doc, in this repository's own docs", Verb::Lead("region", "Retro"), "listitem", "Chip"),
    step("Ticked too", Verb::Press, "checkbox", "Tick Doc for Chip"),
    press_on("Talk it over brings the thread forward with a suggestion in its message box, to go over it with the Job", "button", "Talk it over: Observe section for Merge queue", "textbox", "Message"),
    press_on("The retro's tab brings it back, the ticks kept", "tab", "Job column: Retro", "region", "Retro"),
    step("Send to the Job stands in view again", Verb::Lead("region", "Retro"), "button", "Send to the Job"),
    press_on("Send to the Job gives it the ticked ones. Each says it is with the Job until it lands", "button", "Send to the Job", "status", "With this Job until it lands: Test section for Snooze a Job"),
    step("The Job holds the doc too; what was not ticked can still be ticked and sent", Verb::Lead("region", "Retro"), "status", "With this Job until it lands: Doc for Chip"),
    part("A Job that touched nothing catalogued", Screen::Jobs, "retro-worked-empty", "row", JOB),
    press_on("Its done card holds the retro", "row", JOB, "button", "Retro"),
    press_on("Its retro opens as a tab beside the thread", "button", "Retro", "tab", "Job column: Retro"),
    step("The part says it read and changed nothing catalogued, and has no Send to the Job", Verb::Lead("region", "Retro"), "status", "No feature or design entry read or changed"),
];
