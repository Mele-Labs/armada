//! A draft (`propose_draft`) drawn as blocks: whole on its card in the thread and in the review sheet, and a block at a
//! time in the reader, which keeps its notes and what moved beside each of its own blocks. In the review sheet a draft
//! sent as text is edited where it is drawn (`draft_edit.rs`). A draft the Job
//! wrote as blocks draws them; one it sent as Markdown is one markdown block, drawn as the blocks it reads as
//! (`ipc::blocks::markdown`). Copy copies the Markdown, which is what the Job is handed on his OK.

use std::time::Duration;

use gpui::{div, prelude::*, AnyElement, App, Context, Entity, SharedString, StyleRefinement, Subscription, Window};
use ipc::blocks::markdown::{blocks_of, DraftBlocks};
use ipc::blocks::{Block, BlockDocument};
use ipc::{DraftHow, ItemNote, NoteOn, SessionRow, ThreadItem};

use super::theme::Shape;
use super::{BlockEvent, BlockPage, Note, Place, Read, Room, World};
use crate::job_view::JobView;
use crate::look::{token, ActiveLook as _};

/// How long a draft's Copy reads Copied.
const COPIED_FOR: Duration = Duration::from_millis(1500);

/// The blocks a draft's row draws: the fixed words he approved with, else the blocks the Job wrote, else the text it sent.
/// Words sent as text are one markdown block holding them as sent, so Copy and his Approve hand back the same bytes.
pub(in crate::job_view) fn drawn_of(text: &str, blocks: Option<&DraftBlocks>, fixed: Option<&str>) -> Vec<Block> {
    match (fixed, blocks) {
        (Some(fixed), _) => as_markdown(fixed),
        (None, Some(blocks)) => blocks.blocks(),
        (None, None) => as_markdown(text),
    }
}

/// Words sent as text, as one markdown block, `b1` as Fleet names a block written without an id.
pub(super) fn as_markdown(text: &str) -> Vec<Block> {
    vec![Block { id: Some("b1".into()), span: None, row_span: None, surface: None, tone: None, body: ipc::blocks::BlockBody::Markdown { text: text.to_string() } }]
}

/// A reader block's words as blocks, each id `<its block>-<n>`, so a note on `b3` marks the words of `b3-1`.
pub(in crate::job_view) fn typed_of(block: &str, source: &str) -> Vec<Block> {
    blocks_of(source).into_iter().enumerate().map(|(at, one)| Block { id: Some(format!("{block}-{}", at + 1)), ..one }).collect()
}

/// The reader's blocks as the Job wrote them, where its Markdown reads back as the same types in the same order: a
/// callout keeps its tone and a table its status column. Else the blocks as read.
pub(in crate::job_view) fn as_written(read: Vec<Block>, written: Option<Vec<Block>>) -> Vec<Block> {
    let Some(written) = written else { return read };
    let same = written.len() == read.len() && written.iter().zip(&read).all(|(one, two)| std::mem::discriminant(&one.body) == std::mem::discriminant(&two.body));
    if !same {
        return read;
    }
    read.into_iter().zip(written).map(|(read, written)| Block { id: read.id, ..written }).collect()
}

/// His edits to a draft sent as text: the Job's text they were made on, and the text with them, which the draft is drawn
/// as and his Approve sends. His Ask for changes sends each piece changed between the two as a note.
pub(in crate::job_view) struct HeldEdits {
    was: String,
    now: String,
}

impl HeldEdits {
    /// His text as it goes out: sent, copied, noted or drawn away from his caret, with no space kept where words start.
    fn sent(&self) -> String {
        super::live::inline::bare_spaces(&self.now)
    }
}

/// Whether two texts read the same, white space aside: a change to spaces alone is no change to send.
fn same_words(one: &str, two: &str) -> bool {
    one.split_whitespace().eq(two.split_whitespace())
}

/// What a draft sent back with notes reads in the thread: each note on its words, then his words on the whole.
pub(in crate::job_view) fn sent_said(words: &str, notes: &[ItemNote]) -> String {
    let quoted = notes.iter().map(|note| match note.on.as_ref().filter(|on| !on.quote.trim().is_empty()) {
        Some(on) => format!("\u{201c}{}\u{201d} {}", on.quote.trim(), note.text),
        None => note.text.clone(),
    });
    quoted.chain((!words.trim().is_empty()).then(|| words.trim().to_string())).collect::<Vec<_>>().join("\n")
}

/// Where a draft is drawn whole: its card in the thread (`card`), the Needs you card over the box (`ask`), or the review
/// sheet (`sheet`).
pub(in crate::job_view) fn draft_key(at: &str, job: &str, row: &str) -> String {
    format!("{at}\u{1f}{job}\u{1f}{row}")
}

impl BlockPage {
    /// A draft's blocks, under its title: drawn again only where they changed.
    pub(in crate::job_view) fn drafted(&mut self, title: &str, blocks: Vec<Block>, cx: &mut Context<Self>) {
        if self.document().is_some_and(|held| held.blocks == blocks && held.title == title) {
            return;
        }
        self.arrived(Ok(BlockDocument { title: title.to_string(), kind: String::from("draft"), theme: Default::default(), changes: Vec::new(), blocks }), cx);
    }

