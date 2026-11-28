//! To review's walk: the list in the Cockpit's right side, grouped by sub project goal, then feature, then Neither; a
//! question, takes, work to try, a write clash and an Operator's card, each answered in place; an item gone once answered;
//! and the keys. Fleet is the mock in `to_review/mock.rs`, on `jobs-many`. The key map is the last step's.

use super::{fresh, step, Step, Verb};

const QUESTION: &str = "Keep the Jobs list 280 points wide, or let it follow the window?";
const TRY: &str = "Sign in on the phone is ready to try";
const CLASH: &str = "Pocket sign-in and Checkout page loads twice both change session.rs";
const CARD: &str = "Rebase the slots behind main?";
const PLAN: &str = "Split the docs index by area";
const JOB: &str = "Fix the merge line freshness chip";

pub static STEPS: &[Step] = &[
    step("To review stands at the Cockpit's right while no Job is open: everything that waits on you across the Jobs, in one list", Verb::Look, "region", "To review"),
    step("Each sub project heads a group: its goal in a band, its name in the chip at the right", Verb::Look, "heading", "Every Classic screen runs in the native Bridge"),
    step("Under the goal, each feature its Jobs write to, in the library's order, with its area beside it", Verb::Look, "heading", "Job view"),
    step("The second sub project, with its own feature under it", Verb::WheelTo("region", "To review", 200), "heading", "Answer what waits on me from the phone"),
    step("Items of Jobs in no sub project and no feature, and the Operator's cards, stand last under Neither", Verb::Wheel("region", "To review", 2000), "heading", "Neither"),
    fresh("A question: its kind, its words, the Job it comes from and how long it has waited. Why it waits is under it, then the Operator's read", "article", QUESTION),
    step("Its options are presses under it. The Operator's pick is filled, and the keys show on the item that has them", Verb::Look, "button", "Keep 280, My pick"),
    step("Each press says what it costs in its tooltip", Verb::Hover, "button", "Follow the window"),
    step("A press answers it there: the item leaves the list and the next one takes the keys", Verb::Gone, "button", "Keep 280, My pick"),
    step("A sketch's takes are its options: a tile each with its picture and the key that picks it, the Job's pick marked", Verb::Look, "button", "Pick Header, Job's pick"),
    step("A press on a take answers with the option of that name. The sub project has nothing left, so its group goes", Verb::Gone, "button", "Pick Under the thread"),
    step("Work to try: the branch and its tip in a well, what the Job says it holds, then Looks good and Needs rework", Verb::Look, "article", TRY),
    step("Looks good answers the offer here, with no Job to open", Verb::Look, "button", "Looks good"),
    step("A write clash Fleet has not settled: the two Jobs and the file, why it waits, the Operator's read, and which lands first", Verb::Look, "article", CLASH),
    step("The cost of each order is in its tooltip", Verb::Hover, "button", "Checkout lands first"),
    step("An Operator's card: the Operator in its chip, its table, the Operator's read under it, then its options", Verb::WheelTo("region", "To review", 200), "article", CARD),
    step("The table's columns stand in a header band, each row on a hairline", Verb::Look, "table", "Table"),
    step("A press settles the card", Verb::Gone, "button", "Rebase them, My pick"),
    step("It is gone from the list, and the plan under it has the keys", Verb::Absent("article", CARD), "article", PLAN),
    step("↑ moves the keys to the item above: its frame lifts in the accent and its presses show their keys", Verb::Keys(&["up"]), "article", CLASH),
    step("Enter answers it with its pick, and it leaves the list", Verb::Key("enter"), "article", PLAN),
    step("↑ again, and 1 answers with the first press: Looks good", Verb::Keys(&["up", "1"]), "article", PLAN),
    step("Esc gives the keys back to the Jobs list, and the item is no longer lifted", Verb::Key("escape"), "row", JOB),
    step("The keys: ↓ ↑ or j k move between items, Enter or A answers with the pick, 1 to 9 with that press or take, Tab reaches each press, ← → move between takes, Esc leaves a press for the list and the list for the Jobs", Verb::Look, "heading", "To review"),
];
