//! The leads walk: a lead stands in the Jobs list naming the phase it is on, and opens as the first mate does, its talk in the
//! middle and its phases on the right. A lead is a Job, so what he tells it wins. On mock data until Fleet serves leads.

use super::{press_on, step, Step, Verb};

pub static STEPS: [Step; 7] = [
    step("A lead stands in the Jobs list: its glyph, and the phase it is on", Verb::Look, "row", "Pocket sync"),
    press_on("A press opens it where a Job opens", "row", "Pocket sync", "region", "Pocket sync"),
    step("On the right, its phases and the Jobs doing each", Verb::Look, "region", "Phases"),
    step("Its talk is in the middle: what you tell a lead wins, and it tells the first mate", Verb::Look, "list", "Talk with the lead"),
    step("Tell it something", Verb::Type("Start Queue limits now, don't wait for Replay."), "textbox", "Tell the lead"),
    step("↵ sends it; the lead answers and starts the Job", Verb::Key("enter"), "listitem", "Queue limits, building"),
    step("Esc twice goes back to the Jobs", Verb::Keys(&["escape", "escape"]), "row", "Pocket sync"),
];
