//! The first mate walk: its row pinned over Armada's Jobs, ⌘0 opens it where a Job opens, laid out as a Job with its own tabs:
//! its thread, the one his Fleet held on 3 Dec 2026, and to its right Record and Does on its own. Each item it brings stands on the card over the message box: the pick is the first
//! answer, with the pixel first mate pointing at it; a chosen row's words change in place; Enter sends, and the next item
//! stands in its place. `.armada/documents/first-mate-bridge.html`, 3 Dec 2026.

use super::{press_on, step, Step, Verb};

const CLASH: &str = "Two Jobs change the merge line. Which lands first?";
const SWITCH: &str = "Move Answer simple asks from Try to On?";
const STARTED: &str = "Started Pocket sign-in on the phone";
const UNDO_STARTED: &str = "Undo: Started Pocket sign-in on the phone";
const NOTE: &str = "The toast covers the message box: The first mate sent it to Quiet the write-clash notices";

pub static STEPS: [Step; 20] = [
    step("The first mate's row stands over the Jobs, with a dot while something waits on you", Verb::Look, "button", "First mate"),
    step("⌘0 opens it where a Job opens: its thread, and over the message box the item it brings", Verb::Key("cmd-0"), "article", CLASH),
    step("Its pick is the first answer, the first mate pointing at it", Verb::Look, "radio", "Freshness chip first, thread rows rebase, my pick"),
    step("To its right, its own tabs: Record in front, and Does on its own", Verb::Look, "tab", "First mate: Record"),
    step("Talk to it in the message box, as to any Job: its replies stream into the thread", Verb::Look, "textbox", "Message"),
    step("Ask it something", Verb::Type("Is the Pocket build still red?"), "textbox", "Message"),
    step("Enter sends it into the thread", Verb::Key("enter"), "article", CLASH),
    press_on("Choose the second answer: its words become a field you can change", "radio", "Combine into one branch", "textbox", "Your answer"),
    step("Change the words in place", Verb::Typed(", rebase the chip"), "textbox", "Your answer"),
    step("Enter sends the answer, and the next item stands in its place", Verb::Key("enter"), "article", SWITCH),
    step("Its pick again stands first", Verb::Look, "radio", "Move it to On, my pick"),
    step("The area chips at Record's head bring an area's items first", Verb::Look, "group", "Areas"),
    step("Record holds what it did: since your last look on top", Verb::Look, "region", "Catch-up"),
    step("Under it, what you can still undo", Verb::Look, "listitem", STARTED),
    press_on("Undo on a Job it started asks what becomes of the Job", "button", UNDO_STARTED, "button", "Keep its work"),
    press_on("Keep its work pauses it, and the act folds under Earlier", "button", "Keep its work", "button", "Earlier"),
    press_on("Earlier holds the rest: undone, refused, or past undoing", "button", "Earlier", "listitem", STARTED),
    press_on("Your notes: each note you left, and what the first mate did with it", "radio", "Your notes", "listitem", NOTE),
    press_on("Does on its own: its errands and your reminders, over its Settings page", "tab", "First mate: Does on its own", "region", "Errands and what it does on its own"),
    step("Esc goes back to the Jobs", Verb::Key("escape"), "button", "First mate"),
];
