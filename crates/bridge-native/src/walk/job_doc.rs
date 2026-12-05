//! His doc in a Job: New doc beside Draw sketch opens it in a tab on the Job, the caret in its first line. He types it as
//! blocks, as the review sheet's draft is typed: `# ` makes a heading, ↩ a new paragraph, and `- ` a list. Words selected
//! take a note beside them, as a draft's do. Share puts one line in the thread and hands the Job the doc whole with his
//! note; the line opens the doc again. The doc is the Job's artifact, so Artifacts lists it and Story tells it, one entry
//! when he started it and one for the Share. The mock is `job-doc-threads.json`.
use super::{press_on, step, Step, Verb};

const JOB: &str = "Plan the launch notes";
const DOC: &str = "Doc: Launch notes";
const PROSE: &str = "Ship it Friday. Tell the team.";

pub static STEPS: &[Step] = &[
    press_on("A Job asking what its launch notes should hold. New doc sits in the message box's bar", "row", JOB, "button", "New doc"),
    step("New doc opens his doc in a tab on the Job, the caret in its first line", Verb::Open("button", "New doc"), "article", "Doc"),
    step("`# ` makes the first line a heading, which titles the doc and its tab", Verb::Typed("# Launch notes"), "article", DOC),
    step("↩ opens a paragraph under it", Verb::Key("enter"), "textbox", "Doc words"),
    step("A paragraph typed", Verb::Typed(PROSE), "group", PROSE),
    step("↩ opens a new line", Verb::Key("enter"), "textbox", "Doc words"),
    step("`- ` starts a list", Verb::Typed("- Copy approved"), "group", "Copy approved"),
    step("↩ adds an item under it", Verb::Key("enter"), "textbox", "Doc words"),
    step("The second item", Verb::Typed("Icons drawn"), "group", "Icons drawn"),
    step("Words selected in the paragraph bring Comment and Request change just above them", Verb::Select("group", PROSE), "toolbar", "Selected words"),
    step("Comment opens a box beside the words, the caret in it", Verb::PressOn("button", "Comment"), "textbox", "Comment"),
    step("His note is typed", Verb::Typed("Say which Friday"), "textbox", "Comment"),
    step("Enter keeps the note level with its words", Verb::Key("enter"), "article", DOC),
    step("Share hands the Job the doc whole with his note, and the doc reads Shared", Verb::OpenIn(DOC, "Share"), "status", "Shared"),
    press_on("The thread holds one line for the Share", "row", "Thread: Plan the launch notes", "button", "Open the doc: Launch notes"),
    step("A press on the line opens the doc in its tab again", Verb::Open("button", "Open the doc: Launch notes"), "article", DOC),
    press_on("The Job's Artifacts", "button", "Add tab: Job column", "menuitem", "Artifacts"),
    press_on("His doc is listed with the Job's artifacts", "menuitem", "Artifacts", "button", "Open doc Launch notes"),
    press_on("The Job's Story", "button", "Add tab: Job column", "menuitem", "Story"),
    press_on("Story tells it twice: when he started it and when he shared it", "menuitem", "Story", "button", "Launch notes, Shared, now"),
    step("The entry for his start stands before it", Verb::Look, "button", "Launch notes, Started, now"),
];
