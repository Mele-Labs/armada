//! A draft a Job wrote as blocks: its card in the thread draws them, Copy copies their Markdown, the reader draws the
//! same blocks, and Approve answers it there. Above it, a draft sent as Markdown that replaces earlier text, read into
//! blocks with that text a press away. The mock is `blocks-draft-threads.json`.

use super::{press_on, step, Step, Verb};

const JOB: &str = "Describe the block drafts change";
const CARD: &str = "Draft: Pull request description";
const NOTE: &str = "Draft: Release note for 0.43";
const READER: &str = "Reader: Pull request description";

pub static STEPS: &[Step] = &[
    press_on("A Job that put a pull request description to him, written as blocks", "row", JOB, "article", CARD),
    step("The card draws its blocks: headings, prose, a list, code and a table with a status column", Verb::Look, "table", "Table"),
    step("Copy puts its Markdown on the clipboard, the text the Job is handed on his Approve", Verb::OpenIn(CARD, "Copy"), "button", "Copied"),
    step("Above it, a release note the Job sent as Markdown, drawn as blocks too", Verb::WheelTo("region", "Thread", -200), "article", NOTE),
    step("Text it replaces opens the words it was written over", Verb::OpenIn(NOTE, "Text it replaces"), "group", "The text it replaces"),
    step("Back down to the description", Verb::WheelTo("region", "Thread", 400), "article", CARD),
    step("A wide window leaves room for the reader beside the thread", Verb::Widen(2400), "article", CARD),
    step("Open reads it in the reader, the same blocks in a column", Verb::OpenIn(CARD, "Open"), "region", READER),
    step("Approve answers it from the reader's band", Verb::PressWithin("region", READER, "Approve"), "status", "Approved"),
];
