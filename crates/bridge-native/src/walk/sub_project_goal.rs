//! The sub project goal walk: Start a sub project asks one thing, the goal, over as many lines as it needs; Turn into
//! orchestrator asks the same; the sub project's head is its orchestrator's card, with its Jobs under it; and the
//! orchestrator's Goal met? card, on the board and on its own Needs you, with what landed, Agree and Not yet. On
//! `mock::sub_projects` and the scenario's Jobs.

use super::{menu_on, press_on, step, Step, Verb};
use crate::mock::SUB_HEAD;

pub static STEPS: [Step; 14] = [
    step("A right press on a Job opens its menu: Start a sub project", Verb::RightPress("Fix the merge line freshness chip"), "menuitem", "Start a sub project"),
    menu_on("The sheet opens over the window with its title, the Jobs it groups and one box, the goal, in your words. The goal names the sub project too", "Fix the merge line freshness chip", "Start a sub project", "textbox", "Goal"),
    step("The goal takes as many lines as it needs: ↵ adds a line and ⌘↵ starts it", Verb::Typed("Sign-in works on the phone\nwith the same account as the Mac"), "textbox", "Goal"),
    step("Esc leaves and keeps the words for next time", Verb::Key("escape"), "row", "Fix the merge line freshness chip"),
    step("The same menu turns a running Job into an orchestrator", Verb::RightPress("Fix the merge line freshness chip"), "menuitem", "Turn into orchestrator"),
    menu_on("It asks the goal in the same sheet, with the one Job it turns", "Fix the merge line freshness chip", "Turn into orchestrator", "dialog", "Turn into orchestrator"),
    step("The sub project's head is its orchestrator: the goal, what it is doing, and its state", Verb::Key("escape"), "row", SUB_HEAD),
    step("Goal met? in amber while the orchestrator asks you", Verb::Hover, "status", "Goal met?"),
    step("The Jobs it coordinates hang under it", Verb::Look, "row", "Native Bridge foundation"),
    press_on("A press on the head opens the sub project's board: the orchestrator asks Goal met?", "row", SUB_HEAD, "group", "Goal met?"),
    step("What landed, a row each: number and title", Verb::Look, "listitem", "#4102 Work out thread rows in Fleet"),
    step("Agree folds the sub project away; Not yet keeps it open", Verb::Look, "button", "Agree"),
    step("Esc goes back to the head and ↵ opens the orchestrator: its own Needs you holds the same card", Verb::Keys(&["escape", "enter"]), "button", "Needs you"),
    step("Opened, it draws the goal, what landed, Agree and Not yet", Verb::Open("button", "Needs you"), "group", "Goal met?"),
];
