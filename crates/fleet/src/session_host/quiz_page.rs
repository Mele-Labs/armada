//! The page Fleet writes for a quiz: `.armada/documents/quiz-<title>.html`, the Decisions so far, one row a question.
//! **Fleet writes it, the Job does not**, from the rounds in the store, so it is the same page after a restart. The
//! rows are what his Discuss thread anchors to, and the buttons on a row are page actions Fleet already runs.

use ipc::QuizAnswer;

use super::draft_page::{escaped, slug_of};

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
    /// The quiz is over: the page is one thing to review.
    pub ended: bool,
}

/// The page's file name under `.armada/documents/`.
pub fn file_name(title: &str) -> String {
    format!("quiz-{}.html", slug_of(title))
}

/// The answer cell's lines: what he chose, his own words, his note, or that he skipped it.
fn answer_lines(answer: &QuizAnswer) -> Vec<String> {
    if answer.skipped {
        return vec![String::from("Skipped")];
    }
    let mut lines = Vec::new();
    if !answer.chosen.is_empty() {
        lines.push(answer.chosen.join(", "));
    }
    lines.extend(answer.other.iter().map(|other| format!("Other: {other}")));
    lines.extend(answer.note.iter().map(|note| format!("Note: {note}")));
    lines
}

fn row_html(row: &PageRow, out: &mut String) {
    let question = escaped(&row.question);
    let id = escaped(&row.id);
    out.push_str(&format!("<tr><td>{question}</td><td>"));
    if let Some(answer) = &row.answer {
        let lines: Vec<String> = answer_lines(answer).iter().map(|line| escaped(line)).collect();
        out.push_str(&lines.join("<br>"));
        if !lines.is_empty() {
            out.push_str("<br>");
        }
        // `item` is what the press names, and the row's words go with it, so the Job reads which question.
        for (act, label) in [("discuss", "Discuss"), ("more", "More like this")] {
            out.push_str(&format!("<armada-action id=\"{act}-{id}\" act=\"message\" label=\"{label}\" item=\"{question}\"></armada-action> "));
        }
    }
    out.push_str(&format!("</td><td>{}</td></tr>\n", row.round));
}

/// The page, whole. Everything the Job or he wrote is escaped, and the page carries no script.
pub fn page_of(page: &QuizPage<'_>) -> String {
    let title = escaped(&format!("{} quiz", page.title.split_whitespace().collect::<Vec<_>>().join(" ")));
    let review = if page.ended { "<meta name=\"armada-review\" content=\"approve\">\n" } else { "" };
    let mut out = format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>{title}</title>\n{review}\
         <link rel=\"stylesheet\" href=\"armada-kit.css\">\n</head>\n<body>\n<h1>{title}</h1>\n"
    );
    if let Some(summary) = page.summary {
        for paragraph in summary.split("\n\n").map(str::trim).filter(|one| !one.is_empty()) {
            let words = paragraph.split_whitespace().collect::<Vec<_>>().join(" ");
            out.push_str(&format!("<p>{}</p>\n", escaped(&words)));
        }
    }
    if !page.rows.is_empty() {
        out.push_str("<h2>Decisions</h2>\n<table>\n<thead><tr><th>Question</th><th>Your answer</th><th>Round</th></tr></thead>\n<tbody>\n");
        page.rows.iter().for_each(|row| row_html(row, &mut out));
        out.push_str("</tbody>\n</table>\n");
    }
    if page.ended && !page.left.is_empty() {
        out.push_str("<h2>Not settled</h2>\n<ul>\n");
        page.left.iter().for_each(|topic| out.push_str(&format!("<li>{}</li>\n", escaped(topic))));
        out.push_str("</ul>\n");
    }
    out.push_str("</body>\n</html>\n");
    out
}
