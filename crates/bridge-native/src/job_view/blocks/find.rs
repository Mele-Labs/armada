//! Find in the document: ⌘F opens a box in the reader's controls, the words typed are marked wherever a text view holds
//! them, the page goes to the first, and Return and ⇧Return step through them, the current one marked more strongly.
//! What he typed is kept under the page, so the box opens on it again.

use gpui::Context;

use super::{key_of, BlockPage};
use ipc::blocks::BlockBody;

/// Where the find box's words are kept.
pub(super) fn find_key(job: &str, page: &str) -> String {
    format!("blocks-find:{job}:{page}")
}

impl BlockPage {
    /// The box opens, on the words kept for the page.
    pub(in crate::job_view) fn open_find(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        if !self.finding {
            self.finding = true;
            let kept = crate::drafts::kept(&find_key(&self.job, &self.page), cx).unwrap_or_default();
            if !kept.is_empty() && self.search.read(cx).value().is_empty() {
                self.search.update(cx, |search, cx| search.set_value(kept.clone(), window, cx));
                self.query = kept;
                self.find(cx);
            }
        }
        self.search.update(cx, |search, cx| search.focus(window, cx));
        cx.notify();
    }

    /// The box shuts and its marks go. The words stay kept.
    pub(in crate::job_view) fn close_find(&mut self, cx: &mut Context<Self>) {
        self.finding = false;
        self.matches.clear();
        self.paint(cx);
        cx.notify();
    }

    /// Every match of the words, in the page's order, and the page at the first.
    pub(super) fn find(&mut self, cx: &mut Context<Self>) {
        self.matches.clear();
        self.at_match = 0;
        let wanted = self.query.to_lowercase();
        if let (Some(document), false) = (self.document().cloned(), wanted.is_empty()) {
            for block in document.every_block() {
                let key = key_of(block);
                let mut keys = vec![key.clone()];
                if let BlockBody::Takes { takes, .. } = &block.body {
                    keys.extend(takes.iter().map(|take| format!("{key}/{}", take.id)));
                }
                for key in keys {
                    let Some(state) = self.texts.get(&key) else { continue };
                    let text = state.read(cx).rendered_text().as_str().to_string();
                    let lower = text.to_lowercase();
                    // Lower casing can move a byte offset; words are found only where it does not.
                    if lower.len() != text.len() {
                        continue;
                    }
                    self.matches.extend(lower.match_indices(&wanted).map(|(at, _)| (key.clone(), at..at + wanted.len())));
                }
            }
        }
        self.paint(cx);
        self.go_to_match(cx);
    }

    /// The next match, or with `by` -1 the one before, round the ends.
    pub(in crate::job_view) fn find_step(&mut self, by: i32, cx: &mut Context<Self>) {
        if self.matches.is_empty() {
            return;
        }
        let count = self.matches.len() as i32;
        self.at_match = (self.at_match as i32 + by).rem_euclid(count) as usize;
        self.paint(cx);
        self.go_to_match(cx);
    }

    fn go_to_match(&mut self, cx: &mut Context<Self>) {
        if let Some((key, _)) = self.matches.get(self.at_match).cloned() {
            let block = key.split('/').next().unwrap_or_default().to_string();
            self.go_to(&block, cx);
        }
        cx.notify();
    }

    /// Whether the find box holds the caret.
    pub(in crate::job_view) fn find_focused(&self, window: &gpui::Window, cx: &gpui::App) -> bool {
        use gpui::Focusable as _;
        self.finding && self.search.read(cx).focus_handle(cx).contains_focused(window, cx)
    }

    /// Where the find stands, as `2 of 7`, or that nothing matched. None while the box is empty.
    pub(in crate::job_view) fn find_said(&self) -> Option<String> {
        if self.query.is_empty() {
            return None;
        }
        Some(if self.matches.is_empty() { "No matches".to_string() } else { format!("{} of {}", self.at_match + 1, self.matches.len()) })
    }
}
