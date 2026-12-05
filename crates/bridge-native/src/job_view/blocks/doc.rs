//! A doc he writes in a Job's thread: a card drawn as a draft's is, whose words are a [`super::live::LiveText`] he types
//! in from the first key (`draft_edit.rs`). His words are kept in the box drafts under `doc␟<job>` until he shares, so they
//! outlive closing the Job and a restart. Share sends the doc's Markdown to the Job's agent as his message, by the route
//! the message box sends by; he can edit on and Share again.

use gpui::{div, prelude::*, AnyElement, ClickEvent, Context, Entity, FontWeight, Role, SharedString, Window};

use super::{BlockEvent, BlockPage, Place};
use crate::job_view::band_card::{dot_chip, foot_box, frame as band_frame, glyph_tile};
use crate::job_view::rows::tip;
use crate::job_view::sketch_card::{act, mixed, Kind};
use crate::job_view::JobView;
use crate::labels::labelled;
use crate::look::{token, Look, Token};

/// Where a Job's doc is kept among the box drafts.
fn doc_key(job: &str) -> String {
    format!("doc\u{1f}{job}")
}

/// The doc as it goes to the Job: no kept space where words start, and the blank line a list ends with.
fn doc_sent(text: &str) -> String {
    crate::job_view::format::sent_text(super::live::inline::bare_spaces(text).trim())
}

/// The doc's title: its first line, without a heading's marks.
fn title_of(text: &str) -> String {
    let words = super::live::inline::bare_spaces(text);
    words.lines().map(str::trim).find(|line| !line.is_empty()).map(|line| line.trim_start_matches('#').trim().to_string()).unwrap_or_default()
}

impl BlockPage {
    /// The caret at the end of the words, or in the paragraph held open where there are none.
    fn live_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.live.as_ref().map(|live| live.editor.clone()) else { return };
        editor.update(cx, |editor, cx| {
            if let Some((id, at)) = editor.pieces().last().map(|piece| (piece.id.clone(), piece.line.text.len())) {
                editor.set_caret(&id, at, window, cx);
            }
        });
    }
}

impl JobView {
    /// Whether Job `job` has a doc in its thread.
    pub(in crate::job_view) fn doc_open(&self, job: &str) -> bool {
        self.block_pages.docs.contains_key(job)
    }

