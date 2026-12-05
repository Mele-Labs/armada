//! A document a Job wrote as blocks: its card in the thread, a miniature of its first blocks; then read in the reader,
//! its controls on one row, the request he holds ready to send, notes level with their words, the contents in a menu,
//! code to copy and run, find, a comment on selected words, and a pick sent from its takes; then a longer one, the
//! design page written as blocks, with wide tables, prose beside code and two pull request cards; last, that page read in
//! the review sheet of a Job that owes it, a note held on a table cell's words whose thread grows from the note in the
//! gutter, and a pull request card that shuts the
//! sheet with its tab in front. Before the sheet, a note on the sample document's whole chart. Last, a document only to
//! read as Fleet keeps one, named by its absolute path with a space in it, opened from its Artifacts row into the review
//! sheet, and a note held on a cell whose words run past their column. The documents are the mock's
//! (`blocks-check-bay.json`, `blocks-better-way-of-working.json`, `blocks-block-documents.json`).

use super::{press_on, step, Step, Verb};

const JOB: &str = "Write up the Check bay's first week";
const CARD: &str = "Document: Sample: a living document, Revision 4";
const DESIGN: &str = "Reader: A better way of working in Armada";

const PAGE: &str = "Document: Sample: a living document";
const DESIGN_PAGE: &str = "Document: A better way of working in Armada";
const DESIGN_CARD: &str = "Document: A better way of working in Armada, Revision 20";
const TRAIN: &str = "Each card is the Job as Fleet has it now: its state, how far\u{2026}";
const RUNS: &str = "The newest ten runs. A failed run goes back to its Job with\u{2026}";
const CODE: &str = "Code: armada check crates/bridge-native:test --changed";
const READ_JOB: &str = "Plugin manifest";
const CELL: &str = "Documents";
const HOT: &str = "Open Hot-patched dev window";
/// His document's Artifacts row.
const ALONE_ROW: &str = "Open page Block documents: what was built and what is left";
const ALONE_PAGE: &str = "Document: Block documents: what was built and what is left";

