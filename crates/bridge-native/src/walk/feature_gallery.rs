//! The Features gallery walk: the areas as bands of tiles, each the feature's cover; a tile with no picture; the keys between
//! tiles; a feature opened on its pictures, newest first; Yes on an Also this?; Wrong feature's picker, a move to another feature and No feature, each with an optional why; and back. On
//! `features::mock::gallery`.

use super::{step, Step, Verb};

pub static STEPS: [Step; 19] = [
    step("Features is a gallery: each area a band in its hue, its features as tiles, each tile its newest picture with the title under it", Verb::Widen(1100), "heading", "Running a Job"),
    step("A feature with no picture is drawn as a shape, with no words in it", Verb::Look, "img", "No picture of Pause, resume, stop, snooze"),
    step("→ moves along the tiles", Verb::Keys(&["right"]), "button", "Job list and live status"),
    step("↓ goes to the tile under it, here in the next area", Verb::Keys(&["down"]), "button", "Terminal Jobs"),
    step("↑ comes back", Verb::Keys(&["up"]), "button", "Job list and live status"),
    step("Enter opens the feature: every picture it has, newest first", Verb::Key("enter"), "heading", "Job list and live status"),
    step("The newest is the cover, which the gallery shows it by", Verb::Look, "label", "Cover"),
    step("Also this? holds what the librarian thinks may belong to it, each with Yes and Wrong feature", Verb::Look, "region", "Also this?"),
    step("Yes keeps it: it joins the pictures in its place by when it was taken", Verb::PressWithin("article", "Suggested: localhost:5373/jobs?view=sidebar", "Yes"), "article", "localhost:5373/jobs?view=sidebar"),
    step("Tab puts the keys on its Wrong feature, and Enter opens the picker under the picture: a find box, the features it can move to with its own area first, and No feature last", Verb::Keys(&["tab", "enter"]), "listbox", "Move it to"),
    step("Typing in the find box narrows the features to those that match", Verb::Typed("terminal jobs"), "option", "Terminal Jobs"),
    step("Tab goes to the why box, which may stay empty. The line under it says the why is kept as a catalog rule", Verb::Keys(&["tab"]), "textbox", "Why"),
    step("What is wrong with it", Verb::Typed("That is the terminal list, not the Jobs list"), "textbox", "Why"),
    step("Enter moves it to the feature the keys are on, and the line beside Pictures says where it went", Verb::Key("enter"), "status", "Moved to Terminal Jobs"),
    step("Tab and Enter open the picker on this cover too", Verb::Keys(&["tab", "enter"]), "textbox", "Find a feature"),
    step("↓ goes down the features to No feature, which is always last", Verb::Keys(&["down", "down", "down", "down", "down", "down", "down", "down", "down"]), "option", "No feature"),
    step("Enter takes the picture off the feature", Verb::Key("enter"), "region", "Pictures"),
    step("The next newest is the cover now", Verb::Absent("article", "localhost:5373/jobs?view=sidebar"), "label", "Cover"),
    step("Esc goes back to the gallery, on the tile it opened, which shows its new cover", Verb::Key("escape"), "button", "Job list and live status"),
];
