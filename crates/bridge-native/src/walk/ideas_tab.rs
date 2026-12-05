//! The Ideas tab walk: the Project place on its second tab, the table first, a sort, a stage a Job proposed and its Confirm; the
//! Board, a card dragged to another column, the proposal confirmed from its ghost card, and the place In your build keeps for a
//! test chip and Sign off. On `ideas::mock`.

use super::{press_on, step, Step, Verb};

pub static STEPS: [Step; 12] = [
    step("Ideas is the Project's second tab, right after Dashboard, and opens on the table", Verb::Widen(1800), "tab", "Ideas"),
    step("A sub idea stands indented under its parent", Verb::Look, "row", "Mute a Job for an hour"),
    step("A stage a Job proposed is a dashed pill beside the idea's own stage, with the key to confirm it", Verb::Look, "button", "Confirm Landed, Price tiers page"),
    step("A press on a column's head sorts by it, and the arrow shows which way", Verb::Press, "button", "Sort by title"),
    step("The switch in the toolbar draws the same ideas as a board, a column for each stage", Verb::Open("radio", "Board"), "list", "Idea column"),
    step("The proposal is a dashed ghost card in the column it names, with Confirm on it", Verb::Look, "listitem", "Price tiers page, proposed"),
    step("A card carried over another column lights it", Verb::Carry("listitem", "Say what a Job is waiting on", 50, 40), "list", "Shaping column"),
    step("Let go: the card is in that column, and the move is Fleet's to keep", Verb::Release, "listitem", "Say what a Job is waiting on"),
    press_on("Confirm on the ghost takes the stage the Job proposed: the card moves into Landed and the ghost goes", "button", "Confirm, Price tiers page", "listitem", "Price tiers page"),
    step("In your build, a card keeps a place for the test chip, filled here by a passing test", Verb::Look, "status", "Test Passing"),
    step("A card Fleet has no test word for keeps the same place empty, so the Sign off buttons line up", Verb::Look, "button", "Sign off, Resize the sidebar"),
    step("Sign off moves the idea to Done: its card leaves In your build, and Done stays out of the board until its filter shows it", Verb::Gone, "button", "Sign off, Retry a failed upload"),
];
