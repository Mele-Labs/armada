//! A quiz's page read as blocks: More like this on a row of its Decisions. On a question of the open round it is the
//! round's own toggle, the one the round's card presses, so the two read alike and it goes with his round as
//! `answer_quiz_round`'s `more_like_this`. On an answered question, which has no round to go with, it sends the Job a
//! message and reads sent. A row is its question by the question's words, which the row holds as the open round asks them.

use std::collections::HashMap;

use gpui::{Context, Entity, Window};
use ipc::blocks::{BlockBody, BlockDocument};

use super::{BlockPage, More};
use crate::job_view::JobView;

/// Every row of `document` that has an id, with its question's words.
fn rows_of(document: &BlockDocument) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for block in document.every_block() {
        if let BlockBody::Table { rows, row_ids, .. } = &block.body {
            for (cells, id) in rows.iter().zip(row_ids) {
                found.push((id.clone(), cells.first().map(|cell| cell.text()).unwrap_or_default().to_string()));
            }
        }
    }
    found
}

/// The words an answered row's More like this sends the Job.
fn more_questions(question: &str) -> String {
    format!("More questions like \"{question}\"")
}

/// How a row's ask is kept, so it reads sent while its page is open.
fn asked_key(path: &str, row: &str) -> String {
    format!("{path}|{row}")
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

    /// What More like this is on each row of the page `path`, by row id: the open round's toggle where its question waits
    /// there, and an answered row's ask everywhere else.
    pub(super) fn quiz_more(&self, job: &str, path: &str, document: Option<&BlockDocument>, cx: &gpui::App) -> HashMap<String, More> {
        let Some(document) = document else { return HashMap::new() };
        let round = self.open_round_of(job, path, cx).map(|(item, questions)| {
            let deck = self.deck_of(job, &item, questions.len());
            (questions, deck)
        });
        rows_of(document)
            .into_iter()
            .map(|(row, words)| {
                let waiting = round.as_ref().and_then(|(questions, deck)| questions.iter().position(|question| *question == words).map(|at| deck.more[at]));
                let more = match waiting {
                    Some(on) => More::Round { on },
                    None => More::Answered { sent: self.dock_of(job).is_some_and(|dock| dock.more_asked.contains(&asked_key(path, &row))) },
                };
                (row, more)
            })
            .collect()
    }

    /// More like this pressed on row `row` of a page. On a question of the open round it is on or off, as on the round's
    /// card. On an answered one it asks the Job for more, once, and the row reads sent.
    pub(super) fn quiz_more_pressed(&mut self, page: &Entity<BlockPage>, row: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (job, path, document) = {
            let held = page.read(cx);
            (held.job.to_string(), held.page.clone(), held.document().cloned())
        };
        let Some(document) = document else { return };
        let Some(question) = rows_of(&document).into_iter().find(|(one, _)| one == row).map(|(_, words)| words) else { return };
        let waiting = self.open_round_of(&job, &path, cx).and_then(|(item, questions)| questions.iter().position(|one| *one == question).map(|at| (item, questions.len(), at)));
        let Some((item, asked, at)) = waiting else {
            let key = asked_key(&path, row);
            if self.dock_of(&job).is_some_and(|dock| dock.more_asked.contains(&key)) {
                return;
            }
            let (sent_to, said) = (job.clone(), format!("blocks-more:{row}"));
            self.send_to_job(job, more_questions(&question), said, window, cx, move |this, _, cx| {
                if let Some(open) = this.pages.get_mut(sent_to.as_str()) {
                    open.dock.more_asked.insert(key);
                }
                this.blocks_worlds(cx);
                cx.notify();
            });
            return;
        };
        let mut deck = self.deck_of(&job, &item, asked);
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
    fn a_quiz_page_draws_discuss_and_more_like_this_on_each_row(cx: &mut gpui::TestAppContext) {
        let (_, cx, _) = read_in_its_tab(cx);
        for question in [HOME, WAIT, SWITCH] {
            assert!(drawn(cx, Role::Button, &format!("Discuss, {question}")), "Discuss on {question}");
        }
        assert!(drawn(cx, Role::Button, &format!("More like this, {SWITCH}")), "a question of the open round takes More like this");
        assert!(drawn(cx, Role::Button, &format!("More like this, {HOME}")), "an answered one asks the Job, having no round to go with");
        assert!(drawn(cx, Role::Button, &format!("More like this, {WAIT}")), "so does one he talked about, which the round asks again");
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

    #[gpui::test]
    fn more_like_this_on_an_answered_row_asks_the_job_once_and_reads_sent(cx: &mut gpui::TestAppContext) {
        let (view, cx, _) = read_in_its_tab(cx);
        let sent = |view: &Entity<JobView>, cx: &mut gpui::VisualTestContext| -> Vec<ipc::SendSessionMessageBody> {
            view.read_with(cx, |view, _| view.mock_posted.iter().filter(|(path, _)| path == "/sessions/message").map(|(_, body)| ipc::decode("SendSessionMessageBody", body.as_bytes()).expect("a message body")).collect())
        };
        assert!(sent(&view, cx).is_empty(), "nothing is sent before the press");
        pressed(cx, &format!("More like this, {HOME}"));
        let messages = sent(&view, cx);
        assert_eq!(messages.len(), 1, "one message goes to the Job");
        assert_eq!(messages[0].message.session_id.as_str(), JOB, "to the quiz's Job");
        assert_eq!(messages[0].message.text, format!("More questions like \"{HOME}\""), "in his words, naming the question");
        assert!(drawn(cx, Role::Button, &format!("More like this, sent, {HOME}")), "the button reads sent");
        assert!(!drawn(cx, Role::Button, &format!("More like this, {HOME}")), "and is no longer the ask");
        // It is no toggle: a second press sends nothing and the round keeps its own.
        pressed(cx, &format!("More like this, sent, {HOME}"));
        assert_eq!(sent(&view, cx).len(), 1, "a second press sends nothing");
        assert!(drawn(cx, Role::Button, &format!("More like this, sent, {HOME}")), "and it stays sent");
        let more = view.read_with(cx, |view, _| view.dock_of(JOB).and_then(|dock| dock.decks.get(ROUND)).map(|deck| deck.more.clone()));
        assert!(more.is_none_or(|more| more.iter().all(|on| !on)), "the round's own toggles are left as they were");
    }
}
