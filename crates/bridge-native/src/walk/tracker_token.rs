//! The `tracker-token` walk: Shop's Issues block asks for Shortcut's token on this Mac and names shop-api, whose tracker did
//! not answer, under the rows that read; a token pasted and saved reads Shortcut's issues; then Settings, Mods, Tracker lists
//! each tracker's token with Add or Replace and Remove.

use super::{part, press_on, step, Screen, Step, Verb};
use crate::project_board::SHOP_SCENARIO;

pub static STEPS: [Step; 15] = [
    step("Project in the strip: Shop's board, its Issues block at the top", Verb::PressOn("tab", "Project"), "region", "Issues"),
    step("The rows that read stay; under them, the tracker that has no token on this Mac", Verb::Look, "group", "Shortcut needs a token on this Mac"),
    step("Its state is a key in the warning hue", Verb::Hover, "img", "No token on this Mac"),
    step("What to make, and Make one opens the page it is made on", Verb::Hover, "link", "Make a token for Shortcut"),
    step("shop-api did not answer: one quiet line names it with Fleet's words", Verb::Hover, "img", "Did not answer"),
    step("Save is off while the field is empty", Verb::Look, "button", "Save the token for Shortcut"),
    step("A pasted token shows as dots, and is never kept as a draft", Verb::Type("sc-1a2b3c4d5e6f"), "textbox", "Token for Shortcut"),
    step("Save: Fleet keeps it in the keychain, the field goes, and the issues are read again with Shortcut's", Verb::PressOn("button", "Save the token for Shortcut"), "button", "Search lists sold out items first, sc-1051"),
    part("Settings over the app", Screen::Settings, SHOP_SCENARIO, "button", "Menu"),
    step("⌘, opens Settings", Verb::Key("cmd-,"), "dialog", "Settings"),
    press_on("Mods, Tracker: each tracker a mod reads a token for, and whether this Mac holds it", "button", "Tracker", "region", "Tracker tokens"),
    press_on("Add opens a masked field, with where to make one", "button", "Add a token for Linear", "textbox", "Token for Linear"),
    step("A pasted token shows as dots, and Save comes on", Verb::Typed("lin-9f8e7d6c5b4a"), "button", "Save the token for Linear"),
    step("Save: Linear's token is kept, its row says so, and Add is Replace", Verb::PressOn("button", "Save the token for Linear"), "button", "Replace the token for Linear"),
    press_on("Remove takes Shortcut's token out of the keychain, and its row asks for one again", "button", "Remove the token for Shortcut", "button", "Add a token for Shortcut"),
];