    /// A draft whole: its blocks one under another, with no head, notes or scroll of its own.
    pub(super) fn drafted_column(&self, shape: &std::rc::Rc<Shape>, cx: &Context<Self>) -> AnyElement {
        let Read::Ready(document) = &self.read else { return div().into_any_element() };
        let look = &shape.look;
        let width = self.frame.get().size.width;
        let frame = self.frame.clone();
        let probe = gpui::canvas(move |bounds, _, _| frame.set(bounds), |_, _, _, _| {}).absolute().top_0().left_0().size_full();
        div()
            .id(SharedString::from(format!("blocks:{}", self.page)))
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .text_color(look.color(token::FG_DEFAULT))
            .children(document.blocks.iter().map(|block| self.block(block, shape, Room::Wide, width, cx)))
            .child(probe)
            .into_any_element()
    }

    /// The blocks named, one under another: what the reader draws of one of its blocks.
    fn slice(&self, ids: &[String], cx: &Context<Self>) -> AnyElement {
        let Read::Ready(document) = &self.read else { return div().into_any_element() };
        let app = cx.look().clone();
        let shape = self.shape(&app);
        let look = &shape.look;
        let width = self.frame.get().size.width;
        let blocks = document.blocks.iter().filter(|block| block.id.as_ref().is_some_and(|id| ids.contains(id)));
        div().w_full().flex().flex_col().gap(look.length(token::SPACE_3)).children(blocks.map(|block| self.block(block, &shape, Room::Wide, width, cx))).into_any_element()
    }

    /// The words he selected in a block of the page, and the block's key.
    pub(in crate::job_view) fn selected_words(&self, cx: &gpui::App) -> Option<(String, String)> {
        self.texts.iter().find_map(|(key, state)| {
            let words = state.read(cx).selected_text();
            (!words.trim().is_empty()).then(|| (key.clone(), words.to_string()))
        })
    }

    /// Every selection in the page let go.
    pub(in crate::job_view) fn clear_selections(&mut self, cx: &mut Context<Self>) {
        for state in self.texts.values() {
            state.update(cx, |state, cx| state.clear_selection(cx));
        }
    }
}

/// One of the reader's blocks, drawn by its draft's page.
pub(in crate::job_view) struct BlockSlice {
    page: Entity<BlockPage>,
    ids: Vec<String>,
    _moved: Subscription,
}

impl BlockSlice {
    pub(in crate::job_view) fn new(page: Entity<BlockPage>, ids: Vec<String>, cx: &mut Context<Self>) -> Self {
        let moved = cx.observe(&page, |_, _, cx| cx.notify());
        BlockSlice { page, ids, _moved: moved }
    }
}

impl Render for BlockSlice {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ids = self.ids.clone();
        self.page.update(cx, |page, cx| page.slice(&ids, cx))
    }
}

impl JobView {
    /// A page for a draft, whose links open where they point and whose notes are kept under `name` for his Ask for changes.
    pub(in crate::job_view) fn draft_page(&mut self, job: &str, name: String, place: Place, window: &mut Window, cx: &mut Context<Self>) -> (Entity<BlockPage>, Subscription) {
        let made = cx.new(|cx| BlockPage::new(place, SharedString::from(job.to_string()), name.clone(), 0, window, cx));
        let carrying = cx.subscribe_in(&made, window, move |this, page, event: &BlockEvent, window, cx| match event {
            BlockEvent::Link(address) => cx.open_url(address),
            BlockEvent::Noted { block, quote, text, request, on } => {
                let notes = this.block_pages.draft_notes.entry(name.clone()).or_default();
                notes.push(Note { thread: format!("note-{}", notes.len() + 1), block: block.clone(), quote: quote.clone(), request: *request, said: text.clone(), answer: None, on: on.clone() });
                let world = World { notes: Some(notes.clone()), ..Default::default() };
                page.update(cx, |page, cx| page.set_world(world, cx));
                cx.notify();
            }
            BlockEvent::Edited { text } => this.draft_edited(&name, text, window, cx),
            _ => {}
        });
        (made, carrying)
    }

