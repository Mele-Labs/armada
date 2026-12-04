//! The Project tab's pinned commands that ask for values: Deploy to QA asks for a branch and a variant and runs in a
//! copy of that branch, and Pull scrubbed data shows what its dry run printed before every run. On the mock project Shop.

use super::{step, Step, Verb};

pub static STEPS: [Step; 15] = [
    step("Pinned commands lead Checks and commands", Verb::Lead("group", "Board"), "button", "Run Deploy to QA"),
    step("Run on a pin that asks for values opens its form under the row", Verb::Open("button", "Run Deploy to QA"), "form", "Values for Deploy to QA"),
    step("A field for the branch, which has no default", Verb::Look, "textbox", "Branch of Deploy to QA"),
    step("The branch", Verb::Typed("feature/cart-timer"), "textbox", "Branch of Deploy to QA"),
    step("The variant is one of its choices, on its default until he picks", Verb::Open("combobox", "Variant of Deploy to QA"), "menuitemcheckbox", "10"),
    step("Picked", Verb::PressOn("menuitemcheckbox", "10"), "combobox", "Variant of Deploy to QA"),
    step("Run sends the values, and its first run asks", Verb::Open("button", "Run Deploy to QA with these values"), "dialog", "Run Deploy to QA?"),
    step("The line his values make", Verb::Look, "label", "npm run deploy -- --variant 10"),
    step("Where it runs: Fleet's own copy of the branch at the commit it deploys, never the main checkout", Verb::Look, "label", "Runs in the copy of branch feature/cart-timer at fdac764"),
    step("Run runs it there, and from now on Run in the form does", Verb::Gone, "button", "Run"),
    step("Pull scrubbed data asks for the environment", Verb::Open("button", "Run Pull scrubbed data"), "combobox", "Environment of Pull scrubbed data"),
    step("It asks before every run", Verb::Open("button", "Run Pull scrubbed data with these values"), "dialog", "Run Pull scrubbed data?"),
    step("What its dry run printed with the same values, in the same place", Verb::Look, "log", "Dry run of Pull scrubbed data"),
    step("How the dry run exited", Verb::Hover, "img", "Exited with code 0"),
    step("Cancel leaves it, and nothing ran", Verb::Gone, "button", "Cancel"),
];
