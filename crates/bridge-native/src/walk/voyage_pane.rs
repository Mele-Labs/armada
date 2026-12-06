//! The Voyage pane walk: a Voyage's page as the approved sketch draws it, with a note added in the box under Notes and ideas. On
//! `voyage_pane/mock.rs`.

use super::{step, Step, Verb};

pub static STEPS: [Step; 10] = [
    step("A Voyage opens on its page: the tree of places at the left, its plan and what depends on what in the middle, and the crew's side at the right", Verb::Widen(1100), "heading", "File viewer"),
    step("The plan lists each item with its state as a glyph, who is on it, and a chip for where it stands", Verb::Look, "region", "Plan"),
    step("The item under review is lit, and the Bosun's face stands on it", Verb::Look, "row", "Files pane opens files in the viewer"),
    step("What depends on what: an item waits on the ones before it, each ringed in its state's hue", Verb::Look, "region", "What depends on what"),
    step("Crew now: the First mate, Navigator and Bosun are at work, the Carpenter and the Lookout rest", Verb::Look, "region", "Crew now"),
    step("Week: this Voyage's share of it, and the pace mark it is held to", Verb::Look, "region", "Week"),
    step("Signals the Lookout watches", Verb::Look, "region", "Signals"),
    step("Notes and ideas: his and the crew's, with a box to add one", Verb::Look, "region", "Notes and ideas"),
    step("A note is typed in the box", Verb::Type("Pin a tab to keep it open"), "textbox", "Add a note"),
    step("Return keeps it as a note of his, and empties the box", Verb::Key("enter"), "listitem", "Pin a tab to keep it open"),
];
