//! A draft on the Needs you card as he picked it: the ask naming the pull request it describes, that pull request's row, the
//! proposed description under a chip saying it replaces the current one, then the answers. The Job sent it as Markdown, so
//! it is one markdown block, drawn as the blocks it reads as; Copy copies the text as sent. Read it whole opens the review
//! sheet, where words selected in its prose, its list or a cell of its table take a Comment or a Request change, each kept
//! level with its words, and Ask for changes sends them back. Edit on selected words opens the paragraph, cell or list item
//! they are in as a field in its place: Return keeps the new words in the draft, Esc lets them go. The release note,
//! written as blocks, waits in the thread, where its card opens the text it replaces. The mock is
//! `blocks-draft-threads.json`.

use super::{press_on, step, Step, Verb};

const JOB: &str = "Describe the block drafts change";
const CARD: &str = "Draft: Pull request description";
const NOTE: &str = "Draft: Release note for 0.43";
const READER: &str = "Reader: Pull request description";
const WORDS: &str = "Draft words: Pull request description";
const PROSE: &str = "Drafts made with propose_draft are block documents. Bridge d\u{2026}";
const ITEM: &str = "A markdown block holds Markdown as written";
const CELL: &str = "bridge-native";
const EDITED_CELL: &str = "bridge-native tests";
const SECOND_ITEM: &str = "A draft sent as text is one markdown block";
const EDITED_ITEM: &str = "A draft sent as text is drawn as blocks";

pub static STEPS: &[Step] = &[
    press_on("A Job that put a pull request description to him: it stands on the Needs you card", "row", JOB, "article", CARD),
    step("The ask names the pull request it describes, its number in the open hue", Verb::Look, "heading", "Approve this description for #4343"),
    step("Under it the pull request's row, as the right panel draws it: its Checks passed and its branch", Verb::Look, "button", "Pull request #4343 Draw drafts as markdown blocks"),
    step("The proposed description, with an amber chip: it replaces the description the pull request has now", Verb::Look, "status", "Replaces the current description"),
    step("The Job sent it as Markdown, drawn as blocks at a smaller size, its foot faded where it runs on", Verb::Look, "group", "Draft"),
    step("Copy puts the Markdown on the clipboard as the Job sent it, the text it is handed on his Approve", Verb::OpenIn(CARD, "Copy"), "button", "Copied"),
    step("A wide window leaves the sheet room for notes beside the words", Verb::Widen(2400), "article", CARD),
    step("Read it whole opens the review sheet on it, drawn as blocks with room for notes beside them", Verb::OpenIn(CARD, "Read it whole"), "region", WORDS),
    step("Words selected in its prose bring Comment and Request change just above them", Verb::Select("group", PROSE), "toolbar", "Selected words"),
    step("Comment opens a box beside the words, the caret in it", Verb::PressOn("button", "Comment"), "textbox", "Comment"),
    step("Every key goes to the box while he types", Verb::Typed("Say that Copy copies the Markdown"), "textbox", "Comment"),
    step("Enter keeps the note level with its words, a line joining them", Verb::Key("enter"), "region", WORDS),
    step("A list item of the Markdown selected whole", Verb::SelectAll("group", ITEM), "toolbar", "Selected words"),
    step("Request change opens a box in the change hue", Verb::PressOn("button", "Request change"), "textbox", "What should change?"),
    step("What should change is typed", Verb::Typed("Say what it is drawn as"), "textbox", "What should change?"),
    step("Enter keeps it beside the list: two notes, each level with its words", Verb::Key("enter"), "region", WORDS),
    step("A drag across a cell of the Markdown's table selects its words and brings the bar, as in prose", Verb::SelectAll("cell", CELL), "toolbar", "Selected words"),
    step("Comment opens a box level with the cell", Verb::PressOn("button", "Comment"), "textbox", "Comment"),
    step("A comment on the cell is typed", Verb::Typed("Say what it is waiting on"), "textbox", "Comment"),
    step("Enter keeps it beside the table, level with the cell's words", Verb::Key("enter"), "region", WORDS),
    step("Back up to the prose", Verb::Wheel("region", WORDS, -800), "group", PROSE),
    step("Words selected in the prose bring Edit beside Comment and Request change", Verb::Select("group", PROSE), "toolbar", "Selected words"),
    step("Edit turns the paragraph into a field in its place, holding its Markdown, the words still selected", Verb::PressWithin("toolbar", "Selected words", "Edit"), "textbox", "Edit"),
    step("What he types takes the place of the words he selected", Verb::Typed("drawn in place"), "textbox", "Edit"),
    step("Return keeps it: the paragraph reads the new words, every other block as it was", Verb::Key("enter"), "region", WORDS),
    step("A cell of the table selected whole takes Edit too", Verb::SelectAll("cell", CELL), "toolbar", "Selected words"),
    step("Edit opens the cell's words in a field the width of the cell", Verb::PressWithin("toolbar", "Selected words", "Edit"), "textbox", "Edit"),
    step("New words for the cell", Verb::Typed(EDITED_CELL), "textbox", "Edit"),
    step("Return keeps them: the cell reads them, and the note on it stays, its words still there", Verb::Key("enter"), "cell", EDITED_CELL),
    step("A list item selected whole, then Edit", Verb::SelectAll("group", ITEM), "toolbar", "Selected words"),
    step("The item opens in a field", Verb::PressWithin("toolbar", "Selected words", "Edit"), "textbox", "Edit"),
    step("Words typed in it", Verb::Typed("Not kept"), "textbox", "Edit"),
    step("Esc lets them go: the item reads as it did", Verb::Key("escape"), "group", ITEM),
    step("The next list item selected whole, then Edit", Verb::SelectAll("group", SECOND_ITEM), "toolbar", "Selected words"),
    step("It opens in a field", Verb::PressWithin("toolbar", "Selected words", "Edit"), "textbox", "Edit"),
    step("New words for it", Verb::Typed(EDITED_ITEM), "textbox", "Edit"),
    step("Return keeps them in the draft", Verb::Key("enter"), "group", EDITED_ITEM),
    step("Ask for changes opens the box for words on the whole draft", Verb::Open("button", "Ask for changes"), "textbox", "Ask for changes"),
    step("Send sends the notes back, each edit as a Request change on its old words, and the sheet shuts", Verb::Open("button", "Send"), "region", "Thread"),
    step("In the thread the draft's card reads each note it sent: the edits arrive as Change to, on the words they replace", Verb::Look, "group", "Your words"),
    step("In the thread the description stands Sent back, under the release note the Job wrote as blocks", Verb::WheelTo("region", "Thread", -200), "article", NOTE),
    step("Text it replaces opens the words it was written over", Verb::OpenIn(NOTE, "Text it replaces"), "group", "The text it replaces"),
    step("Open reads the description in the reader", Verb::OpenIn(CARD, "Open"), "region", READER),
];
