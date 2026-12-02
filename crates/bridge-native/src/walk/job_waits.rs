//! The job-waits walk: a Job still at work wears the clock of a wait on another Job beside its state. Another Job's own menu
//! opens the picker: typing finds a Job, Enter goes on to what the wait lasts until, Esc goes back, and Enter on PR lands sets
//! it. Two Jobs ⌘-clicked into the selection are given one wait from either one's right-click menu, and the picker lists
//! neither. Then the Paused Jobs: one the wait paused wears the clock in place of the pause mark, one he paused wears both, and the
//! one the wait paused, opened, has its wait in a line under the steps with Clear, which takes the wait off. The mock Fleet's
//! stand-in is the Jobs list's own, which sets and drops the wait on the records it holds.

use super::{step, Step, Verb};

pub static STEPS: [Step; 24] = [
    step("A Job still at work that will wait: the clock sits beside its state", Verb::Look, "img", "Pauses when this turn ends, until Audit the docs index merges"),
    step("Another Job, with no wait", Verb::PressOn("row", "Audit the docs index"), "button", "More"),
    step("Its menu offers Wait on a Job", Verb::PressOn("button", "More"), "menuitem", "Wait on a Job"),
    step("Wait on a Job opens the picker: the other live Jobs", Verb::PressOn("menuitem", "Wait on a Job"), "searchbox", "Find a Job"),
    step("Typing finds a Job", Verb::Keys(&["f", "i", "x"]), "searchbox", "Find a Job"),
    step("Enter goes on to what the wait lasts until, with a group of that Job's plan among them", Verb::Key("enter"), "menuitem", "Group done: Chip reads the stale state"),
    step("Esc goes back a step", Verb::Key("escape"), "searchbox", "Find a Job"),
    step("Enter on the first Job", Verb::Key("enter"), "menuitem", "PR lands"),
    step("Down to PR lands", Verb::Keys(&["down", "down"]), "menuitem", "PR lands"),
    step("Enter sets the wait: Fleet's sentence is on the line under the steps", Verb::Key("enter"), "group", "Pauses when this turn ends, until Fix the merge line freshness chip merges"),
    step("⌘-click selects a Job without opening it", Verb::CmdPress, "row", "Move Bridge's thread rows into Fleet, Linked Job, started by Native Bridge foundation in armada"),
    step("⌘-click on a second adds it to the selection", Verb::CmdPress, "row", "Quiet the write-clash notices"),
    step("A right-click on either opens the menu for both", Verb::RightPress("Quiet the write-clash notices"), "menuitem", "Wait on a Job"),
    step("Wait on a Job opens the picker, which lists neither of the two", Verb::PressOn("menuitem", "Wait on a Job"), "searchbox", "Find a Job"),
    step("Enter on the first Job", Verb::Key("enter"), "menuitem", "Ends"),
    step("Enter on Ends gives both the wait: each row wears the clock", Verb::Key("enter"), "img", "Pauses when this turn ends, until Fix the merge line freshness chip ends"),
    step("The view button", Verb::Press, "button", "By project"),
    step("↓ to Paused", Verb::Keys(&["down"; 7]), "menuitemcheckbox", "Paused"),
    step("Enter lists the paused Jobs: the wait paused this one, and the clock stands where the pause mark would", Verb::Key("enter"), "img", "Paused until Fix the merge line freshness chip finishes Chip reads the stale state"),
    step("He paused this one: the pause mark stays, the clock beside it", Verb::Look, "img", "Paused by you. Waits until Audit the docs index ends"),
    step("A press on the first opens it, with its wait in a line under the steps", Verb::PressOn("row", "Native Bridge foundation"), "button", "Clear the wait"),
    step("Clear drops the wait and resumes the Job the wait paused", Verb::PressOn("button", "Clear the wait"), "button", "More"),
    step("The line has gone", Verb::Absent("button", "Clear the wait"), "button", "More"),
    step("So has the clock on its row", Verb::Absent("img", "Paused until Fix the merge line freshness chip finishes Chip reads the stale state"), "button", "More"),
];
