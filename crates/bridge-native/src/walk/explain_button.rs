//! The Explain walk: one press asks the Job to explain an ask in plain words, with nothing typed (his ask of 4 Dec 2026). It
//! plays on a quiz question, the Needs you card's question, takes, a walk's card and a question a started Job asked, each on the
//! scenario that holds it. Discuss on a build to try opens the same talk with nothing sent, for his own question. On mock
//! data the Job's answer comes after a short wait.

use super::{part, press_on, step, Screen, Step, Verb};
use crate::mock::{EXPLAINED_AGAIN, EXPLAINED_ENDPOINT, EXPLAINED_LAYOUT, EXPLAINED_VERBS, EXPLAINED_WALK, EXPLAINED_WIDTH};

/// How long a step waits for the mock's answer, past its 1.2 seconds.
const ANSWERED: u64 = 1500;

pub static STEPS: [Step; 30] = [
    press_on("1. A quiz question: Explain sits beside Discuss", "row", "Native Bridge foundation", "button", "Explain"),
    step("Its tooltip says what a press does", Verb::Hover, "button", "Explain"),
    step("2. A press opens the talk under the question: your ask as sent, and Explaining while the Job answers", Verb::Open("button", "Explain"), "status", "Explaining"),
    step("The Job's answer comes into the talk, with the box under it for a follow-up", Verb::Later(ANSWERED), "listitem", EXPLAINED_VERBS),
    part("3. The Needs you card", Screen::Jobs, "ways-buttons", "row", "Endpoint cleanup"),
    press_on("Its question in front has Explain after Answer in words", "row", "Endpoint cleanup", "button", "Explain"),
    step("A press opens a talk under the answers, with Explaining", Verb::Open("button", "Explain"), "status", "Explaining"),
    step("The answer comes in under the answers", Verb::Later(ANSWERED), "listitem", EXPLAINED_ENDPOINT),
    part("4. Takes", Screen::Jobs, "one-ask", "row", "Quiz tool for Jobs"),
    press_on("The Job opens on its first ask", "row", "Quiz tool for Jobs", "article", "Plan: Approve the plan for the quiz tool?"),
    step("\u{203a} brings the takes forward: Explain stands in the row under them, before Dismiss", Verb::PressOn("button", "Next ask"), "button", "Explain"),
    step("A press asks the Job about the takes' question", Verb::Open("button", "Explain"), "status", "Explaining"),
    step("The answer comes in under the row", Verb::Later(ANSWERED), "listitem", EXPLAINED_LAYOUT),
    part("5. A walk's card", Screen::Jobs, "walk-builds", "row", "Edit the merge line"),
    press_on("A Job that showed a walk", "row", "Edit the merge line", "button", "Go to walk Strip marks, Ready"),
    press_on("Its card has Explain beside Open walk", "button", "Go to walk Strip marks, Ready", "button", "Explain Strip marks"),
    step("A press opens a talk under the walk, with Explaining", Verb::Open("button", "Explain Strip marks"), "status", "Explaining"),
    step("The answer comes in", Verb::Later(ANSWERED), "listitem", EXPLAINED_WALK),
    part("6. A question a started Job asked", Screen::Jobs, "one-ask", "row", "Quiz tool for Jobs"),
    press_on("The Job opens on its first ask", "row", "Quiz tool for Jobs", "article", "Plan: Approve the plan for the quiz tool?"),
    step("Its dot brings forward the question Quiz page in Pocket asked", Verb::PressOn("button", "Question: Which phone width do the rounds fit?, from Quiz page in Pocket"), "article", "Question: Which phone width do the rounds fit?"),
    step("Explain goes to Quiz page in Pocket, the Job that asked, and the talk's head names it", Verb::Open("button", "Explain"), "group", "Talk with Quiz page in Pocket"),
    step("Its answer comes in", Verb::Later(ANSWERED), "listitem", EXPLAINED_WIDTH),
    part("7. Discuss on a build to try", Screen::Jobs, "train-car-card", "row", "Brief a reviewer"),
    press_on("A Job asks him to try its build: Discuss stands after Explain", "row", "Brief a reviewer", "button", "Discuss"),
    step("Its tooltip says what a press does", Verb::Hover, "button", "Discuss"),
    step("A press opens the talk under the card with its box, and nothing is sent", Verb::PressWithin("article", "Build to try: Ready to try", "Discuss"), "textbox", "Reply"),
    step("His question typed in the box", Verb::Typed("Which files does the brief name?"), "textbox", "Reply"),
    step("Enter sends it to the Job: it stands in the talk with Explaining under it", Verb::Key("enter"), "status", "Explaining"),
    step("The Job's answer comes in", Verb::Later(ANSWERED), "listitem", EXPLAINED_AGAIN),
];
