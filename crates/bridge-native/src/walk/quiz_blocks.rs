//! A quiz's page Fleet wrote as blocks, read in the block reader after two rounds, the second open: Decisions as a table, a
//! row a question with Discuss under it, and More like this on the open round's questions. Discuss on a question he has
//! talked about opens its thread level with the question; on one he has not, a note on its words. More like this is the
//! round's own toggle, sent with his round. The mock is `blocks-quiz-first-mate.json`.

use super::{press_on, step, Step, Verb};

const JOB: &str = "Settle what the first mate may do";
const CARD: &str = "Document: First mate quiz, Revision 3";
const READER: &str = "Reader: First mate quiz";
const PAGE: &str = "Document: First mate quiz";
const TALKED: &str = "Discuss, How long does Fleet wait on an errand?";
const OPEN: &str = "Discuss, Who flips a switch?";
const MORE: &str = "More like this, Who flips a switch?";

pub static STEPS: &[Step] = &[
    press_on("A Job whose quiz is in its second round: the round waits on him, and its page stands in the thread", "row", JOB, "article", CARD),
    step("A wide window leaves room for the page and its notes", Verb::Widen(2400), "article", CARD),
    step("Open reads the quiz's page, drawn from its blocks", Verb::OpenIn(CARD, "Open"), "region", READER),
    step("Decisions: a row a question, his answer and its round; the second round's questions wait unanswered", Verb::Lead("region", PAGE), "heading", "Decisions"),
    step("Each row has Discuss under its question, and the open round's questions More like this", Verb::Look, "button", MORE),
    step("Discuss on a question he has talked about opens its thread, level with the question", Verb::Open("button", TALKED), "group", "Thread on \u{201c}How long does Fleet wait on an errand?\u{201d}"),
    step("Discuss on one he has not opens a note box on its words", Verb::Open("button", OPEN), "textbox", "Comment"),
    step("He writes what he would ask", Verb::Typed("Can a switch wait until I look?"), "textbox", "Comment"),
    step("Enter sends it to the Job: the note stands level with the question", Verb::Key("enter"), "button", "Note on \u{201c}Who flips a switch?\u{201d}"),
    step("More like this lights, and goes with his round", Verb::Open("button", MORE), "button", "More like this, on, Who flips a switch?"),
];
