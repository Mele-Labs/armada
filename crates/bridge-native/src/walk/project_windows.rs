//! Each project's window draws its own places and chips: Armada (`fixtures/projects.json`, Ship fast with walks) opens on
//! Jobs, and Storefront (Team work) opens on Reviews. Customize edits Storefront's bar and chips where they are, and Done
//! saves them in one edit to the mock's projects (`new_project::wire::Mock::projects`). The New project walk picks a kind.

use super::{press_on, right_on, step, Step, Verb};

const HOME: &str = "Needs you";

pub static STEPS: &[Step] = &[
    step("The bar draws Armada's places: Cockpit, Features and Dashboard. Needs you, Walks, Previews, Design and Wiki keep their spot in the order until their screens are built", Verb::Widen(1400), "tablist", "Places"),
    step("The window opens on Jobs, the first built place in Armada's order", Verb::Look, "region", HOME),
    step("The chips at the window's foot say how Armada's Jobs run: a walk before landing, landing once checks pass, and a try in his build", Verb::Look, "status", "A walk before it lands, reviews.walks: on"),
    step("Each chip's tooltip names the value it reads", Verb::Hover, "status", "Lands itself when checks pass, delivery: on"),
    step("⌃⌘2 moves the window to Storefront, which opens on Reviews. Areas comes first in its order and has no screen yet", Verb::Key("ctrl-cmd-2"), "tab", "Reviews"),
    step("Storefront's places are its own: Reviews, Cockpit and Dashboard", Verb::Look, "tablist", "Places"),
    step("Its chips: he approves the plan, reviews the diff, and the pull request opens as a draft", Verb::Look, "status", "You approve the plan, reviews.plans: on"),
    right_on("A right press on a place opens the Places menu, which ends on Customize", "tab", "Reviews", "menuitem", "Customize"),
    press_on("Customize loosens the places: each has a grip and an x, and + Place and Done follow them", "menuitem", "Customize", "button", "Done"),
    step("Every chip shows now, each one a switch", Verb::Look, "switch", "Lands itself when checks pass"),
    step("x takes Dashboard out of the bar", Verb::Gone, "button", "Take Dashboard out of the bar"),
    step("⌥← moves the place with the keys one to the left", Verb::Press, "tab", "Cockpit"),
    step("Cockpit now comes before Reviews", Verb::Key("alt-left"), "tab", "Cockpit"),
    press_on("+ Place lists the built places the bar does not hold", "button", "Add a place", "menu", "Add a place"),
    press_on("Features joins the end of the bar", "menuitem", "Features", "tab", "Features"),
    step("A press on a chip switches it", Verb::Press, "switch", "Lands itself when checks pass"),
    press_on("Done saves the places and the chips in one edit, and the keys go to the place in front. Areas, Issues, Health and Wiki keep their spot in the order", "button", "Done", "status", "Lands itself when checks pass, delivery: on"),
    step("The bar keeps the new order", Verb::Look, "tablist", "Places"),
    step("⌃⌘1 goes back to Armada, whose bar and chips are its own", Verb::Key("ctrl-cmd-1"), "status", "A walk before it lands, reviews.walks: on"),
];
