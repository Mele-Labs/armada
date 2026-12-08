//! A draft on the Needs you card as he picked it: the ask naming the pull request it describes, that pull request's row, the
//! proposed description under a chip saying it replaces the current one, then the answers. The Job sent it as Markdown, so
//! it is one markdown block, drawn as the blocks it reads as; Copy copies the text as sent. Read it whole opens the review
//! sheet, where words selected in its prose, its list or a cell of its table take a Comment or a Request change, each kept
//! level with its words. The words are edited where they are drawn, with no field and no Edit: a press puts the caret at a
//! character, typing goes in there, ⌘B makes words bold, ↩ splits a paragraph, adds a list item or, on an empty one,
//! splits the list round a new paragraph, Tab goes to the next cell and ⌘Z takes an edit back. Ask for changes sends each edit as a Change to note on the words it replaces. The release note,
//! written as blocks, waits in the thread, where its card opens the text it replaces. A comment sent back with no words has no
//! quote bar. The mock is
//! `blocks-draft-threads.json`.
use super::{press_on, step, Step, Verb};

const JOB: &str = "Describe the block drafts change";
const CARD: &str = "Draft: Pull request description";
const NOTE: &str = "Draft: Release note for 0.43";
const NO_WORDS: &str = "Draft: Comment on #4343";
const READER: &str = "Reader: Pull request description";
const WORDS: &str = "Draft words: Pull request description";
const PROSE: &str = "Drafts made with propose_draft are block documents. Bridge d\u{2026}";
const ITEM: &str = "A markdown block holds Markdown as written";
const CELL: &str = "bridge-native";
const EDITED_CELL: &str = "bridge-native tests";
const NEW_ITEM: &str = "A cell keeps to one line";
const BETWEEN: &str = "Between the two lists";

pub static STEPS: &[Step] = &[
    press_on("A Job that put a pull request description to him: it stands on the Needs you card", "row", JOB, "article", CARD),
    step("A draft he sent back with Ask for changes and no words of his own stands Sent back, with no quote bar beside it", Verb::Absent("group", "Your words"), "article", NO_WORDS),
    step("The ask names the pull request it describes, its number in the open hue", Verb::Look, "heading", "Approve this description for #4343"),
    step("Under it the pull request's row, as the right panel draws it: its Checks passed and its branch", Verb::Look, "button", "Pull request #4343 Draw drafts as markdown blocks"),
    step("The proposed description, with an amber chip: it replaces the description the pull request has now", Verb::Look, "status", "Replaces the current description"),
    step("The Job sent it as Markdown, drawn as blocks at a smaller size, its foot faded where it runs on", Verb::Look, "group", "Draft"),
    step("Copy puts the Markdown on the clipboard as the Job sent it, the text it is handed on his Approve", Verb::OpenIn(CARD, "Copy"), "button", "Copied"),
    step("A wide window leaves the sheet room for notes beside the words", Verb::Widen(2400), "article", CARD),
    step("Read it whole opens the review sheet on it, drawn as blocks with room for notes beside them", Verb::OpenIn(CARD, "Read it whole"), "region", WORDS),
    step("The sheet's foot holds its answers and no Edit: the words are edited where they stand", Verb::Look, "toolbar", "Answer"),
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
    step("A press mid-sentence puts the caret at that character, a blinking line in the accent hue, with no field, no outline and no Edit", Verb::Press, "group", PROSE),
    step("⌥← takes the caret to the start of the word", Verb::Key("alt-left"), "group", PROSE),
    step("What he types goes in at the caret, and Copy stays bold with no stars drawn", Verb::Typed("system "), "group", PROSE),
    step("Words selected by a drag bring Comment and Request change over them, as before", Verb::Select("group", PROSE), "toolbar", "Selected words"),
    step("⌘B makes them bold: the Markdown gains its stars, drawn as bold type", Verb::Key("cmd-b"), "group", PROSE),
    step("A press in the paragraph's first word", Verb::PressStart("group", PROSE), "group", PROSE),
    step("⌘← then ↓ take the caret to the start of the next line, where the words wrap, not to the end of the line above", Verb::Keys(&["cmd-left", "down"]), "group", PROSE),
    step("Back to the paragraph's first word", Verb::PressStart("group", PROSE), "group", PROSE),
    step("⌥→ takes the caret past the first sentence", Verb::Keys(&["alt-right", "alt-right", "alt-right", "alt-right", "alt-right", "alt-right", "alt-right", "alt-right", "right"]), "group", PROSE),
    step("↩ splits the paragraph there: two paragraphs, the second starting at Bridge", Verb::Key("enter"), "textbox", "Draft words"),
    step("A press in a list item", Verb::Press, "group", ITEM),
    step("At the item's end ↩ adds an item under it", Verb::Keys(&["cmd-right", "enter"]), "textbox", "Draft words"),
    step("The new item's words", Verb::Typed(NEW_ITEM), "group", NEW_ITEM),
    step("⌘← takes the caret to the item's start", Verb::Key("cmd-left"), "textbox", "Draft words"),
    step("A space typed there stays while the caret is in the item, and goes when it leaves", Verb::Typed(" "), "textbox", "Draft words"),
    step("At the item's end ↩ adds an empty item, with two items under it", Verb::Keys(&["cmd-right", "enter"]), "textbox", "Draft words"),
    step("↩ on the empty item splits the list: a new paragraph stands between its two halves", Verb::Key("enter"), "group", "New paragraph"),
    step("Words typed in it are a paragraph between the lists", Verb::Typed(BETWEEN), "group", BETWEEN),
    step("A press in a cell of the table puts the caret in it", Verb::Press, "cell", CELL),
    step("⌘→ takes the caret to the cell's end", Verb::Key("cmd-right"), "cell", CELL),
    step("Words typed in the cell, which stays one line", Verb::Typed(" tests"), "cell", EDITED_CELL),
    step("Tab goes to the next cell", Verb::Key("tab"), "cell", "212"),
    step("⌘Z takes the last edit back: the cell reads as it did", Verb::Key("cmd-z"), "cell", CELL),
    step("⇧⌘Z puts it back", Verb::Key("shift-cmd-z"), "cell", EDITED_CELL),
    step("Ask for changes opens the box for words on the whole draft", Verb::Open("button", "Ask for changes"), "textbox", "Ask for changes"),
    step("Send sends the notes back, each edit as a Request change on its old words, and the sheet shuts", Verb::Open("button", "Send"), "region", "Thread"),
    step("In the thread the draft's card reads each note it sent: the edits arrive as Change to, on the words they replace", Verb::Look, "group", "Your words"),
    step("In the thread the description stands Sent back, under the release note the Job wrote as blocks", Verb::WheelTo("region", "Thread", -200), "article", NOTE),
    step("Text it replaces opens the words it was written over", Verb::OpenIn(NOTE, "Text it replaces"), "group", "The text it replaces"),
    step("Open reads the description in the reader", Verb::OpenIn(CARD, "Open"), "region", READER),
];
