//! A draft a Job wrote as blocks: its card in the thread draws them, Copy copies their Markdown, and the reader draws the
//! same blocks. Above it, a draft sent as Markdown that replaces earlier text, read into blocks with that text a press
//! away, approved on its card. Then the review sheet: words selected in the description take a Comment and a Request
//! change, each kept level with its words, and Ask for changes sends them back. The mock is `blocks-draft-threads.json`.

use super::{press_on, step, Step, Verb};

const JOB: &str = "Describe the block drafts change";
const CARD: &str = "Draft: Pull request description";
const NOTE: &str = "Draft: Release note for 0.43";
const READER: &str = "Reader: Pull request description";
const WORDS: &str = "Draft words: Pull request description";
const PROSE: &str = "Drafts made with propose_draft are block documents. Bridge d\u{2026}";
const LIST: &str = "List: A `list` block, checked like every other type";

pub static STEPS: &[Step] = &[
    press_on("A Job that put a pull request description to him, written as blocks", "row", JOB, "article", CARD),
    step("The card draws its blocks: headings, prose, a list, code and a table with a status column", Verb::Look, "table", "Table"),
    step("Copy puts its Markdown on the clipboard, the text the Job is handed on his Approve", Verb::OpenIn(CARD, "Copy"), "button", "Copied"),
    step("Above it, a release note the Job sent as Markdown, drawn as blocks too", Verb::WheelTo("region", "Thread", -200), "article", NOTE),
    step("Text it replaces opens the words it was written over", Verb::OpenIn(NOTE, "Text it replaces"), "group", "The text it replaces"),
    step("Approve settles the release note as it stands", Verb::OpenIn(NOTE, "Approve"), "status", "Approved"),
    step("Review all opens the review sheet on the description, drawn as blocks with room for notes beside them", Verb::Open("button", "Review all"), "region", WORDS),
    step("Words selected in its prose bring Comment and Request change just above them", Verb::Select("group", PROSE), "toolbar", "Selected words"),
    step("Comment opens a box beside the words, the caret in it", Verb::PressOn("button", "Comment"), "textbox", "Comment"),
    step("Every key goes to the box while he types", Verb::Typed("Say that Copy copies the Markdown"), "textbox", "Comment"),
    step("Enter keeps the note level with its words, a line joining them", Verb::Key("enter"), "region", WORDS),
    step("Words selected in the list", Verb::Select("list", LIST), "toolbar", "Selected words"),
    step("Request change opens a box in the change hue", Verb::PressOn("button", "Request change"), "textbox", "What should change?"),
    step("What should change is typed", Verb::Typed("Name the types it checks"), "textbox", "What should change?"),
    step("Enter keeps it beside the list: two notes, each level with its words", Verb::Key("enter"), "region", WORDS),
    step("Ask for changes opens the box for words on the whole draft", Verb::Open("button", "Ask for changes"), "textbox", "What should change?"),
    step("Send sends the notes back, each naming its block and its words, for the Job to propose the draft again", Verb::Open("button", "Send"), "status", "Sent back"),
    step("Esc shuts the sheet", Verb::Key("escape"), "article", CARD),
    step("A wide window leaves room for the reader beside the thread", Verb::Widen(2400), "article", CARD),
    step("Open reads it in the reader, the same blocks in a column", Verb::OpenIn(CARD, "Open"), "region", READER),
];
