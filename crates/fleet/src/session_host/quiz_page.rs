//! The page Fleet writes for a quiz: a block document, `quiz-<title>.json`, the Decisions so far, one row a question.
//! **Fleet writes it, the Job does not**, from the rounds in the store, so it is the same page after a restart. Each row
//! is kept under its question's id, `q-<id>`, so his Discuss thread on a row and his More like this stay on it across
//! revisions. A quiz whose page was written as HTML before keeps that page as it was.

use ipc::blocks::{Block, BlockBody, BlockDocument, Cell, CellKind, Column, ColumnShape, DocumentTheme, MOST_ID_CHARS};
use ipc::QuizAnswer;

use super::draft_page::slug_of;

/// One question of the Decisions table: the newest wording, and the newest answer to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageRow {
    /// The question's id, which a later round's question of the same id replaces the wording of.
    pub id: String,
    pub question: String,
    /// Absent while the question has not been answered.
    pub answer: Option<QuizAnswer>,
    /// The round the answer was given in, else the round that asks it.
    pub round: u32,
}

/// What a page holds.
pub struct QuizPage<'a> {
    pub title: &'a str,
    pub summary: Option<&'a str>,
    pub rows: &'a [PageRow],
    /// The topics left, listed only where the quiz ended with some.
    pub left: &'a [String],
    /// The quiz is over: what is left is listed as not settled.
    pub ended: bool,
}

/// The page's file name under `.armada/documents/`.
pub fn file_name(title: &str) -> String {
    format!("quiz-{}{}", slug_of(title), ipc::blocks::BLOCKS_SUFFIX)
}

/// The id of each row, in order: `q-` and its question's id in a block id's letters, made unique where two read alike.
pub fn row_ids(rows: &[PageRow]) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for row in rows {
        let mut shaped = String::new();
        for one in row.id.chars() {
            if one.is_ascii_alphanumeric() {
                shaped.push(one.to_ascii_lowercase());
            } else if !shaped.ends_with('-') {
                shaped.push('-');
            }
        }
        // Room for `q-` before it and a `-<n>` after it.
        let shaped: String = shaped.trim_matches('-').chars().take(MOST_ID_CHARS - 6).collect();
        let base = format!("q-{}", shaped.trim_end_matches('-'));
        let mut id = base.clone();
        let mut next = 1;
        while ids.contains(&id) {
            next += 1;
            id = format!("{base}-{next}");
        }
        ids.push(id);
    }
    ids
}

/// The answer cell: what he chose, his own words, his note, or that he skipped it.
fn answer_words(answer: &QuizAnswer) -> String {
    if answer.skipped {
        return String::from("Skipped");
    }
    let mut lines = Vec::new();
    if !answer.chosen.is_empty() {
        lines.push(answer.chosen.join(", "));
    }
    lines.extend(answer.other.iter().map(|other| format!("Other: {other}")));
    lines.extend(answer.note.iter().map(|note| format!("Note: {note}")));
    lines.join("; ")
}

fn squeezed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn block(id: &str, body: BlockBody) -> Block {
    Block { id: Some(id.to_string()), span: None, row_span: None, surface: None, tone: None, body }
}

/// The page, whole: the summary as prose, Decisions as a heading and a table, and what is left as a list once it ended.
pub fn document_of(page: &QuizPage<'_>) -> BlockDocument {
    let mut blocks = Vec::new();
    let paragraphs = page.summary.into_iter().flat_map(|summary| summary.split("\n\n")).map(squeezed).filter(|one| !one.is_empty());
    for (at, paragraph) in paragraphs.enumerate() {
        blocks.push(block(&format!("summary-{}", at + 1), BlockBody::Prose { text: paragraph, size: Default::default() }));
    }
    if !page.rows.is_empty() {
        blocks.push(block("decisions", BlockBody::Heading { text: String::from("Decisions"), level: 2 }));
        let columns = vec![
            Column::Label(String::from("Question")),
            Column::Label(String::from("Your answer")),
            Column::Shaped(ColumnShape { label: String::from("Round"), kind: CellKind::Number, secondary: false }),
        ];
        let rows = page
            .rows
            .iter()
            .map(|row| vec![Cell::Text(row.question.clone()), Cell::Text(row.answer.as_ref().map(answer_words).unwrap_or_default()), Cell::Text(row.round.to_string())])
            .collect();
        blocks.push(block("decisions-table", BlockBody::Table { columns, rows, row_ids: row_ids(page.rows) }));
    }
    if page.ended && !page.left.is_empty() {
        blocks.push(block("not-settled", BlockBody::Heading { text: String::from("Not settled"), level: 2 }));
        blocks.push(block("not-settled-list", BlockBody::List { items: page.left.to_vec(), ordered: false }));
    }
    BlockDocument { title: format!("{} quiz", squeezed(page.title)), kind: String::from("quiz"), theme: DocumentTheme::default(), changes: Vec::new(), blocks }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str) -> PageRow {
        PageRow { id: id.to_string(), question: format!("Is {id} asked?"), answer: None, round: 1 }
    }

    #[test]
    fn a_rows_id_is_its_questions_in_a_block_ids_letters_and_unique() {
        let rows = [row("q1"), row("Fast_Path"), row("fast path"), row(&"x".repeat(60))];
        let ids = row_ids(&rows);
        assert_eq!(&ids[..3], ["q-q1", "q-fast-path", "q-fast-path-2"]);
        assert!(ids.iter().all(|id| ipc::blocks::id_shaped(id) && id.len() <= MOST_ID_CHARS), "{ids:?}");
    }

    #[test]
    fn the_page_reads_back_as_the_block_document_it_was_kept_as() {
        let left = [String::from("Which Jobs it may start")];
        let rows = [row("q1"), row("Fast_Path")];
        let page = document_of(&QuizPage { title: "First  mate", summary: Some("One.\n\n \n\nTwo."), rows: &rows, left: &left, ended: true });
        let text = ipc::encode(&page).expect("encodes");
        let read = ipc::blocks::read_kept(text.as_bytes()).unwrap_or_else(|said| panic!("{said}"));
        assert_eq!(read, page);
        assert_eq!(read.title, "First mate quiz");
        assert_eq!(read.ids(), ["summary-1", "summary-2", "decisions", "decisions-table", "not-settled", "not-settled-list"]);
    }
}
