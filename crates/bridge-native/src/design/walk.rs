//! The `design-place` walk: the place found by name, Asks you, a live miniature, the find box narrowing the cards, then Rank's
//! page with its states, a row dragged and a row moved from the keys, Approve, and Rank back in the grid in the library.

use crate::walk::{Step, Target, Verb};

const fn step(say: &'static str, verb: Verb, role: &'static str, name: &'static str) -> Step {
    Step { id: None, say, verb, target: Target { role, name } }
}

pub static STEPS: [Step; 16] = [
    step("\u{2318}K finds the place by name", Verb::Key("cmd-k"), "dialog", "Command palette"),
    step("Design is an act, found by its name", Verb::Typed("Design"), "option", "Design"),
    step("Enter opens the place: its tile, the find box and the sort along the top", Verb::Key("enter"), "region", "Design"),
    step("Asks you first: what a Job proposed, outlined in the review hue, waiting for your Approve", Verb::Look, "status", "Rank: Asks you"),
    step("In the library, each card draws its component live on fixture data: this is the pull request card itself", Verb::Look, "button", "Pull request card"),
    step("\u{2318}F puts the keys in the find box", Verb::Key("cmd-f"), "searchbox", "Find a component"),
    step("Typed words narrow the cards as they are typed", Verb::Typed("card"), "button", "Job card"),
    step("The words taken out, every card is back", Verb::Keys(&["cmd-a", "backspace"]), "button", "Chip"),
    step("A press on Rank opens its page: the band in the review hue, with Ask for changes and Approve", Verb::PressOn("button", "Rank"), "group", "Rank"),
    step("States, live: at rest, a row dragged, and the keys on a row", Verb::Look, "group", "Dragging"),
    step("Needs you band carried by its grip: lifted in the accent, a dashed gap where it lands", Verb::CarryAt("button", "Drag Needs you band", 500, 900, 0, 0), "list", "Rank"),
    step("Let go: it lands fourth, and every place is numbered again", Verb::Release, "listitem", "4 Needs you band"),
    step("A press puts the keys on a row", Verb::Press, "listitem", "1 Pull request panel"),
    step("\u{2325}\u{2193} moves it a place down, and the ring goes with it", Verb::Key("alt-down"), "listitem", "2 Pull request panel"),
    step("Approve: it joins the library, and the band turns to the success hue", Verb::PressWithin("group", "Rank", "Approve"), "img", "Rank: In the library"),
    step("Esc goes back to the grid: Rank stands in the library with its check", Verb::Key("escape"), "img", "Rank: In the library"),
];
