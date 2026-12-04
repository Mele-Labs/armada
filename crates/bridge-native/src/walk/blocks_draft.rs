//! A draft a Job wrote as blocks: the Needs you card draws them and Copy copies their Markdown. Read it opens the review
//! sheet, where words selected in prose, a list or a table cell take a Comment or a Request change, each kept level with
//! its words, and Ask for changes sends them back. The release note, sent as Markdown, waits in the thread, where its card
//! opens the text it replaces; the reader draws the description's blocks. The mock is `blocks-draft-threads.json`.

use super::{press_on, step, Step, Verb};

const JOB: &str = "Describe the block drafts change";
const CARD: &str = "Draft: Pull request description";
const NOTE: &str = "Draft: Release note for 0.43";
const READER: &str = "Reader: Pull request description";
const WORDS: &str = "Draft words: Pull request description";
const PROSE: &str = "Drafts made with propose_draft are block documents. Bridge d\u{2026}";
const ITEM: &str = "A list block, checked like every other type";
const CELL: &str = "bridge-native";

pub static STEPS: &[Step] = &[
    press_on("A Job that put a pull request description to him, written as blocks: it stands on the Needs you card", "row", JOB, "article", CARD),
    step("The card draws its blocks: headings, prose, a list, code and a table with a status column", Verb::Look, "table", "Table"),
    step("Copy puts its Markdown on the clipboard, the text the Job is handed on his Approve", Verb::OpenIn(CARD, "Copy"), "button", "Copied"),
    step("A wide window leaves the sheet room for notes beside the words", Verb::Widen(2400), "article", CARD),
    step("Read it opens the review sheet on it, drawn as blocks with room for notes beside them", Verb::OpenIn(CARD, "Read it"), "region", WORDS),
    step("Words selected in its prose bring Comment and Request change just above them", Verb::Select("group", PROSE), "toolbar", "Selected words"),
    step("Comment opens a box beside the words, the caret in it", Verb::PressOn("button", "Comment"), "textbox", "Comment"),
    step("Every key goes to the box while he types", Verb::Typed("Say that Copy copies the Markdown"), "textbox", "Comment"),
    step("Enter keeps the note level with its words, a line joining them", Verb::Key("enter"), "region", WORDS),
    step("Words selected in the list", Verb::Select("group", ITEM), "toolbar", "Selected words"),
    step("Request change opens a box in the change hue", Verb::PressOn("button", "Request change"), "textbox", "What should change?"),
    step("What should change is typed", Verb::Typed("Name the types it checks"), "textbox", "What should change?"),
    step("Enter keeps it beside the list: two notes, each level with its words", Verb::Key("enter"), "region", WORDS),
    step("A drag across a table cell selects its words and brings the bar, as in prose", Verb::SelectAll("cell", CELL), "toolbar", "Selected words"),
    step("Comment opens a box level with the cell", Verb::PressOn("button", "Comment"), "textbox", "Comment"),
    step("A comment on the cell is typed", Verb::Typed("Say what it is waiting on"), "textbox", "Comment"),
    step("Enter keeps it beside the table, level with the cell's words", Verb::Key("enter"), "region", WORDS),
    step("Ask for changes opens the box for words on the whole draft", Verb::Open("button", "Ask for changes"), "textbox", "Ask for changes"),
    step("Send sends the notes back, each naming its kind, its block and its words, and the sheet shuts", Verb::Open("button", "Send"), "region", "Thread"),
    step("In the thread the description stands Sent back, under the release note the Job sent as Markdown", Verb::WheelTo("region", "Thread", -200), "article", NOTE),
    step("Text it replaces opens the words it was written over", Verb::OpenIn(NOTE, "Text it replaces"), "group", "The text it replaces"),
    step("Open reads the description in the reader, the same blocks in a column", Verb::OpenIn(CARD, "Open"), "region", READER),
];
