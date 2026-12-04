//! A document a Job wrote as blocks, read natively in the reader: its head and what changed, a note lit with its words,
//! the contents going to a section, and a pick sent from its takes; then a longer one, the design page written as blocks,
//! with wide tables, prose beside code and two pull request cards. The documents are the mock's (`blocks-check-bay.json`,
//! `blocks-better-way-of-working.json`).

use super::{press_on, step, Step, Verb};

const JOB: &str = "Write up the Check bay's first week";
const CARD: &str = "Document: Sample: a living document, Revision 4";
const DESIGN: &str = "Reader: A better way of working in Armada";

pub static STEPS: &[Step] = &[
    press_on("A Job that wrote its findings as a document", "row", JOB, "article", CARD),
    step("A wide window leaves room for the contents and the notes", Verb::Widen(2400), "article", CARD),
    step("Open reads it in the reader, drawn from its blocks", Verb::OpenIn(CARD, "Open"), "region", "Reader: Sample: a living document"),
    step("The title, one quiet line, and what this revision changed", Verb::Look, "label", "3 changes since revision 3"),
    step("Show unfolds the Job's lines for what changed", Verb::Open("button", "Show what changed"), "list", "What changed"),
    step("A note stands level with its words; the pointer on it lights the words and the line", Verb::Hover, "button", "Note on \u{201c}a median of 48 seconds\u{201d}"),
    step("The other note lights its own words and line", Verb::Hover, "button", "Note on \u{201c}142 of 151 cars\u{201d}"),
    step("A contents entry goes to its section", Verb::Open("button", "Go to Every check run"), "button", "Go to Every check run"),
    step("The takes sit at Decide, the Job's pick first", Verb::Open("button", "Go to Decide"), "radiogroup", "How many check bays?"),
    step("Pick a take", Verb::Press, "radio", "Two bays"),
    step("Send pick sends it to the Job", Verb::Open("button", "Send pick"), "status", "You picked Two bays"),
    step("The Job's other document opens from its artifacts", Verb::Open("button", "Open page A better way of working in Armada"), "region", DESIGN),
    step("Decisions: a wide table, its longer words wrapping in their columns", Verb::Open("button", "Go to Decisions"), "button", "Go to Decisions"),
    step("Prose beside code on a grid, and a table of keys", Verb::Open("button", "Go to The Job decides the layout"), "button", "Go to The Job decides the layout"),
    step("Two pull request cards side by side", Verb::Open("button", "Go to App blocks"), "group", "Compile the hot feature in CI"),
    step("The order of work, a status for each group, and the caution at the end", Verb::Open("button", "Go to What was not decided or measured"), "button", "Go to What was not decided or measured"),
];
