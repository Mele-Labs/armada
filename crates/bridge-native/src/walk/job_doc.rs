//! A doc started in a Job's thread: New doc beside Draw sketch puts a blank doc at the thread's foot, the caret in its
//! first line. He types it as blocks, as the review sheet's draft is typed: `# ` makes a heading, ↩ a new paragraph or a
//! split, and `- ` a list. Share sends its Markdown to the Job as his message, and the card reads Shared. The mock is
//! `job-doc-threads.json`.
use super::{press_on, step, Step, Verb};

const JOB: &str = "Plan the launch notes";
const DOC: &str = "Doc: Launch notes";

pub static STEPS: &[Step] = &[
    press_on("A Job asking what its launch notes should hold. New doc sits in the message box's bar", "row", JOB, "button", "New doc"),
    step("New doc puts a blank doc at the thread's foot, the caret in its first line", Verb::Open("button", "New doc"), "article", "Doc"),
    step("`# ` makes the first line a heading, which titles the card", Verb::Typed("# Launch notes"), "article", DOC),
    step("↩ opens a paragraph under it", Verb::Key("enter"), "textbox", "Doc words"),
    step("Two sentences typed as one paragraph", Verb::Typed("Ship it Friday. Tell the team."), "group", "Ship it Friday. Tell the team."),
    step("⌥← three times takes the caret to the start of Tell", Verb::Keys(&["alt-left", "alt-left", "alt-left"]), "textbox", "Doc words"),
    step("↩ splits the paragraph there", Verb::Key("enter"), "group", "Tell the team."),
    step("At its end ↩ opens a new line", Verb::Keys(&["cmd-right", "enter"]), "textbox", "Doc words"),
    step("`- ` starts a list", Verb::Typed("- Copy approved"), "group", "Copy approved"),
    step("↩ adds an item under it", Verb::Key("enter"), "textbox", "Doc words"),
    step("The second item", Verb::Typed("Icons drawn"), "group", "Icons drawn"),
    step("Share sends the doc to the Job as his message, and the card reads Shared", Verb::OpenIn(DOC, "Share"), "status", "Shared"),
    step("His message stands in the thread, and the doc stays under it as blocks, still his to edit", Verb::Look, "article", DOC),
];
