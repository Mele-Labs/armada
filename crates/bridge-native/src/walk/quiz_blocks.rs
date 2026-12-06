//! A quiz's page Fleet wrote as blocks, read in the block reader after two rounds, the second open: Decisions as a table, a
//! row a question with Discuss under it, and More like this on each question. Discuss on a question he has
//! talked about opens its thread level with the question; on one he has not, a note on its words. More like this is the
//! round's own toggle, sent with his round; on an answered question it asks the Job and reads sent. The mock is `blocks-quiz-first-mate.json`.

use super::{press_on, step, Step, Verb};

const JOB: &str = "Settle what the first mate may do";
const ROUND: &str = "Question: Quiz: First mate, round 2";
const READER: &str = "Reader: First mate quiz";
const PAGE: &str = "Document: First mate quiz";
const TALKED: &str = "Discuss, How long does Fleet wait on an errand?";
const OPEN: &str = "Discuss, Who flips a switch?";
const MORE: &str = "More like this, Who flips a switch?";
const ANSWERED: &str = "More like this, Where does the first mate live?";

pub static STEPS: &[Step] = &[
    press_on("A Job whose quiz is in its second round: the round waits on him on the Needs you card", "row", JOB, "article", ROUND),
    step("A wide window leaves room for the page and its notes", Verb::Widen(2400), "article", ROUND),
    step("The quiz's page stands in the Job's artifacts; a press reads it, drawn from its blocks", Verb::Open("button", "Open page First mate quiz"), "region", READER),
    step("Decisions: a row a question, his answer and its round; the second round's questions wait unanswered", Verb::Lead("region", PAGE), "heading", "Decisions"),
    step("Each row has Discuss under its question, and More like this", Verb::Look, "button", MORE),
    step("Discuss on a question he has talked about opens its thread, level with the question", Verb::Open("button", TALKED), "group", "Thread on \u{201c}How long does Fleet wait on an errand?\u{201d}"),
    step("Esc puts the thread away", Verb::Key("escape"), "button", OPEN),
    step("Discuss on one he has not opens a note box on its words", Verb::Open("button", OPEN), "textbox", "Comment"),
    step("He writes what he would ask", Verb::Typed("Can a switch wait until I look?"), "textbox", "Comment"),
    step("Send now sends it to the Job: the note stands level with the question", Verb::PressOn("button", "Send now"), "button", "Note on \u{201c}Who flips a switch?\u{201d}"),
    step("More like this lights, and goes with his round", Verb::Open("button", MORE), "button", "More like this, on, Who flips a switch?"),
    step("More like this on an answered question asks the Job for more, and reads sent", Verb::Open("button", ANSWERED), "button", "More like this, sent, Where does the first mate live?"),
];
