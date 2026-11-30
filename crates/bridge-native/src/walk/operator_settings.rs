//! `operator-settings`: Settings › Operator with no project picked, then Armada's own Operator changed row by row, then
//! Storefront's, left at its defaults. On the mock Fleet in `settings/mock.rs` and `settings/mock_operator.rs`.

use super::{Step, Target, Verb};

pub const NAME: &str = "operator-settings";

const fn step(say: &'static str, verb: Verb, role: &'static str, name: &'static str) -> Step {
    Step { id: None, say, verb, target: Target { role, name } }
}

const fn press_on(say: &'static str, role: &'static str, name: &'static str, then_role: &'static str, then: &'static str) -> Step {
    step(say, Verb::PressOn(role, name), then_role, then)
}

pub static STEPS: &[Step] = &[
    step("\u{2318}, opens Settings over the app, editing every project", Verb::Key("cmd-,"), "dialog", "Settings"),
    step("Operator with no project picked: every project's Operator in one card, a row each", Verb::PressWithin("dialog", "Settings", "Operator"), "list", "Operators"),
    press_on("A press on Armada's row picks Armada: its Operator is Ops, in amber", "row", "Armada", "textbox", "Name"),
    press_on("The name's reset: the box reads Operator in grey, the default", "button", "Back to the default: Name", "textbox", "Name"),
    step("Scout typed: the reply header reads Scout before it is saved", Verb::Type("Scout"), "textbox", "Name"),
    step("Another swatch: the card's band, its hairline and Start take the new hue", Verb::Press, "radio", "#4FB8D9"),
    step("Down to Role, and under it what Scout may do: a glyph, a line and a switch for each tool, and a tag saying Dispatcher, or Set here where it was set", Verb::Wheel("region", "Operator", 330), "radiogroup", "Role"),
    step("Reviewer: the tools follow at once, Start Jobs and End Jobs go off, Merge stays on where he set it", Verb::PressWithin("radiogroup", "Role", "Reviewer"), "group", "What Scout may do"),
    step("Down to Before it acts: Asks before starting a Job is the part set", Verb::Wheel("region", "Operator", 250), "radiogroup", "Before it acts"),
    step("A press on Waits until you say moves it", Verb::PressWithin("radiogroup", "Before it acts", "Waits until you say"), "radio", "Waits until you say"),
    step("How it asks you, in the talk: the Operator asks in its reply, with no card", Verb::PressWithin("radiogroup", "How it asks you", "In the talk"), "radio", "In the talk"),
    step("Down the page to Prompt after the rules, the last row", Verb::Wheel("region", "Operator", 900), "button", "Unfold the prompt"),
    press_on("Prompt after the rules unfolds into its box", "button", "Unfold the prompt", "textbox", "Prompt after the rules"),
    press_on("The picker lists every project", "combobox", "Editing Armada", "menu", "Editing"),
    press_on("Storefront is left at its defaults: each value grey, model and effort This Mac's", "menuitem", "Storefront", "status", "This Mac's model"),
];
