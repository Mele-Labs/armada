//! The move-to-project walk: the window is on Armada, ⇧↓ selects a second Job, the row menu's Move to project opens the
//! picker, typing finds Storefront and Enter moves both, so they leave Armada's list; ⌃⌘2 goes to Storefront, where they
//! stand, and the Job's own menu takes one out to no project. The mock Fleet's stand-in is the Jobs list's own, which sets
//! the project on the records it holds.

use super::{step, Step, Verb};

pub static STEPS: [Step; 13] = [
    step("The window is on Armada, and a live Job of it has the keys", Verb::Look, "row", "Fix the merge line freshness chip"),
    step("⇧↓ selects it and the next one with it", Verb::Key("shift-down"), "row", "Native Bridge foundation"),
    step("Shift+F10 opens the row's menu: Move to project is in it", Verb::Key("shift-f10"), "menuitem", "Move to project"),
    step("Move to project opens the picker: his projects, then No project", Verb::Keys(&["down", "down", "down", "enter"]), "searchbox", "Find a project"),
    step("Typing finds Storefront", Verb::Keys(&["s", "t", "o"]), "searchbox", "Find a project"),
    step("Enter moves both Jobs into Storefront, so they leave Armada's list", Verb::Key("enter"), "row", "Move Bridge's thread rows into Fleet"),
    step("Neither stands in it now", Verb::Absent("row", "Fix the merge line freshness chip"), "row", "Move Bridge's thread rows into Fleet"),
    step("⌃⌘2 goes to Storefront, where the first now stands", Verb::Key("ctrl-cmd-2"), "row", "Fix the merge line freshness chip"),
    step("And the second stands beside it", Verb::Look, "row", "Native Bridge foundation"),
    step("A press on the second opens it", Verb::PressOn("row", "Native Bridge foundation"), "textbox", "Message"),
    step("The Job's own menu, from More", Verb::PressOn("button", "More"), "menuitem", "Move to project"),
    step("Move to project opens the picker with Storefront ticked", Verb::PressOn("menuitem", "Move to project"), "menuitemcheckbox", "No project"),
    step("No project takes the Job out of Storefront; the first stays in it", Verb::PressOn("menuitemcheckbox", "No project"), "row", "Fix the merge line freshness chip"),
];
