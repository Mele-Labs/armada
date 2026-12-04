//! A quiz's page read as blocks: More like this on a row of its Decisions is the open round's own toggle, the one the
//! round's card presses, so the two read alike and it goes with his round as `answer_quiz_round`'s `more_like_this`. A
//! row is its question by the question's words, which the row holds as the open round asks them.

use std::collections::HashMap;

use gpui::{Context, Entity};
use ipc::blocks::{BlockBody, BlockDocument};

use super::BlockPage;
use crate::job_view::JobView;

/// Each row of `document` whose question is one of `questions`, by its id, with the question's place among them.
fn open_rows(document: &BlockDocument, questions: &[String]) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    for block in document.every_block() {
        if let BlockBody::Table { rows, row_ids, .. } = &block.body {
            for (cells, id) in rows.iter().zip(row_ids) {
                let words = cells.first().map(|cell| cell.text()).unwrap_or_default();
                found.extend(questions.iter().position(|question| question == words).map(|at| (id.clone(), at)));
            }
        }
    }
    found
}

impl JobView {
    /// The round of Job `job` open on the quiz whose page is `path`: its item's id, and its questions' words in order.
    fn open_round_of(&self, job: &str, path: &str, cx: &gpui::App) -> Option<(String, Vec<String>)> {
        let list = self.list.read(cx);
        let record = list.record(job)?;
        record.waiting_for.iter().find_map(|item| {
            let quiz = item.quiz.as_ref().filter(|quiz| quiz.page == path)?;
            Some((item.id.clone(), quiz.questions.iter().map(|question| question.question.clone()).collect()))
        })
    }

    /// The rows of the page `path` whose question waits in its open round, by row id, and whether More like this is on.
    pub(super) fn quiz_more(&self, job: &str, path: &str, document: Option<&BlockDocument>, cx: &gpui::App) -> HashMap<String, bool> {
        let (Some(document), Some((item, questions))) = (document, self.open_round_of(job, path, cx)) else { return HashMap::new() };
        let deck = self.deck_of(job, &item, questions.len());
        open_rows(document, &questions).into_iter().map(|(row, at)| (row, deck.more[at])).collect()
    }