    /// Each draft in the shown Job's thread, and the one the review sheet holds, drawn whole; one no longer there let go.
    pub(super) fn drafts_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let edits = &self.block_pages.draft_edits;
        // `sent` where the draft is drawn away from his caret: his words as they would go out, with no kept space.
        let rows = |job: &str, items: &[ThreadItem], only: Option<&str>, sent: bool| -> Vec<(String, String, Vec<Block>)> {
            items
                .iter()
                .filter_map(|item| match item {
                    ThreadItem::Row { row: SessionRow::Draft { id, title, text, blocks, settled, change: None, .. } } if only.is_none_or(|only| only == id) => {
                        let fixed = settled.as_ref().filter(|settled| settled.how == DraftHow::Fixed).and_then(|settled| settled.words.as_deref());
                        // His edits, while the draft still asks and is the text they were made on.
                        let edited = edits.get(&draft_key("sheet", job, id)).filter(|held| settled.is_none() && blocks.is_none() && held.was == *text).map(|held| if sent { held.sent() } else { held.now.clone() });
                        Some((id.clone(), title.clone(), drawn_of(text, blocks.as_ref(), fixed.or(edited.as_deref()))))
                    }
                    _ => None,
                })
                .collect()
        };
        let mut wanted: Vec<(String, String, Place, String, Vec<Block>)> = Vec::new();
        if let Some(job) = self.shown.clone() {
            let drafts = self.thread(&job, cx).map(|held| rows(&job, &held.items, None, true)).unwrap_or_default();
            for (row, title, blocks) in drafts {
                wanted.push((draft_key("ask", &job, &row), job.to_string(), Place::Preview, title.clone(), blocks.clone()));
                wanted.push((draft_key("card", &job, &row), job.to_string(), Place::Draft, title, blocks));
            }
        }
        if let Some(item) = self.review_chosen().filter(|item| self.review_open() && item.kind == crate::job_view::review::Kind::Draft) {
            if let Some(row) = item.id.strip_prefix("draft:") {
                let drafts = self.thread(&item.job, cx).map(|held| rows(&item.job, &held.items, Some(row), false)).unwrap_or_default();
                wanted.extend(drafts.into_iter().map(|(row, title, blocks)| (draft_key("sheet", &item.job, &row), item.job.clone(), Place::Noted, title, blocks)));
            }
        }
        let keys: Vec<&String> = wanted.iter().map(|(key, ..)| key).collect();
        self.block_pages.drafts.retain(|key, _| keys.contains(&key));
        for (key, job, place, title, blocks) in wanted {
            let page = match self.block_pages.drafts.get(&key) {
                Some((page, _)) => page.clone(),
                None => {
                    let made = self.draft_page(&job, key.clone(), place, window, cx);
                    let page = made.0.clone();
                    self.block_pages.drafts.insert(key.clone(), made);
                    page
                }
            };
            let notes = (place == Place::Noted).then(|| self.block_pages.draft_notes.get(&key).cloned().unwrap_or_default());
            page.update(cx, |page, cx| {
                page.drafted(&title, blocks, cx);
                page.set_world(World { notes, ..Default::default() }, cx);
            });
        }
    }

    /// The review sheet's draft, whole with his notes beside its words, filling the detail as a page does.
    /// The page is drawn from gpui's cache and the caret over it by a view of its own, so the caret's blink draws the caret
    /// alone. A keystroke draws the page again: it tells the page it changed.
    pub(in crate::job_view) fn draft_sheet_stage(&self, job: &str, item: &str, cx: &App) -> Option<AnyElement> {
        let row = item.strip_prefix("draft:")?;
        let (page, _) = self.block_pages.drafts.get(&draft_key("sheet", job, row))?;
        let held = page.read(cx);
        let drawn = crate::labels::kept(page.clone().cached(StyleRefinement::default().size_full()), held.kept.clone(), held.drawn.clone());
        let caret = held.live_caret();
        Some(div().id(SharedString::from(format!("review-draft:{job}:{row}"))).relative().flex_1().min_w_0().min_h_0().flex().child(drawn).children(caret).into_any_element())
    }

    /// His notes on a draft the sheet showed, as Ask for changes sends them: each on its words, in its block.
    pub(in crate::job_view) fn draft_item_notes(&self, job: &str, item: &str) -> Vec<ItemNote> {
        let Some(row) = item.strip_prefix("draft:") else { return Vec::new() };
        let key = draft_key("sheet", job, row);
        let notes = self.block_pages.draft_notes.get(&key).into_iter().flatten().map(|note| ItemNote { text: note.said.clone(), on: Some(NoteOn { quote: note.quote.clone(), block: note.block.clone() }), request: note.request });
        // Each piece he edited goes as a Request change on its old words, so Ask for changes keeps his edits. A draft sent as
        // text is one markdown block, which the notes on its words name. A change to spaces alone sends nothing.
        let edits = self.block_pages.draft_edits.get(&key).into_iter().flat_map(|held| super::live::markdown::changes("b1", &held.was, &held.sent())).filter(|change| !same_words(&change.old, &change.new)).map(|change| ItemNote {
            text: format!("Change to: {}", change.new),
            on: Some(NoteOn { quote: change.old, block: change.key.split(['/', '#']).next().unwrap_or_default().to_string() }),
            request: true,
        });
        notes.chain(edits).collect()
    }

    /// The card's Send on a draft he made notes on: the notes and his words on the whole go back together, as the sheet sends
    /// them. False where he made no notes on it, so the card sends its words alone.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::job_view) fn draft_sent_back_noted(&mut self, ix: usize, key: &str, item: &str, words: &str, extras: ipc::AnswerExtras, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(job) = self.shown.clone() else { return false };
        let mut notes = self.draft_item_notes(&job, item);
        if notes.is_empty() {
            return false;
        }
        // The card in the thread reads the notes he sent with his words.
        let said = sent_said(words, &notes);
        if !words.is_empty() {
            notes.push(ItemNote { text: words.to_string(), on: None, request: false });
        }
        let answer = ipc::ItemAnswer { session_id: ipc::SessionId::carried(job.to_string()), item: item.to_string(), how: ipc::ItemHow::SendBack, notes, extras };
        let body = ipc::encode(&ipc::AnswerItems { items: vec![answer] }).map_err(|why| format!("{why:?}"));
        self.draft_notes_spent(&job, item);
        self.settle(ix, key.to_string(), super::super::acts::Answer::SentBack(said), "/sessions/items/answer", body, window, cx);
        true
    }

    /// The Markdown of draft item `item` of Job `job`: what Copy copies and the Job is handed on his OK.
    pub(in crate::job_view) fn draft_markdown(&self, job: &str, item: &str, cx: &gpui::App) -> Option<String> {
        let held = self.thread(job, cx)?;
        match crate::job_view::review::draft_row(&held.items, item.strip_prefix("draft:")?) {
            Some(SessionRow::Draft { text, .. }) => Some(text.clone()),
            _ => None,
        }
    }

    /// His notes on a draft, and his edits, went with his Ask for changes: they are let go.
    pub(in crate::job_view) fn draft_notes_spent(&mut self, job: &str, item: &str) {
        if let Some(row) = item.strip_prefix("draft:") {
            self.block_pages.draft_notes.remove(&draft_key("sheet", job, row));
            self.block_pages.draft_edits.remove(&draft_key("sheet", job, row));
        }
    }

    /// Esc while a note box is open on the sheet's draft: the box shuts. False where none was open.
    pub(in crate::job_view) fn draft_note_dropped(&mut self, cx: &mut Context<Self>) -> bool {
        let pages: Vec<Entity<BlockPage>> = self.block_pages.drafts.values().map(|(page, _)| page.clone()).collect();
        pages.into_iter().any(|page| page.update(cx, |page, cx| page.drop_note(cx)))
    }

    /// His words changed on the sheet's draft `name`: the text is held as his edits, and each note on the draft stands on
    /// the words that still hold what it quotes, or is let go where none do.
    fn draft_edited(&mut self, name: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let mut parts = name.split('\u{1f}').skip(1);
        let (Some(job), Some(row)) = (parts.next(), parts.next()) else { return };
        let Some(written) = self.draft_markdown(job, &format!("draft:{row}"), cx) else { return };
        if text == written {
            self.block_pages.draft_edits.remove(name);
        } else {
            self.block_pages.draft_edits.insert(name.to_string(), HeldEdits { was: written, now: text.to_string() });
        }
        let page = self.block_pages.drafts.get(name).map(|(page, _)| page.clone());
        if let (Some(page), Some(notes)) = (page, self.block_pages.draft_notes.get_mut(name)) {
            let page = page.read(cx);
            notes.retain_mut(|note| {
                if note.quote.trim().is_empty() {
                    return true;
                }
                match page.anchor_of(note.on.as_deref(), &note.quote, cx) {
                    Some(on) => {
                        note.on = Some(on);
                        true
                    }
                    None => false,
                }
            });
        }
        self.drafts_sync(window, cx);
        cx.notify();
    }

    /// The text of draft item `item` of Job `job` with his edits, where he made any to the text it holds now.
    pub(in crate::job_view) fn draft_fixed_words(&self, job: &str, item: &str, cx: &gpui::App) -> Option<String> {
        let row = item.strip_prefix("draft:")?;
        let was = self.draft_markdown(job, item, cx)?;
        self.block_pages.draft_edits.get(&draft_key("sheet", job, row)).filter(|held| held.was == was).map(HeldEdits::sent).filter(|now| *now != was)
    }

    /// Approve on the draft's card in the thread: with his edits in place where he made any, as the sheet's Approve sends them.
    pub(in crate::job_view) fn draft_card_approve(&mut self, ix: usize, key: &str, item: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let fixed = self.draft_fixed_words(&job, item, cx);
        let answer = fixed.clone().map_or(crate::job_view::acts::Answer::Approved, crate::job_view::acts::Answer::Fixed);
        let said = ipc::AnswerWaiting { session_id: ipc::SessionId::carried(job.to_string()), item_id: item.to_string(), choice: fixed.is_none().then_some(0), text: None, mode: None, fixed, extras: Default::default() };
        let body = ipc::encode(&said).map_err(|why| format!("{why:?}"));
        self.draft_edits_spent(&job, item);
        self.settle(ix, key.to_string(), answer, "/sessions/waiting/answer", body, window, cx);
    }

    /// His edits to a draft went with his answer, or he answered it as the Job wrote it: they are let go.
    pub(in crate::job_view) fn draft_edits_spent(&mut self, job: &str, item: &str) {
        if let Some(row) = item.strip_prefix("draft:") {
            self.block_pages.draft_edits.remove(&draft_key("sheet", job, row));
        }
    }

    /// The caret is in a draft's words: every key but ⌘↵ is theirs.
    pub(in crate::job_view) fn draft_edit_typing(&self, window: &Window, cx: &gpui::App) -> bool {
        self.block_pages.drafts.values().any(|(page, _)| page.read(cx).live_focused(window, cx))
    }

    /// ⌘↵ while the caret is in a note box on the sheet's draft: the note is kept, as ↵ keeps it. False where none was open.
    pub(in crate::job_view) fn draft_note_kept(&mut self, cx: &mut Context<Self>) -> bool {
        let pages: Vec<Entity<BlockPage>> = self.block_pages.drafts.values().map(|(page, _)| page.clone()).collect();
        pages.into_iter().any(|page| page.update(cx, |page, cx| page.keep_note(cx)))
    }

    /// The caret is in a note box on the sheet's draft: every key is the box's.
    pub(in crate::job_view) fn draft_note_typing(&self, window: &Window, cx: &gpui::App) -> bool {
        self.block_pages.drafts.values().any(|(page, _)| page.read(cx).writing_focused(window, cx))
    }

    /// Draft `row` of Job `job` drawn whole at `at` (`card` or `ask`), where its page is held.
    pub(in crate::job_view) fn draft_drawn(&self, at: &str, job: &str, row: &str) -> Option<AnyElement> {
        self.block_pages.drafts.get(&draft_key(at, job, row)).map(|(page, _)| page.clone().into_any_element())
    }

    /// Whether the Copy of the draft keyed `key` reads Copied.
    pub(in crate::job_view) fn draft_copied(&self, key: &str) -> bool {
        self.block_pages.copied.as_deref() == Some(key)
    }

    /// The draft's Markdown on the clipboard, and its Copy reading Copied for a moment.
    pub(in crate::job_view) fn draft_copy(&mut self, key: &str, markdown: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(markdown.to_string()));
        let held = key.to_string();
        self.block_pages.copied = Some(held.clone());
        self.block_pages._copying = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED_FOR).await;
            let _ = this.update(cx, |this, cx| {
                if this.block_pages.copied.as_deref() == Some(held.as_str()) {
                    this.block_pages.copied = None;
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size, Modifiers, MouseButton, Role};
    use ipc::blocks::BlockBody;

    use crate::job_view::parts_fold::{redraw, rooted_job};

    #[test]
    fn a_draft_draws_his_fixed_words_else_the_jobs_blocks_else_its_markdown_read() {
        let written = DraftBlocks::of(&[Block { id: Some("lead".into()), span: None, row_span: None, surface: None, tone: None, body: BlockBody::Heading { text: "Summary".into(), level: 2 } }]);
        assert_eq!(drawn_of("## Other", Some(&written), None)[0].id.as_deref(), Some("lead"));
        assert_eq!(drawn_of("## Other", None, None)[0].body, BlockBody::Markdown { text: "## Other".into() });
        assert_eq!(drawn_of("## Other", Some(&written), Some("- his"))[0].body, BlockBody::Markdown { text: "- his".into() });
    }

    /// A draft sent as text is one markdown block holding it as sent, so what Copy copies and his Approve hands back is
    /// the text the Job wrote, byte for byte, however it wrote its bullets and tables.
    #[test]
    fn a_draft_sent_as_text_round_trips_byte_for_byte() {
        const SENT: &str = "## Summary\n\n* a star bullet\n*  two spaces after it\n\n|A|B|\n|-|-:|\n|x|1|\n\nA line with a hard break  \nand the next.\n";
        let drawn = drawn_of(SENT, None, None);
        assert_eq!(drawn.len(), 1, "one block: {drawn:?}");
        assert_eq!(ipc::blocks::markdown::markdown_of(&drawn), SENT);
    }

    /// Words in a cell of a table the draft's Markdown holds take a note, as a typed table's do, and the note names the
    /// markdown block and the cell's words.
    #[gpui::test]
    fn a_markdown_blocks_table_cell_takes_a_note(cx: &mut gpui::TestAppContext) {
        const JOB: &str = "draft-job";
        const ITEM: &str = "draft:dra-1";
        let (view, cx) = rooted_job(cx, "blocks-draft", JOB, size(px(2400.), px(1200.)), |_| {});
        view.update_in(cx, |view, window, cx| view.review_all(window, cx));
        redraw(cx);
        redraw(cx);
        let page = view.read_with(cx, |view, _| view.block_pages.drafts.get(&draft_key("sheet", JOB, "dra-1")).map(|(page, _)| page.clone())).expect("the sheet draws the draft");
        // The first cell of its Checks table.
        let (key, cell) = page
            .read_with(cx, |page, _| page.gutter.words.iter().filter(|(key, _)| key.ends_with("#c0.0")).map(|(key, laid)| (key.clone(), laid.get().0)).next())
            .expect("the table's cells take notes");
        assert!(cell.size.width > px(0.), "and were laid out: {cell:?}");
        let words = page.read_with(cx, |page, cx| page.words_of(&key, cx)).expect("the cell's words");
        let (from, to) = (point(cell.left() + px(1.), cell.center().y), point(cell.right() - px(1.), cell.center().y));
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        redraw(cx);
        assert_eq!(page.read_with(cx, |page, _| page.selected.clone()), Some(("b1".to_string(), words.clone())), "the words are on the markdown block");
        let comment = cx
            .update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), Role::Button, "Comment").map(|one| one.bounds.center()))
            .expect("Comment stands over the words");
        cx.simulate_click(comment, Modifiers::none());
        redraw(cx);
        cx.simulate_input("Say what it waits on");
        cx.simulate_keystrokes("enter");
        redraw(cx);
        let notes = view.read_with(cx, |view, _| view.draft_item_notes(JOB, ITEM));
        let on: Vec<(String, String, String)> = notes.into_iter().map(|note| (note.text, note.on.as_ref().map(|on| on.block.clone()).unwrap_or_default(), note.on.map(|on| on.quote).unwrap_or_default())).collect();
        assert_eq!(on, [("Say what it waits on".to_string(), "b1".to_string(), words.trim().to_string())], "Ask for changes sends it on the block and the cell's words");
        let placed = page.read_with(cx, |page, _| page.placed.values().map(|(on, _)| on.clone()).collect::<Vec<_>>());
        assert_eq!(placed, [key], "the note stands on the cell");
    }

    /// The sheet's draft, with the words of the first cell of its Checks table selected by a drag across them.
    fn cell_selected(cx: &mut gpui::TestAppContext) -> (gpui::Entity<JobView>, Entity<BlockPage>, String, &mut gpui::VisualTestContext) {
        let (view, cx) = rooted_job(cx, "blocks-draft", "draft-job", size(px(2400.), px(1200.)), |_| {});
        view.update_in(cx, |view, window, cx| view.review_all(window, cx));
        redraw(cx);
        redraw(cx);
        let page = view.read_with(cx, |view, _| view.block_pages.drafts.get(&draft_key("sheet", "draft-job", "dra-1")).map(|(page, _)| page.clone())).expect("the sheet draws the draft");
        let words = select_cell(&page, cx);
        (view, page, words, cx)
    }

    fn select_cell(page: &Entity<BlockPage>, cx: &mut gpui::VisualTestContext) -> String {
        let (key, cell) = page
            .read_with(cx, |page, _| page.gutter.words.iter().filter(|(key, _)| key.ends_with("#c0.0")).map(|(key, laid)| (key.clone(), laid.get().0)).next())
            .expect("the table's cells take words");
        let words = page.read_with(cx, |page, cx| page.words_of(&key, cx)).expect("the cell's words");
        let (from, to) = (point(cell.left() + px(1.), cell.center().y), point(cell.right() - px(1.), cell.center().y));
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        redraw(cx);
        words
    }

    /// A press on a button of the bar over the words he selected, not the sheet's own.
    fn press_on_bar(cx: &mut gpui::VisualTestContext, name: &str) {
        let at = cx
            .update(|window, cx| {
                let drawn = cx.global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).to_vec();
                let bar = drawn.iter().find(|one| one.role == Role::Toolbar && one.name == "Selected words")?.bounds;
                drawn.iter().find(|one| one.role == Role::Button && one.name == name && bar.contains(&one.bounds.center())).map(|one| one.bounds.center())
            })
            .unwrap_or_else(|| panic!("{name} stands on the bar over the words"));
        cx.simulate_click(at, Modifiers::none());
        redraw(cx);
    }

    /// A press at the end of the first cell's words: the caret goes there, in the draft's words.
    fn caret_in_cell(page: &Entity<BlockPage>, cx: &mut gpui::VisualTestContext) {
        let cell = page.read_with(cx, |page, _| page.gutter.words.iter().find(|(key, _)| key.ends_with("#c0.0")).map(|(_, laid)| laid.get().0)).expect("the cell was laid out");
        cx.simulate_click(point(cell.right() - px(1.), cell.center().y), Modifiers::none());
        redraw(cx);
    }

    /// A press in a cell's words puts the caret there with no Edit, and typing changes that cell of the draft's text and
    /// no other byte. A note on the cell whose words still hold what it quotes stays, and the edit waits as a note for
    /// Ask for changes.
    #[gpui::test]
    fn typing_in_a_cell_changes_that_cell_of_the_draft_and_keeps_its_note(cx: &mut gpui::TestAppContext) {
        const ITEM: &str = "draft:dra-1";
        let (view, page, words, cx) = cell_selected(cx);
        press_on_bar(cx, "Comment");
        cx.simulate_input("Say what it waits on");
        cx.simulate_keystrokes("enter");
        redraw(cx);
        caret_in_cell(&page, cx);
        assert!(cx.update(|window, cx| view.read(cx).draft_edit_typing(window, cx)), "the caret is in the draft's words");
        cx.simulate_input(" tests");
        redraw(cx);
        let typed = format!("{words} tests");
        let was = view.read_with(cx, |view, cx| view.draft_markdown("draft-job", ITEM, cx)).expect("the Job's text");
        let now = view.read_with(cx, |view, cx| view.draft_fixed_words("draft-job", ITEM, cx)).expect("the edit is held");
        assert_eq!(now, was.replacen(&format!("| {words} |"), &format!("| {typed} |"), 1), "that cell changed and nothing else");
        let drawn = page.read_with(cx, |page, cx| page.gutter.words.keys().filter(|key| key.ends_with("#c0.0")).filter_map(|key| page.words_of(key, cx)).collect::<Vec<_>>());
        assert_eq!(drawn, [typed.clone()], "the sheet draws the cell's new words");
        let notes = view.read_with(cx, |view, _| view.draft_item_notes("draft-job", ITEM));
        let said: Vec<(String, String, String, bool)> = notes.into_iter().map(|note| (note.text, note.on.as_ref().map(|on| on.quote.clone()).unwrap_or_default(), note.on.map(|on| on.block).unwrap_or_default(), note.request)).collect();
        assert_eq!(
            said,
            [("Say what it waits on".to_string(), words.trim().to_string(), "b1".to_string(), false), (format!("Change to: {typed}"), words.clone(), "b1".to_string(), true)],
            "the note on the cell stays, its words still in it, and the edit goes as a Request change on the cell's old words"
        );
    }

    /// A space he typed where a list item's words start never reaches him as an escape: a change to spaces alone sends no
    /// note and no edited text, and a change to the words sends them bare, in the note, on Copy and with Approve.
    #[gpui::test]
    fn a_kept_space_is_never_sent_and_alone_is_no_change(cx: &mut gpui::TestAppContext) {
        const JOB: &str = "draft-job";
        const ITEM: &str = "draft:dra-1";
        let (view, cx) = rooted_job(cx, "blocks-draft", JOB, size(px(2400.), px(1200.)), |_| {});
        redraw(cx);
        let was = view.read_with(cx, |view, cx| view.draft_markdown(JOB, ITEM, cx)).expect("the Job's text");
        let item = was.lines().find_map(|line| line.strip_prefix("- ")).expect("a list item").to_string();
        let held = |now: String| HeldEdits { was: was.clone(), now };
        let spaced = held(was.replacen(&format!("- {item}"), &format!("- &#32;{item}"), 1));
        view.update(cx, |view, _| view.block_pages.draft_edits.insert(draft_key("sheet", JOB, "dra-1"), spaced));
        assert!(view.read_with(cx, |view, _| view.draft_item_notes(JOB, ITEM)).is_empty(), "a space alone is no change");
        assert_eq!(view.read_with(cx, |view, cx| view.draft_fixed_words(JOB, ITEM, cx)), None, "and Approve sends the Job's text");
        let worded = held(was.replacen(&format!("- {item}"), "- &#32;A cell keeps to one line", 1));
        view.update(cx, |view, _| view.block_pages.draft_edits.insert(draft_key("sheet", JOB, "dra-1"), worded));
        let notes = view.read_with(cx, |view, _| view.draft_item_notes(JOB, ITEM));
        assert!(notes.iter().any(|note| note.text.contains("A cell keeps to one line")), "the edit goes: {notes:?}");
        assert!(notes.iter().all(|note| !note.text.contains("&#32;")), "with no escape: {notes:?}");
        let fixed = view.read_with(cx, |view, cx| view.draft_fixed_words(JOB, ITEM, cx)).expect("the edit is held");
        assert!(fixed.contains("- A cell keeps to one line") && !fixed.contains("&#32;"), "Approve and Copy take it bare: {fixed}");
    }

    /// Ask for changes with an edit held sends the edit as a Request change note, and the draft's card in the thread reads
    /// it; the edit is spent.
    #[gpui::test]
    fn ask_for_changes_sends_a_held_edit_as_a_note(cx: &mut gpui::TestAppContext) {
        const ITEM: &str = "draft:dra-1";
        let (view, page, words, cx) = cell_selected(cx);
        caret_in_cell(&page, cx);
        cx.simulate_input(" tests");
        redraw(cx);
        let typed = format!("{words} tests");
        view.update_in(cx, |view, window, cx| view.review_open_changes(window, cx));
        redraw(cx);
        // ⌘↵ in the box sends, with no words of his own: the edit is the note.
        cx.simulate_keystrokes("cmd-enter");
        redraw(cx);
        let sent = view.read_with(cx, |view, _| {
            view.pages.get("draft-job").map(|page| page.cards.answers.values().any(|answer| matches!(answer, crate::job_view::acts::Answer::SentBack(said) if said.contains(&format!("\u{201c}{words}\u{201d} Change to: {typed}")))))
        });
        assert_eq!(sent, Some(true), "the draft's card reads the edit it sent as a note");
        assert!(view.read_with(cx, |view, _| view.draft_item_notes("draft-job", ITEM)).is_empty(), "the edit went with it");
        assert_eq!(view.read_with(cx, |view, cx| view.draft_fixed_words("draft-job", ITEM, cx)), None);
    }

    /// A draft sent back from the sheet takes its waiting row off Needs you at once, and the row stays gone while Fleet still
    /// lists it: it came back as a row of its own.
    #[gpui::test]
    fn a_draft_sent_back_from_the_sheet_leaves_no_row(cx: &mut gpui::TestAppContext) {
        const ITEM: &str = "draft:dra-1";
        let (view, page, _words, cx) = cell_selected(cx);
        caret_in_cell(&page, cx);
        cx.simulate_input(" tests");
        redraw(cx);
        view.update_in(cx, |view, window, cx| view.review_open_changes(window, cx));
        redraw(cx);
        cx.simulate_keystrokes("cmd-enter");
        redraw(cx);
        assert!(view.read_with(cx, |view, _| view.pages.get("draft-job").is_some_and(|page| page.dock.hidden.contains(ITEM))), "the row is put away");
        assert!(!view.read_with(cx, |view, cx| view.ask_queue("draft-job", cx).iter().any(|one| one.item.id == ITEM)), "and no ask stands for it");
    }

    /// Approve on the draft's card in the thread sends the words he edited on the sheet, as the sheet's Approve does, and the
    /// edit is spent.
    #[gpui::test]
    fn the_cards_approve_sends_his_edited_words(cx: &mut gpui::TestAppContext) {
        const ITEM: &str = "draft:dra-1";
        let (view, page, _words, cx) = cell_selected(cx);
        caret_in_cell(&page, cx);
        cx.simulate_input(" tests");
        redraw(cx);
        let fixed = view.read_with(cx, |view, cx| view.draft_fixed_words("draft-job", ITEM, cx)).expect("his edit is held");
        view.update_in(cx, |view, window, cx| view.draft_card_approve(crate::job_view::acts::SHEET, ITEM, ITEM, window, cx));
        redraw(cx);
        let answered = view.read_with(cx, |view, _| view.pages.get("draft-job").and_then(|page| page.cards.answers.get(ITEM).cloned()));
        assert!(matches!(&answered, Some(crate::job_view::acts::Answer::Fixed(said)) if *said == fixed), "the card is approved with his words: {answered:?}");
        assert_eq!(view.read_with(cx, |view, cx| view.draft_fixed_words("draft-job", ITEM, cx)), None, "the edit went with it");
        assert!(view.read_with(cx, |view, _| view.pages.get("draft-job").is_some_and(|page| page.dock.hidden.contains(ITEM))), "and the row is put away");
    }

    /// ⌘↵ in a note box on the draft keeps the note, as ↵ does, and never approves the draft (it fell through to Approve).
    #[gpui::test]
    fn cmd_enter_in_a_note_box_keeps_the_note_and_does_not_approve(cx: &mut gpui::TestAppContext) {
        const ITEM: &str = "draft:dra-1";
        let (view, _page, _words, cx) = cell_selected(cx);
        press_on_bar(cx, "Comment");
        cx.simulate_input("Say what it waits on");
        cx.simulate_keystrokes("cmd-enter");
        redraw(cx);
        let notes = view.read_with(cx, |view, _| view.draft_item_notes("draft-job", ITEM));
        assert_eq!(notes.iter().map(|note| note.text.as_str()).collect::<Vec<_>>(), ["Say what it waits on"], "the note is kept");
        assert!(view.read_with(cx, |view, cx| view.job_asks("draft-job", None, cx).iter().any(|one| one.id == ITEM)), "and the draft still asks");
        assert!(view.read_with(cx, |view, _| view.review_open()), "with the sheet still on it");
    }

    /// Esc lets go of the keys with the edit kept and the sheet up, and ⌘Z in the words takes the edit back.
    #[gpui::test]
    fn esc_keeps_an_edit_and_undo_takes_it_back(cx: &mut gpui::TestAppContext) {
        const ITEM: &str = "draft:dra-1";
        let (view, page, words, cx) = cell_selected(cx);
        caret_in_cell(&page, cx);
        cx.simulate_input(" kept");
        cx.simulate_keystrokes("escape");
        redraw(cx);
        assert!(!cx.update(|window, cx| view.read(cx).draft_edit_typing(window, cx)), "Esc let go of the keys");
        assert!(view.read_with(cx, |view, _| view.review_open()), "and the sheet stays");
        assert!(view.read_with(cx, |view, cx| view.draft_fixed_words("draft-job", ITEM, cx)).is_some_and(|now| now.contains(&format!("| {words} kept |"))), "the edit is held");
        caret_in_cell(&page, cx);
        cx.simulate_keystrokes("cmd-z");
        redraw(cx);
        assert_eq!(view.read_with(cx, |view, cx| view.draft_fixed_words("draft-job", ITEM, cx)), None, "⌘Z took it back");
    }

    /// Letters typed faster than a frame are told to the sheet after the last of them: none puts the words back, and
    /// ⌘Z still takes the word.
    #[gpui::test]
    fn letters_typed_within_one_frame_stay_and_undo_as_one_word(cx: &mut gpui::TestAppContext) {
        const ITEM: &str = "draft:dra-1";
        let (view, page, words, cx) = cell_selected(cx);
        caret_in_cell(&page, cx);
        cx.update(|window, cx| {
            for one in " fast".chars() {
                let key = if one == ' ' { "space".to_string() } else { one.to_string() };
                window.dispatch_keystroke(gpui::Keystroke { modifiers: Modifiers::default(), key, key_char: Some(one.to_string()) }, cx);
            }
        });
        redraw(cx);
        assert!(view.read_with(cx, |view, cx| view.draft_fixed_words("draft-job", ITEM, cx)).is_some_and(|now| now.contains(&format!("| {words} fast |"))), "every letter stays");
        cx.simulate_keystrokes("cmd-z");
        redraw(cx);
        assert_eq!(view.read_with(cx, |view, cx| view.draft_fixed_words("draft-job", ITEM, cx)), None, "⌘Z took the word back");
    }

    /// A letter typed in one block reads that block alone again: the page holds what reading the whole draft would.
    #[gpui::test]
    fn a_letter_typed_in_a_cell_reads_its_table_alone_as_the_whole_draft_would(cx: &mut gpui::TestAppContext) {
        let (_view, page, words, cx) = cell_selected(cx);
        caret_in_cell(&page, cx);
        cx.simulate_input("x");
        redraw(cx);
        page.read_with(cx, |page, _| {
            let document = page.document().expect("the draft");
            assert!(matches!(&document.blocks[0].body, BlockBody::Markdown { text } if text.contains(&format!("| {words}x |"))), "the draft holds the letter");
            assert_eq!(page.marked, crate::job_view::blocks::marked_of(document), "the table read alone is the table read whole");
            assert_eq!(page.plain, page.notable().into_iter().collect::<std::collections::HashMap<_, _>>(), "and its plain words with it");
        });
    }

    #[test]
    fn a_reader_block_names_its_blocks_under_its_own_id_and_keeps_what_the_job_wrote_where_the_types_agree() {
        let read = typed_of("b3", "> **Heads up** words\n\nAfter.");
        assert_eq!(read.iter().filter_map(|one| one.id.clone()).collect::<Vec<_>>(), ["b3-1", "b3-2"]);
        let toned = |body: BlockBody| Block { id: Some("x".into()), span: None, row_span: None, surface: None, tone: Some(ipc::blocks::Tone::Caution), body };
        let written = vec![toned(BlockBody::Callout { text: "words".into(), title: Some("Heads up".into()) }), toned(BlockBody::Prose { text: "After.".into(), size: Default::default() })];
        let kept = as_written(read.clone(), Some(written.clone()));
        assert_eq!((kept[0].id.as_deref(), kept[0].tone), (Some("b3-1"), Some(ipc::blocks::Tone::Caution)), "the reader's id, the Job's tone");
        assert_eq!(as_written(read.clone(), Some(written[..1].to_vec())), read, "a count that differs keeps the blocks as read");
    }
}
