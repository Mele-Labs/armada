//! The Cockpit follows the title bar's project: the window opens on Armada with a Job open, ⌃⌘2 moves the bar to
//! Storefront, the Job closes and the window opens on Reviews, Storefront's first page, and the Floor plan draws Storefront's areas, with no project chips of
//! its own. ⌃⌘1 moves it back, and the floor draws Armada's areas again. The libraries are the mock's (`features/mock.rs`, `library_of`).

use super::{press_on, step, Step, Verb};

const JOB: &str = "Fix the merge line freshness chip";
const THREAD: &str = "Thread: Fix the merge line freshness chip";
const HOME: &str = "Needs you";

pub static STEPS: &[Step] = &[
    step("The window opens on the Cockpit, the title bar on Armada, and the home at the right", Verb::Look, "region", HOME),
    step("The Floor plan draws Armada's areas, and has no project chips of its own. The home scrolls to it", Verb::Wheel("group", "Home", 700), "heading", "Running a Job"),
    step("Open one of Armada's Jobs", Verb::Open("row", JOB), "row", THREAD),
    step("⌃⌘2 moves the title bar to Storefront: the Job closes and the window opens on Storefront's first page, Reviews", Verb::Key("ctrl-cmd-2"), "tab", "Reviews"),
    press_on("The Cockpit's home is Storefront's now", "tab", "Cockpit", "region", HOME),
    step("The Floor plan draws Storefront's areas now", Verb::Wheel("group", "Home", 700), "heading", "Checkout"),
    step("Armada's areas are gone from it", Verb::Absent("heading", "Running a Job"), "heading", "Checkout"),
    step("⌃⌘1 moves the title bar back to Armada", Verb::Key("ctrl-cmd-1"), "region", HOME),
    step("The Floor plan draws Armada's areas again", Verb::Wheel("group", "Home", 700), "heading", "Running a Job"),
];
