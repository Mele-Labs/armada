//! The `design-place` walk: the Project place's one-row header with its Design tab, Needs your review, a live miniature, the
//! find box narrowing the cards, then Rank's page with its states, a row dragged and a row moved from the keys, Approve, a
//! feature it is used in and back from that feature's page to Rank, and last Chip's page: five states in rows of three and
//! About it, with a press on one of its files, then on one of its pull requests, which opens in Reviews.

use crate::walk::{Step, Target, Verb};

const fn step(say: &'static str, verb: Verb, role: &'static str, name: &'static str) -> Step {
    Step { id: None, say, verb, target: Target { role, name } }
}

pub static STEPS: [Step; 22] = [
    step("Project in the strip opens the project's place: the tabs at the left and the buttons at the right share one row", Verb::PressOn("tab", "Project"), "button", "Start"),
    step("The Design tab: its tile, the find box and the sort along the top", Verb::PressOn("tab", "Design"), "region", "Design"),
    step("Needs your review first: what a Job proposed, outlined in Needs you's hue, waiting for your Approve", Verb::Look, "status", "Rank: Needs review"),
    step("In the library, each card draws its component live on fixture data: this is the pull request card itself", Verb::Look, "button", "Pull request card"),
    step("\u{2318}F puts the keys in the find box", Verb::Key("cmd-f"), "searchbox", "Find a component"),
    step("Typed words narrow the cards as they are typed", Verb::Typed("card"), "button", "Job card"),
    step("The words taken out, every card is back", Verb::Keys(&["cmd-a", "backspace"]), "button", "Chip"),
    step("A press on Rank opens its page: the band in Needs you's hue, Needs review beside its line, Ask for changes and Approve", Verb::PressOn("button", "Rank"), "group", "Rank"),
    step("States, live: at rest, a row dragged, and the keys on a row", Verb::Look, "group", "Dragging"),
    step("Needs you band carried by its grip: lifted in the accent, a dashed gap where it lands", Verb::CarryAt("button", "Drag Needs you band", 500, 900, 0, 0), "list", "Rank"),
    step("Let go: it lands fourth, and every place is numbered again", Verb::Release, "listitem", "4 Needs you band"),
    step("A press puts the keys on a row", Verb::Press, "listitem", "1 Pull request panel"),
    step("\u{2325}\u{2193} moves it a place down, and the ring goes with it", Verb::Key("alt-down"), "listitem", "2 Pull request panel"),
    step("Approve: it joins the library, and the band turns to the success hue", Verb::PressWithin("group", "Rank", "Approve"), "img", "Rank: In the library"),
    step("Used in names the features that use it: Block documents opens in the feature catalog", Verb::PressOn("link", "Block documents"), "heading", "Block documents"),
    step("The feature's page lists the components it uses: Rank opens its page in Design", Verb::PressOn("link", "Rank"), "group", "Rank"),
    step("Esc goes back to the grid: Rank stands in the library with its check", Verb::Key("escape"), "img", "Rank: In the library"),
    step("Chip's page draws five states: three in a row, Queued and Held below, at the left", Verb::PressOn("button", "Chip"), "group", "Held"),
    step("About it: Tokens as chips, a colour with a swatch of its value, and its latest pull requests under Changes", Verb::Lead("region", "Design"), "link", "#4288 Chip takes a glyph before its word"),
    step("Files lists each file with its path and what it holds, and a press opens it", Verb::Look, "link", "crates/bridge-native/src/parts/chip.rs"),
    step("A press on a file opens it with the app macOS names for it", Verb::PressOn("link", "crates/bridge-native/src/parts/chip.rs"), "link", "crates/bridge-native/src/parts/chip.rs"),
    step("A press on a pull request under Changes opens its page in Reviews, marked merged", Verb::PressOn("link", "#4288 Chip takes a glyph before its word"), "heading", "#4288 Chip takes a glyph before its word"),
];
