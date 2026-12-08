//! The Cockpit's walk: the Jobs list at the left and the home of blocks at the right with no Job open, a Job opened over the
//! whole right side, and the home brought back by Esc, by the Cockpit's tab and by the same row pressed again. The key map
//! is the last step's.

use super::{press_on, step, Step, Verb};

const FRONT: &str = "Needs you";
const JOB: &str = "Fix the merge line freshness chip";
const THREAD: &str = "Thread: Fix the merge line freshness chip";

pub static STEPS: &[Step] = &[
    step("The window opens on the Cockpit: its tab first in the strip, then Reviews, Kit and Features. There is no Jobs tab", Verb::Look, "tab", "Cockpit"),
    step("The Jobs list is at the left and the home of blocks at the right, with no Job open. The first block is Needs you", Verb::Look, "region", FRONT),
    step("A press on a Job's row opens that Job over the whole right side, and the home is gone", Verb::Open("row", JOB), "row", THREAD),
    step("Esc with the keys in the Job's box gives them to the list, as it does in any Job, and Esc again brings the home back", Verb::Keys(&["escape", "escape"]), "region", FRONT),
    step("Open the Job again", Verb::Open("row", JOB), "row", THREAD),
    press_on("The Cockpit's tab pressed again brings the home back", "tab", "Cockpit", "region", FRONT),
    step("Open the Job once more", Verb::Open("row", JOB), "row", THREAD),
    press_on("The same Job's row pressed again brings the home back, with the keys left on the list", "row", JOB, "region", FRONT),
    step("Open the Job a last time", Verb::Open("row", JOB), "row", THREAD),
    step("⌘J in a Job opens its side chat, as it does anywhere in the deck. With no Job open it does nothing", Verb::Key("cmd-j"), "textbox", "Ask about this Job"),
];

const WORKING: &str = "Native Bridge foundation, Working";
const NEEDS: &str = "Fix the merge line freshness chip, Needs you";

/// The Cockpit's home of blocks, under a slim strip with Add block and Edit.
/// The blocks are the preset's, as Fleet keeps no layout on the mock; the library is the mock's (`features/mock.rs`,
/// `floor_library`), its Jobs the list's.
pub static HOME_STEPS: &[Step] = &[
    step("The Cockpit's right side is the home, under a slim strip with Edit. The first block is Needs you", Verb::Look, "region", "Needs you"),
    step("System overview is the second block, across the whole width as it is on the Project board, with the panel of the part beside its graph", Verb::Look, "region", "System overview"),
    step("Floor plan is the third: the feature map as one block, each area a card with a header band in its own hue, each feature a row. The home scrolls to it", Verb::Wheel("group", "Home", 700), "region", "Floor plan"),
    step("A chip at the right of a feature is a Job working on it, filled in the colour its group wears in the list", Verb::Look, "button", WORKING),
    step("A press on a Job's chip opens that Job over the whole right side, and the home is gone", Verb::Open("button", NEEDS), "row", THREAD),
    step("Esc with the keys in the Job's box gives them to the list, and Esc again brings the home back", Verb::Keys(&["escape", "escape"]), "region", "Needs you"),
    step("Edit puts the blocks in edit mode: each header can be dragged, each block resized, and Add block appears in the strip", Verb::Open("button", "Edit"), "button", "Done"),
    step("Hide takes a block off the home", Verb::Gone, "button", "Hide Floor plan"),
    step("Add block lists the kinds that are off", Verb::Open("button", "Add block"), "menu", "Blocks to add"),
    step("Esc shuts the menu with nothing picked", Verb::Key("escape"), "button", "Add block"),
    step("Add block opens it again", Verb::Open("button", "Add block"), "menu", "Blocks to add"),
    press_on("A press anywhere outside the menu shuts it too", "tab", "Cockpit", "button", "Add block"),
    step("Open it once more", Verb::Open("button", "Add block"), "menu", "Blocks to add"),
    step("A pick puts that block back", Verb::Open("menuitem", "Floor plan"), "region", "Floor plan"),
    step("Hide each block in turn", Verb::Gone, "button", "Hide Needs you"),
    step("The last one", Verb::Gone, "button", "Hide Floor plan"),
    step("And the last", Verb::Gone, "button", "Hide System overview"),
    step("With every block hidden the home says Nothing here yet, with Add block beside it", Verb::Look, "status", "Nothing here yet"),
    step("Add block brings the kinds back", Verb::Open("button", "Add block"), "menu", "Blocks to add"),
    step("Needs you comes back at the top", Verb::Open("menuitem", "Needs you"), "region", "Needs you"),
];
