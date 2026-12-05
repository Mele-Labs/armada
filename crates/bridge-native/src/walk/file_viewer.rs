//! The file finder and the viewer, on the mock's files (`mock/files.rs`): ⌘P from the Cockpit finds a file of
//! Storefront's two repositories, which opens over the place at its line; the copy switch shows a Job's copy and
//! your checkout; Markdown reads rendered, a picture shows, and `~/.zshrc` opens from this Mac. Esc gives the
//! Cockpit back. A `path:line` pressed in a Job's thread opens as that Job's tab, and ⌘O opens the same finder.

use super::{step, Step, Verb};

const HOME: &str = "Needs you";
const FINDER: &str = "Find a file";
const CART: &str = "src/checkout/cart.rs";
const JOB: &str = "Checkout page loads twice";
const JOB_COPY: &str = "Checkout page loads twice, armada/checkout-page-loads-twice";
const CHECKOUT: &str = "Your checkout, main";

pub static STEPS: &[Step] = &[
    step("⌃⌘2 moves the title bar to Storefront, a project of two repositories", Verb::Key("ctrl-cmd-2"), "region", HOME),
    step("⌘P opens the finder over the Cockpit", Verb::Key("cmd-p"), "dialog", FINDER),
    step("Typed letters narrow the rows, each with its repository; :43 names a line", Verb::Typed("cart:43"), "option", "src/checkout/cart.rs, sample-web"),
    step("Return opens the file over the Cockpit, coloured, with line 43 marked", Verb::Key("enter"), "heading", CART),
    step("⇧⌘B opens the copy switch: your checkout, then each live Job's copy", Verb::Key("shift-cmd-b"), "menu", "Copies"),
    step("The Job's copy shows, its second read of the cart already taken out", Verb::PressOn("menuitemcheckbox", JOB), "button", JOB_COPY),
    step("A new line under the marked one is an edit, marked as not saved", Verb::Keys(&["end", "enter"]), "img", "Edited, not saved"),
    step("Words typed into it", Verb::Typed("// One read is enough."), "img", "Edited, not saved"),
    step("⌘S writes the Job's copy, and its agent is told what changed", Verb::Key("cmd-s"), "status", "Saved to Checkout page loads twice's copy. Its agent was told what changed."),
    step("Back to your checkout", Verb::Key("shift-cmd-b"), "menu", "Copies"),
    step("Your checkout shows, labelled with its branch", Verb::PressOn("menuitemcheckbox", "Your checkout"), "button", CHECKOUT),
    step("An edit to your checkout offers Start a Job beside Save", Verb::Keys(&["end", "enter"]), "button", "Start a Job"),
    step("⇧⌘N hands the edit to a new Job, and your checkout is back as it was", Verb::Key("shift-cmd-n"), "status", "Started Edit cart.rs with your edit. Your checkout is back as it was."),
    step("⌘P again, for the Markdown file", Verb::Key("cmd-p"), "dialog", FINDER),
    step("Both repositories have a README; the chip says whose", Verb::Typed("readme"), "option", "README.md, sample-web"),
    step("It opens as coloured text", Verb::Key("enter"), "heading", "README.md"),
    step("⇧⌘M reads it rendered", Verb::Key("shift-cmd-m"), "group", "README.md, rendered"),
    step("⌘P, then a picture", Verb::Key("cmd-p"), "dialog", FINDER),
    step("The picture's row", Verb::Typed("hero"), "option", "public/hero.png, sample-web"),
    step("It opens as a picture", Verb::Key("enter"), "img", "public/hero.png"),
    step("⌘P, then a path led by ~ reads a file of this Mac", Verb::Key("cmd-p"), "dialog", FINDER),
    step("The path is its own row, on this Mac", Verb::Typed("~/.zshrc"), "option", "~/.zshrc, on this Mac"),
    step("It opens, coloured as a shell file", Verb::Key("enter"), "heading", "~/.zshrc"),
    step("Esc gives the Cockpit back", Verb::Key("escape"), "region", HOME),
    step("Open the checkout page's Job; its agent names a line", Verb::Open("row", JOB), "group", "Agent message"),
    step("A press on the path opens the file as this Job's tab, in its copy, at line 43", Verb::PressStart("group", "Agent message"), "button", JOB_COPY),
    step("⌘O opens the same finder", Verb::Key("cmd-o"), "dialog", FINDER),
];
