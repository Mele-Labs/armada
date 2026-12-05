//! What it worked with, the retro's part after its items, on `done-card`: each feature and design entry with its
//! suggestion, ticks, Talk it over, Hand over and the rows the Job then holds, and on `retro-worked-empty` a Job that
//! touched nothing catalogued.

use super::{part, press_on, step, Screen, Step, Verb};

const JOB: &str = "Snooze a Job until a pull request lands";
const PART: &str = "What it worked with";

pub static STEPS: [Step; 17] = [
    press_on("A Job that said it is done holds its retro on the done card", "row", JOB, "button", "Retro"),
    press_on("The retro opens beside the thread", "button", "Retro", "list", "Retro items"),
    step("What it worked with comes after the items: each feature and design entry the Job read or changed", Verb::Lead("region", "Retro"), "region", PART),
    step("Each row carries its kind's glyph, and a chip says Read or Changed. The chip's tooltip says how Fleet knows", Verb::Hover, "label", "Changed: Snooze a Job"),
    step("Under each row, one suggestion: a feature section, a house pattern or a doc, its words, and where it lands", Verb::Look, "listitem", "Jobs list"),
    step("Nothing is ticked, so Hand over waits", Verb::Hover, "button", "Hand over"),
    step("A tick tints the suggestion", Verb::Press, "checkbox", "Tick Test section for Snooze a Job"),
    press_on("A second suggestion ticked, the house pattern", "checkbox", "Tick House pattern for Jobs list", "listitem", "Jobs list"),
    step("A design entry's doc, in this repository's own docs", Verb::Lead("region", "Retro"), "listitem", "Chip"),
    step("Ticked too", Verb::Press, "checkbox", "Tick Doc for Chip"),
    press_on("Talk it over puts a suggestion in the Job's message box, to go over it with the Job", "button", "Talk it over: Observe section for Merge queue", "textbox", "Message"),
    press_on("Hand over gives the ticked ones to this Job. Each says it is with the Job until it lands", "button", "Hand over", "status", "With this Job until it lands: Test section for Snooze a Job"),
    step("The Job holds the doc too; what was not ticked can still be ticked and handed", Verb::Lead("region", "Retro"), "status", "With this Job until it lands: Doc for Chip"),
    part("A Job that touched nothing catalogued", Screen::Jobs, "retro-worked-empty", "row", JOB),
    press_on("Its done card holds the retro", "row", JOB, "button", "Retro"),
    press_on("Its retro opens beside the thread", "button", "Retro", "list", "Retro items"),
    step("The part says it read and changed nothing catalogued, and has no Hand over", Verb::Lead("region", "Retro"), "status", "No feature or design entry read or changed"),
];