    /// More like this pressed on row `row` of a page: on or off for its question in the open round, as on the round's card.
    pub(super) fn quiz_more_pressed(&mut self, page: &Entity<BlockPage>, row: &str, cx: &mut Context<Self>) {
        let (job, path, document) = {
            let held = page.read(cx);
            (held.job.to_string(), held.page.clone(), held.document().cloned())
        };
        let Some(((item, questions), document)) = self.open_round_of(&job, &path, cx).zip(document) else { return };
        let Some(at) = open_rows(&document, &questions).into_iter().find(|(one, _)| one == row).map(|(_, at)| at) else { return };
        let mut deck = self.deck_of(&job, &item, questions.len());
        deck.more[at] = !deck.more[at];
        if let Some(open) = self.pages.get_mut(job.as_str()) {
            open.dock.decks.insert(item, deck);
        }
        self.blocks_worlds(cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use gpui::{px, size, Bounds, Entity, Modifiers, Pixels, Role};

    use super::super::{BlockPage, Place};
    use crate::job_view::parts_fold::{drawn, redraw, rooted_job};
    use crate::job_view::reader::reader_id;
    use crate::job_view::row_tabs::RowKind;
    use crate::job_view::JobView;

    /// A Job whose quiz is in its second round, and the page Fleet wrote for it.
    const JOB: &str = "quiz-job";
    const PAGE: &str = "quiz-first-mate.json";
    const ROUND: &str = "quiz:first-mate-2";
    /// A question answered in the first round, one the second asks that he has talked about, and one it asks that he has not.
    const HOME: &str = "Where does the first mate live?";
    const WAIT: &str = "How long does Fleet wait on an errand?";
    const SWITCH: &str = "Who flips a switch?";

    fn bounds_of(cx: &mut gpui::VisualTestContext, role: Role, name: &str) -> Bounds<Pixels> {
        cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().rev().find(|one| one.role == role && one.name == name).map(|one| one.bounds))
            .unwrap_or_else(|| panic!("{name} was not drawn"))
    }

    fn pressed(cx: &mut gpui::VisualTestContext, name: &str) {
        let at = bounds_of(cx, Role::Button, name).center();
        cx.simulate_click(at, Modifiers::default());
        redraw(cx);
    }

    /// The Job open and its quiz's page read in its tab, at its Decisions.
    fn read_in_its_tab(cx: &mut gpui::TestAppContext) -> (Entity<JobView>, &mut gpui::VisualTestContext, Entity<BlockPage>) {
        let (view, cx) = rooted_job(cx, "quiz-blocks", JOB, size(px(2400.), px(1200.)), |_| {});
        view.update_in(cx, |view, window, cx| view.open_document(PAGE, window, cx));
        redraw(cx);
        redraw(cx);
        redraw(cx);
        let page = view.read_with(cx, |view, _| view.block_pages.get(Place::Tab, JOB, PAGE)).expect("the tab draws the page from its blocks");
        page.update(cx, |page, cx| page.go_to("decisions-table", cx));
        redraw(cx);
        (view, cx, page)
    }

    #[gpui::test]
    fn a_quiz_page_draws_discuss_on_each_row_and_more_like_this_on_the_open_rounds_questions(cx: &mut gpui::TestAppContext) {
        let (_, cx, _) = read_in_its_tab(cx);
        for question in [HOME, WAIT, SWITCH] {
            assert!(drawn(cx, Role::Button, &format!("Discuss, {question}")), "Discuss on {question}");
        }
        assert!(drawn(cx, Role::Button, &format!("More like this, {SWITCH}")), "a question of the open round takes More like this");
        assert!(!drawn(cx, Role::Button, &format!("More like this, {HOME}")), "an answered one has no round to go with");
    }

    #[gpui::test]
    fn discuss_on_a_row_opens_its_thread_or_a_note_on_its_question(cx: &mut gpui::TestAppContext) {
        let (view, cx, _) = read_in_its_tab(cx);
        let name = reader_id(RowKind::Document, PAGE);
        // He has not talked about the last: a note opens on its words, on its row, its box under the row.
        pressed(cx, &format!("Discuss, {SWITCH}"));
        let anchor = view.read_with(cx, |view, _| view.reader_of(JOB, &name).and_then(|held| held.margin.new.as_ref()).map(|new| (new.anchor.quote.clone(), new.anchor.block.clone(), new.anchor.section.clone())));
        assert_eq!(anchor, Some((SWITCH.to_string(), Some(String::from("q-switch")), Some(String::from("Decisions")))));
        assert!(drawn(cx, Role::TextInput, "Comment"), "its box is drawn");
        // Esc puts the box away. He has talked about this one, above it: its thread opens.
        cx.simulate_keystrokes("escape");
        redraw(cx);
        pressed(cx, &format!("Discuss, {WAIT}"));
        assert_eq!(view.read_with(cx, |view, _| view.reader_of(JOB, &name).and_then(|held| held.margin.on.clone())), Some(String::from("m1")));
    }

    #[gpui::test]
    fn more_like_this_on_a_row_is_the_rounds_own_toggle(cx: &mut gpui::TestAppContext) {
        let (view, cx, _) = read_in_its_tab(cx);
        let more = |view: &Entity<JobView>, cx: &mut gpui::VisualTestContext| view.read_with(cx, |view, _| view.dock_of(JOB).and_then(|dock| dock.decks.get(ROUND)).map(|deck| deck.more.clone()));
        pressed(cx, &format!("More like this, {SWITCH}"));
        assert_eq!(more(&view, cx), Some(vec![false, false, true]), "the round's third question, as the card's own press keeps it");
        assert!(drawn(cx, Role::Button, &format!("More like this, on, {SWITCH}")), "and it is lit");
        pressed(cx, &format!("More like this, on, {SWITCH}"));
        assert_eq!(more(&view, cx), Some(vec![false, false, false]), "a second press puts it off");
    }
}