    /// New doc, beside Draw sketch in the box's bar: what it makes goes to the Job as a message, so it is drawn wherever one goes.
    pub(in crate::job_view) fn new_doc_button(&self, look: &Look, cx: &Context<Self>) -> AnyElement {
        let off = self.off_shown_to(crate::job_view::composer::MESSAGE, cx);
        labelled(
            crate::job_view::head::act_button(look, "new-doc", "notebook-pen", "new_doc", off.clone().unwrap_or_else(|| "Start a doc. Share sends it to the Job".into()), false, off.is_some())
                .when(off.is_none(), |button| button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.doc_new(window, cx)))),
            Role::Button,
            "New doc",
        )
        .into_any_element()
    }

    /// New doc: the shown Job's doc, made blank where it has none, with the caret in its words.
    pub(in crate::job_view) fn doc_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let page = self.doc_page(&job, window, cx);
        page.update(cx, |page, cx| page.live_focus(window, cx));
        self.sync(&job, cx);
        cx.notify();
    }

    /// The shown Job's doc, where it kept words he has typed and its card is not drawn yet.
    pub(super) fn doc_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        if self.doc_open(&job) || self.draft_words(&doc_key(&job)).trim().is_empty() {
            return;
        }
        self.doc_page(&job, window, cx);
        self.sync(&job, cx);
    }

    /// Job `job`'s doc page, made the first time from the words kept for it. Each edit is kept as he types.
    fn doc_page(&mut self, job: &SharedString, window: &mut Window, cx: &mut Context<Self>) -> Entity<BlockPage> {
        if let Some((page, _)) = self.block_pages.docs.get(job.as_str()) {
            return page.clone();
        }
        let key = doc_key(job);
        let kept = self.draft_words(&key);
        let made = cx.new(|cx| BlockPage::new(Place::Doc, job.clone(), key.clone(), 0, window, cx));
        made.update(cx, |page, cx| page.drafted("Doc", super::draft::as_markdown(&kept), cx));
        let edits = cx.subscribe_in(&made, window, move |this, _, event: &BlockEvent, _, cx| match event {
            BlockEvent::Edited { text } => {
                this.keep_words(&key, text, cx);
                cx.notify();
            }
            BlockEvent::Link(address) => cx.open_url(address),
            _ => {}
        });
        self.block_pages.docs.insert(job.to_string(), (made.clone(), edits));
        made
    }

    /// The doc's words as the editor holds them now.
    fn doc_text(&self, job: &str, cx: &gpui::App) -> String {
        let live = self.block_pages.docs.get(job).and_then(|(page, _)| page.read(cx).live.as_ref().map(|live| live.editor.read(cx).source().to_string()));
        live.unwrap_or_else(|| self.draft_words(&doc_key(job)))
    }

    /// Share: the doc's Markdown to the Job's agent as his message, as the box sends one.
    fn doc_share(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let text = self.doc_text(&job, cx);
        let words = super::live::inline::bare_spaces(&text);
        if words.trim().is_empty() {
            return;
        }
        self.block_pages.doc_shared.insert(job.to_string(), doc_sent(&text));
        self.send_line(words, window, cx);
        cx.notify();
    }

    /// Where a later Keep as a note will go: the doc written to the project's pages by `POST /projects/:project/pages/:page`.
    /// Nothing calls it yet.
    #[allow(dead_code)]
    fn doc_keep_as_note(&mut self, job: &str, cx: &mut Context<Self>) -> Option<String> {
        let text = self.doc_text(job, cx);
        (!text.trim().is_empty()).then(|| doc_sent(&text))
    }

    /// The doc's state: Shared where the Job has these words, Edited where it has an older version, none before he shares.
    fn doc_stand(&self, job: &str, text: &str, cx: &gpui::App) -> Option<(Token, &'static str, &'static str)> {
        let sent = doc_sent(text);
        let shared = !sent.is_empty()
            && (self.block_pages.doc_shared.get(job) == Some(&sent)
                || self.thread(job, cx).is_some_and(|held| crate::job_view::echoed(&held.items, &sent) > 0)
                || self.pages.get(job).is_some_and(|page| page.pending.iter().any(|one| one.text == sent && !one.failed)));
        match (shared, self.block_pages.doc_shared.contains_key(job)) {
            (true, _) => Some((token::STATUS_COMPLETED_SUCCESS, "Shared", "The Job has this version")),
            (false, true) => Some((token::STATUS_AWAITING_REVIEW, "Edited", "Changed since you shared it")),
            (false, false) => None,
        }
    }

    /// The doc's card at the thread's foot: its title over its words, which he edits in place, and Share.
    pub(in crate::job_view) fn doc_card(&self, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let job = self.shown.clone()?;
        let (page, _) = self.block_pages.docs.get(job.as_str())?;
        let text = self.doc_text(&job, cx);
        let title = title_of(&text);
        let stand = self.doc_stand(&job, &text, cx);
        let ink = stand.map_or(token::YOU, |(ink, ..)| ink);
        let head = div()
            .flex()
            .items_center()
            .min_w_0()
            .gap(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_4))
            .py(look.length(token::SPACE_3))
            .rounded_t(look.length(token::RADIUS_LG) * 1.5 - look.length(token::BORDER_WIDTH))
            .bg(mixed(look, ink, 0.18))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(ink).opacity(0.4))
            .child(glyph_tile(look, "notebook-pen", ink))
            .child(
                div()
                    .id("doc-title")
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(look.length(token::TEXT_BASE))
                    .line_height(look.length(token::LEADING_BASE))
                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                    .text_color(look.color(if title.is_empty() { token::FG_MUTED } else { token::FG_DEFAULT }))
                    .child(SharedString::from(if title.is_empty() { "Doc".to_string() } else { title.clone() })),
            )
            .children(stand.map(|(ink, word, said)| dot_chip(look, "doc-state".into(), ink, word, said.into(), word)));
        // The page is drawn whole, never cut: he writes in it. The caret is a view of its own over it.
        let held = page.read(cx);
        let words = div().id("doc-words").relative().min_w_0().px(look.length(token::SPACE_4)).py(look.length(token::SPACE_3)).child(page.clone()).children(held.live_caret());
        let off = self.off_to(&job, crate::job_view::composer::MESSAGE, cx);
        let current = matches!(stand, Some((_, "Shared", _)));
        let can = off.is_none() && !text.trim().is_empty() && !current;
        let said: SharedString = match (&off, current) {
            (Some(why), _) => why.clone(),
            (None, true) => "The Job has this version".into(),
            (None, false) => "Send the doc to the Job as your message".into(),
        };
        let share = labelled(
            act(look, "doc-share".into(), "Share", Kind::Primary, "", can).tooltip(tip(said)).when(can, |button| {
                button.on_click(cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.doc_share(window, cx);
                }))
            }),
            Role::Button,
            "Share",
        );
        let foot = foot_box(look).child(div().flex().items_center().justify_end().gap(look.length(token::SPACE_2)).child(share));
        let card = band_frame(look, self.band_narrow(look)).id("doc-card").child(head).child(words).child(foot);
        let name = if title.is_empty() { "Doc".to_string() } else { format!("Doc: {title}") };
        Some(labelled(card, Role::Article, name).into_any_element())
    }
}
