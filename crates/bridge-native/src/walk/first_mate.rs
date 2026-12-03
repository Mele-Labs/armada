//! The first mate walk: its row pinned over Armada's Jobs, ⌘0 opens it where a Job opens, and it brings one item at a time.
//! The pick is the first answer, with the pixel first mate pointing at it; a digit chooses a row and its words change in
//! place; Send answers, and the next item stands in its place. `.armada/documents/first-mate-bridge.html`, 3 Dec 2026.

use super::{press_on, step, Step, Verb};

const CLASH: &str = "Two Jobs change the merge line. Which lands first?";
const SWITCH: &str = "Move Answer simple asks from Try to On?";
const STARTED: &str = "Started Pocket sign-in on the phone";
const UNDO_STARTED: &str = "Undo: Started Pocket sign-in on the phone";
const NOTE: &str = "The toast covers the message box: The first mate sent it to Quiet the write-clash notices";
const WAITING: &str = "Back to: Two Jobs change the merge line. Which lands first?";

pub static STEPS: [Step; 20] = [
    step("The first mate's row stands over the Jobs, with a dot while something waits on you", Verb::Look, "button", "First mate"),
    step("⌘0 opens it where a Job opens: one item it brings, the Jobs it is about, and its read", Verb::Key("cmd-0"), "article", CLASH),
    step("Its pick is the first answer, the first mate pointing at it", Verb::Look, "radio", "Freshness chip first, thread rows rebase, my pick"),
    step("On the right, its errands and what it does on its own", Verb::Look, "region", "Errands and what it does on its own"),
    step("Under the item, your talk with it about this", Verb::Look, "textbox", "Tell the first mate"),
    step("Ask it about something else", Verb::Type("Is the Pocket build still red?"), "textbox", "Tell the first mate"),
    step("Not about the item: the talk takes its place, and the item waits as one line", Verb::Key("cmd-enter"), "button", WAITING),
    press_on("The line goes back to the item", "button", WAITING, "article", CLASH),
    step("2 chooses the second answer, and its words become a field you can change", Verb::Key("2"), "textbox", "Your answer"),
    step("Change the words in place", Verb::Typed(", rebase the chip"), "textbox", "Your answer"),
    step("Send answers it", Verb::PressOn("button", "Send"), "article", SWITCH),
    step("The next item stands in its place", Verb::Look, "radio", "Move it to On, my pick"),
    step("The area chips narrow what it brings", Verb::Look, "group", "Areas"),
    press_on("Record holds what it did: since your last look on top", "tab", "Record", "region", "Catch-up"),
    step("Under it, what you can still undo", Verb::Look, "listitem", STARTED),
    press_on("Undo on a Job it started asks what becomes of the Job", "button", UNDO_STARTED, "button", "Keep its work"),
    press_on("Keep its work pauses it, and the act folds under Earlier", "button", "Keep its work", "button", "Earlier"),
    press_on("Earlier holds the rest: undone, refused, or past undoing", "button", "Earlier", "listitem", STARTED),
    press_on("Your notes: each note you left, and what the first mate did with it", "radio", "Your notes", "listitem", NOTE),
    step("Esc goes back to the Jobs", Verb::Key("escape"), "button", "First mate"),
];
