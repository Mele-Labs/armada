//! The sub project goal walk: Start a sub project asks one thing, the goal, over as many lines as it needs; Turn into
//! orchestrator asks the same; the sub project's head is its orchestrator's card, with its Jobs under it; a press on it opens
//! the orchestrator on its Sub project tab, the goal a line each, Ungroup and the map of its Jobs, which its pinned Jobs it
//! started line opens too; and its Needs you asks Goal met? as
//! any ask does, each line of the goal ticked with what met it, then Agree and Not yet. On `mock::sub_projects` and the
//! scenario's Jobs.

use super::{menu_on, press_on, step, Step, Verb};
use crate::mock::SUB_HEAD;

pub static STEPS: [Step; 17] = [
    step("A right press on a Job opens its menu: Start a sub project", Verb::RightPress("Fix the merge line freshness chip"), "menuitem", "Start a sub project"),
    menu_on("The sheet opens over the window with its title, the Jobs it groups and one box, the goal, in your words. The goal names the sub project too", "Fix the merge line freshness chip", "Start a sub project", "textbox", "Goal"),
    step("The goal takes as many lines as it needs: ↵ adds a line and ⌘↵ starts it", Verb::Typed("Sign-in works on the phone\nwith the same account as the Mac"), "textbox", "Goal"),
    step("Esc leaves and keeps the words for next time", Verb::Key("escape"), "row", "Fix the merge line freshness chip"),
    step("The same menu turns a running Job into an orchestrator", Verb::RightPress("Fix the merge line freshness chip"), "menuitem", "Turn into orchestrator"),
    menu_on("It asks the goal in the same sheet, with the one Job it turns", "Fix the merge line freshness chip", "Turn into orchestrator", "dialog", "Turn into orchestrator"),
    step("The sub project's head is its orchestrator: the goal, what it is doing, and its state", Verb::Key("escape"), "row", SUB_HEAD),
    step("Goal met? in amber while the orchestrator asks you", Verb::Hover, "status", "Goal met?"),
    step("The Jobs it coordinates hang under it, and stand nowhere else in the list", Verb::Look, "row", "Native Bridge foundation"),
    press_on("A press on the head opens the orchestrator, its Sub project tab in front: the goal, a line each", "row", SUB_HEAD, "list", "Goal"),
    step("Sub project leads its right column, with Artifacts and Pull Requests behind it. It is the orchestrator's one tab of the Jobs it started", Verb::Look, "tab", "Job column: Sub project"),
    step("Ungroup drops the sub project and leaves its Jobs as they are", Verb::Look, "button", "Ungroup"),
    step("Under it the map of the Jobs it started, by Now, Next, Later and Done. A press on one opens that Job", Verb::Look, "group", "Child Jobs"),
    press_on("Artifacts comes to the front", "tab", "Job column: Artifacts", "tab", "Job column: Artifacts"),
    press_on("The line Jobs it started over the thread brings Sub project back to the front", "button", "Jobs it started, folded", "button", "Ungroup"),
    step("Its Needs you asks Goal met? as any ask does: each line of the goal with the pull requests that met it", Verb::Look, "group", "Goal met?"),
    step("Agree folds the sub project away; Not yet keeps it open", Verb::Look, "button", "Agree"),
];
