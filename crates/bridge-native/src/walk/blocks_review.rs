//! A block document read in the review sheet of a Job that owes it: a note on the sample document's whole chart, then
//! on the design page a note held on a table cell's words whose thread grows from the note in the gutter, and a pull
//! request card that shuts the sheet with its tab in front. Last, a document only to read as Fleet keeps one, named by
//! its absolute path with a space in it, opened from its Artifacts row into the review sheet, and a note held on a cell
//! whose words run past their column. The documents are the mock's (`blocks-check-bay.json`,
//! `blocks-better-way-of-working.json`, `blocks-block-documents.json`).
use super::{press_on, step, Step, Verb};

const READ_JOB: &str = "Plugin manifest";
const PAGE: &str = "Document: Sample: a living document";
const DESIGN_PAGE: &str = "Document: A better way of working in Armada";
const CELL: &str = "Documents";
const HOT: &str = "Open Hot-patched dev window";
/// His document's Artifacts row.
const ALONE_ROW: &str = "Open page Block documents: what was built and what is left";
const ALONE_PAGE: &str = "Document: Block documents: what was built and what is left";

pub static STEPS: &[Step] = &[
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
