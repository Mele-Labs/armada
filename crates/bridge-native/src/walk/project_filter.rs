//! The project filter walk: the window opens on Armada with the Needs you bell on the trigger for Storefront, the switcher
//! marks Storefront's row and shows each project's key, a pick narrows the Jobs list to Storefront's Jobs, ⌘T starts a Job
//! in that project and it stands in the list, and ⌃⌘1 goes back to Armada. There is no All. The Side Job is
//! `terminal::shells::Mock`'s.

use super::{step, Step, Verb};

/// The switcher on a wide bar, its rows in the menu on a narrow one: either way Find has the keys.
const SWITCHER: Verb = Verb::PressOnFirst(&[("button", "Project"), ("button", "Menu")]);

pub static STEPS: [Step; 11] = [
    step("The window opens on Armada, and the bell on the trigger says Storefront needs you", Verb::Look, "img", "Storefront needs you"),
    step("The list holds Armada's Jobs only", Verb::Absent("row", "Checkout page loads twice"), "row", "Fix the merge line freshness chip"),
    step("The project switcher, or below 900 the menu that holds its rows: the keys are in Find", SWITCHER, "searchbox", "Find a project"),
    step("Storefront's row carries the Needs you bell, and each project its key at the right", Verb::Look, "option", "Storefront"),
    step("Typing finds Storefront", Verb::Keys(&["s", "t", "o"]), "searchbox", "Find a project"),
    step("Enter switches to it: the list holds Storefront's Jobs only", Verb::Key("enter"), "row", "Checkout page loads twice"),
    step("Armada's Jobs are gone from it, and the bell now says Armada needs you", Verb::Absent("row", "Fix the merge line freshness chip"), "img", "Armada needs you"),
    step("⌘T starts a Job in Storefront, on its thread, the keys in its message box", Verb::Key("cmd-t"), "textbox", "Message"),
    step("It stands in the list among Storefront's Jobs", Verb::Look, "row", "New Job"),
    step("⌃⌘1 goes back to Armada, the first project, from the message box too", Verb::Key("ctrl-cmd-1"), "row", "Fix the merge line freshness chip"),
    step("The bell says Storefront needs you again", Verb::Look, "img", "Storefront needs you"),
];