pub static STEPS: &[Step] = &[
    press_on("A Job that wrote two documents: each card draws the page's first blocks, this one a table", "row", JOB, "article", DESIGN_CARD),
    step("A wide window leaves room for the page and its notes", Verb::Widen(2400), "article", DESIGN_CARD),
    step("Above it, the first", Verb::WheelTo("region", "Thread", -200), "article", CARD),
    step("The first leads with a chart", Verb::Lead("region", "Thread"), "article", CARD),
    step("Open reads it in the reader, drawn from its blocks", Verb::OpenIn(CARD, "Open"), "region", "Reader: Sample: a living document"),
    step("The revision and the contents at the left of one row, find and share at the right", Verb::Look, "toolbar", "Reader acts"),
    step("The request he holds stands at the top of the notes, ready to send", Verb::Look, "button", "Send 1 request"),
    step("Show unfolds the Job's lines for what changed", Verb::Open("button", "Show what changed"), "list", "What changed"),
    step("A note stands level with its words; the pointer on it lights the words and the line", Verb::Hover, "button", "Note on \u{201c}a median of 48 seconds\u{201d}"),
    step("Contents lists the sections, the one he is in marked", Verb::Open("button", "Contents"), "menu", "Contents"),
    step("A section picked goes to it: each cell of the table keeps room either side", Verb::Open("menuitemcheckbox", "Every check run"), "heading", "Every check run"),
    step("In its run table a cell reads inline markdown as prose does: code for the car, strong for a Job, and a link the pointer turns to a hand", Verb::Hover, "cell", "Plugin manifest"),
    step("T opens the contents from the keys", Verb::Key("t"), "menu", "Contents"),
    step("Code stands with Run and Copy along its top", Verb::Open("menuitemcheckbox", "How it was measured"), "group", CODE),
    step("Copy puts it on the clipboard and reads Copied for a moment", Verb::PressOn("button", "Copy"), "button", "Copied"),
    step("Run runs it on his Mac, as a run in the thread does", Verb::Look, "button", "Run"),
    step("\u{2318}F opens find in the row", Verb::Key("cmd-f"), "searchbox", "Find in the document"),
    step("Each match is marked, the page at the first, and where it stands beside the box", Verb::Typed("bay"), "searchbox", "Find in the document"),
    step("Return goes to the next", Verb::Key("enter"), "searchbox", "Find in the document"),
    step("Another word: the heading it is in, the words under it and the table's cells are marked alike", Verb::Keys(&["backspace", "backspace", "backspace", "r", "u", "n"]), "searchbox", "Find in the document"),
    step("Esc shuts find", Verb::Key("escape"), "button", "Find"),
    step("Back at the cards on the train", Verb::Lead("region", PAGE), "group", TRAIN),
    step("Words selected lower on the page bring a small bar just above them", Verb::Select("group", RUNS), "toolbar", "Selected words"),
    step("Comment opens its card in the gutter, level with the words", Verb::PressOn("button", "Comment"), "textbox", "Comment"),
    step("Every key goes to the box: D, R and S are letters while he types", Verb::Typed("Does this read right"), "textbox", "Comment"),
    step("Esc closes the box, and what he wrote is kept", Verb::Key("escape"), "toolbar", "Reader acts"),
    step("The contents again", Verb::Open("button", "Contents"), "menu", "Contents"),
    step("The takes sit at Decide, the Job's pick first", Verb::Open("menuitemcheckbox", "Decide"), "radiogroup", "How many check bays?"),
    step("Pick a take", Verb::Press, "radio", "Two bays"),
    step("Send pick sends it to the Job", Verb::Open("button", "Send pick"), "status", "You picked Two bays"),
    step("The Job's other document opens from its artifacts", Verb::Open("button", "Open page A better way of working in Armada"), "region", DESIGN),
    step("Decisions: a wide table, its longer words wrapping in their columns", Verb::Lead("region", DESIGN_PAGE), "heading", "Decisions"),
    step("Prose beside code on a grid, and a table of keys", Verb::Lead("region", DESIGN_PAGE), "heading", "The Job decides the layout"),
    step("Two pull request cards side by side", Verb::Lead("region", DESIGN_PAGE), "group", "Compile the hot feature in CI"),
    step("The order of work, a status for each group, and the caution at the end", Verb::Lead("region", DESIGN_PAGE), "heading", "What was not decided or measured"),
    press_on("Another Job owes two documents to read: Review all stands on its Needs you band", "row", READ_JOB, "button", "Review all"),
    step("The second it owes is the sample document, picked on the band", Verb::PressOn("button", "Page: Sample: a living document"), "button", "Now: Page: Sample: a living document"),
    step("Review all opens the review sheet on it, drawn from its blocks", Verb::Open("button", "Review all"), "region", PAGE),
    step("Its chart", Verb::Lead("region", PAGE), "img", "Chart"),
    step("A press on the chart takes the whole chart and brings the bar over its top", Verb::PressOn("img", "Chart"), "toolbar", "Selected chart"),
    step("Comment opens its card in the gutter, level with the chart's top", Verb::PressOn("button", "Comment"), "textbox", "Comment"),
    step("He writes his note", Verb::Typed("Mark the minute a car waits too long"), "textbox", "Comment"),
    step("Hold keeps it: the note on the chart quotes nothing and stands level with its top", Verb::PressOn("button", "Hold"), "button", "Note on the chart"),
    step("Esc shuts the sheet", Verb::Key("escape"), "button", "Review all"),
    step("The first it owes, the design page, picked on the band", Verb::PressOn("button", "Page: A better way of working in Armada"), "button", "Now: Page: A better way of working in Armada"),
    step("Review all opens the review sheet on it", Verb::Open("button", "Review all"), "region", DESIGN_PAGE),
    step("Its Decisions table", Verb::Lead("region", DESIGN_PAGE), "heading", "Decisions"),
    step("A drag across a table cell from its edge selects its words and brings the bar, as in prose", Verb::SelectAll("cell", CELL), "toolbar", "Selected words"),
    step("Comment opens its card in the gutter, level with them", Verb::PressOn("button", "Comment"), "textbox", "Comment"),
    step("He writes his note", Verb::Typed("Say which round settled this"), "textbox", "Comment"),
    step("Hold keeps it: the note stands level with the cell's words, its line across the gutter", Verb::PressOn("button", "Hold"), "button", "Note on \u{201c}Documents\u{201d}"),
    step("At rest, the note is the gutter's width", Verb::Look, "button", "Note on \u{201c}Documents\u{201d}"),
    step("A press on the note grows it in place into its thread, left over the gap and down, the caret in its Reply", Verb::PressOn("button", "Note on \u{201c}Documents\u{201d}"), "dialog", "Comment thread"),
    step("The cell it is on stays in sight, a gap short of the card", Verb::Look, "cell", CELL),
    step("He writes his reply in the card", Verb::Typed("The second round"), "textbox", "Reply"),
    step("Esc folds the card back into the note, and what he wrote is kept", Verb::Key("escape"), "button", "Note on \u{201c}Documents\u{201d}"),
    step("A press on the cell's words opens it again", Verb::PressStart("cell", CELL), "dialog", "Comment thread"),
    step("A press on its quote folds it back", Verb::PressOn("button", "Close the thread"), "button", "Note on \u{201c}Documents\u{201d}"),
    step("The pull request cards further down", Verb::Lead("region", DESIGN_PAGE), "button", HOT),
    step("A press on a card shuts the sheet, its pull request's tab in front", Verb::Open("button", HOT), "region", "Pull request #4245"),
    step("The pull request's tab shuts", Verb::PressOn("button", "Close Pull request #4245"), "button", ALONE_ROW),
    step("A document only to read, kept at Fleet's own path, opens from its Artifacts row in the review sheet", Verb::Open("button", ALONE_ROW), "region", ALONE_PAGE),
    step("Its table of blocks", Verb::Lead("region", ALONE_PAGE), "heading", "The blocks"),
    step("A drag across a cell whose words run past their column selects them whole and brings the bar", Verb::SelectAll("cell", "prose, heading"), "toolbar", "Selected words"),
    step("Comment opens its card in the gutter, level with them", Verb::PressOn("button", "Comment"), "textbox", "Comment"),
    step("He writes his note", Verb::Typed("Say where a note on a card goes"), "textbox", "Comment"),
    step("Hold keeps it, level with the cell's words", Verb::PressOn("button", "Hold"), "button", "Note on \u{201c}prose, heading\u{201d}"),
];
