//! The Check bay's run table, read natively: a text cell takes inline Markdown as prose does, a link in one is pressable,
//! and a status cell stays a dot and a word. The document is the mock's (`blocks-check-bay.json`), opened as
//! `native-blocks-document` opens it.

use super::{press_on, step, Step, Verb};

const JOB: &str = "Write up the Check bay's first week";
const CARD: &str = "Document: Sample: a living document, Revision 4";
const DESIGN_CARD: &str = "Document: A better way of working in Armada, Revision 20";

pub static STEPS: &[Step] = &[
    press_on("A Job that wrote two documents: each card draws the page's first blocks", "row", JOB, "article", DESIGN_CARD),
    step("A wide window leaves room for the table's columns", Verb::Widen(2400), "article", DESIGN_CARD),
    step("Above it, the first, the Check bay's page", Verb::WheelTo("region", "Thread", -200), "article", CARD),
    step("Open reads it in the reader, drawn from its blocks", Verb::OpenIn(CARD, "Open"), "region", "Reader: Sample: a living document"),
    step("Contents lists the sections", Verb::Open("button", "Contents"), "menu", "Contents"),
    step("Every check run goes to the run table", Verb::Open("menuitemcheckbox", "Every check run"), "heading", "Every check run"),
    step("A car reads as code, in the mono face on its own ground, with its backticks gone; the Job beside it reads in strong", Verb::Look, "cell", "armada/blocks-schema"),
    step("A link in a cell is a link as in prose: the pointer turns to a hand over it, and a press opens it", Verb::Hover, "cell", "Plugin manifest"),
    step("A status cell is still a dot and a word, the word as written", Verb::Look, "cell", "Failed"),
];
