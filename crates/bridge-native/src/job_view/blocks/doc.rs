//! His doc in a Job: Markdown he types in a tab of the Job (`RowKind::Doc`), a [`super::live::LiveText`] he edits in place
//! and notes on its words as the review sheet's draft takes them (`draft_notes.rs`). Fleet keeps it as the Job's
//! [`ipc::JOB_DOC`] artifact, so the Artifacts tab lists it, its Story tells it, and it outlives a restart: each edit is
//! saved by `POST /sessions/doc` a moment after he stops typing. Share puts one line in the thread and hands the agent the
//! doc whole, with his notes on it.

use std::time::Duration;

use gpui::{div, prelude::*, AnyElement, ClickEvent, Context, Entity, FontWeight, Role, SharedString, StyleRefinement, Subscription, Task, Window};
use ipc::{ArtifactBy, ArtifactForm, ArtifactPart, ArtifactRevision, ArtifactState, ItemNote, JobArtifact, NoteOn, PartContent, PartState, SaveJobDoc, SentDoc, JOB_DOC};

use super::{BlockEvent, BlockPage, Note, Place, World};
use crate::job_view::band_card::{dot_chip, glyph_tile};
use crate::job_view::rows::tip;
use crate::job_view::sketch_card::{act, Kind};
use crate::job_view::JobView;
use crate::labels::labelled;
use crate::look::{token, Look, Token};

/// The line his Share puts in the thread, before the doc's title.
const SHARED: &str = "Shared the doc: ";
/// How long after his last key his words go to Fleet.
const SAVE_AFTER: Duration = Duration::from_millis(400);
/// The title a doc he has typed nothing in reads, as Fleet names it.
const BLANK: &str = "Doc";

/// His doc while its tab is open: the page he types in, his notes on its words until Share sends them, and where its
/// save to Fleet stands.
pub(in crate::job_view) struct OpenDoc {
    page: Entity<BlockPage>,
    _edits: Subscription,
    notes: Vec<Note>,
    /// The words Fleet last kept.
    saved: String,
    /// The words he last shared from this tab.
    shared: Option<String>,
    /// Why Fleet did not keep his last words.
    failed: Option<String>,
    _saving: Option<Task<()>>,
}

impl OpenDoc {
    /// His words as the editor holds them now.
    fn text(&self, cx: &gpui::App) -> String {
        self.page.read(cx).live.as_ref().map(|live| live.editor.read(cx).source().to_string()).unwrap_or_else(|| self.saved.clone())
    }
}

/// The doc's title where `text` is the thread's line of his Share.
pub(in crate::job_view) fn shared_title(text: &str) -> Option<&str> {
    text.strip_prefix(SHARED).filter(|title| !title.contains('\n'))
}

/// The doc as it goes to Fleet: no kept space where words start, and the blank line a list ends with.
fn doc_sent(text: &str) -> String {
    crate::job_view::format::sent_text(super::live::inline::bare_spaces(text).trim())
}

/// The doc's title: its first line, without a heading's marks.
fn title_of(text: &str) -> String {
    let words = super::live::inline::bare_spaces(text);
    words.lines().map(str::trim).find(|line| !line.is_empty()).map(|line| line.trim_start_matches('#').trim().to_string()).unwrap_or_default()
}

/// The words Fleet keeps for the doc, empty where it keeps none.
fn words_of(doc: &JobArtifact) -> String {
    doc.parts.iter().find_map(|part| match &part.content {
        PartContent::Words { text } => Some(text.clone()),
        _ => None,
    })
    .unwrap_or_default()
}

/// The doc as the mock Fleet keeps it: `was` with these words, and a revision more where he shared it.
fn mock_doc(was: Option<&JobArtifact>, title: &str, markdown: &str, shared: bool) -> JobArtifact {
    let now = ipc::Instant::carried(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
    let revision = |number: u32| ArtifactRevision { number, at: now.clone(), by: ArtifactBy::Owner, form: ArtifactForm::Doc };
    let mut revisions = was.map(|one| one.revisions.clone()).unwrap_or_else(|| vec![revision(1)]);
    if shared {
        revisions.push(revision(revisions.len() as u32 + 1));
    }
    let added = was.and_then(|one| one.parts.first()).map(|part| part.added.clone()).unwrap_or_else(|| now.clone());
    let number = revisions.len() as u32;
    let part = ArtifactPart { id: JOB_DOC.into(), content: PartContent::Words { text: markdown.into() }, asks: false, state: PartState::Open, revision: number, drawn: number.to_string(), added, answer: None, question: None };
    JobArtifact {
        id: JOB_DOC.into(),
        title: if title.trim().is_empty() { BLANK.into() } else { title.trim().into() },
        form: ArtifactForm::Doc,
        revisions,
        state: ArtifactState::Reading,
        words: None,
        item: None,
        in_plan: None,
        archived: None,
        for_line: None,
        presses: Vec::new(),
        votes: Vec::new(),
        seen: None,
        parts: vec![part],
    }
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
    /// New doc, beside Draw sketch in the box's bar.
    pub(in crate::job_view) fn new_doc_button(&self, look: &Look, cx: &Context<Self>) -> AnyElement {
        let off = self.off_shown_to(crate::job_view::composer::MESSAGE, cx);
        labelled(
            crate::job_view::head::act_button(look, "new-doc", "notebook-pen", "new_doc", off.clone().unwrap_or_else(|| "Open your doc for this Job in a tab".into()), false, off.is_some())
                .when(off.is_none(), |button| button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_doc_tab(window, cx)))),
            Role::Button,
            "New doc",
        )
        .into_any_element()
    }

    /// New doc, the thread's line of a Share, the doc's row in Artifacts and in Story: the shown Job's doc in its tab, with
    /// the caret in its words. A Job with no doc gets a blank one, which Fleet keeps at once.
    pub(in crate::job_view) fn open_doc_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        // Until Fleet lists the Job's artifacts it is not known whether he has a doc, and a blank one would be saved over it.
        if self.fleet.is_some() && self.artifacts_read(&job).is_none() {
            return;
        }
        let kept = self.artifact_of(&job, JOB_DOC).cloned();
        let page = match self.block_pages.docs.get(job.as_ref()) {
            Some(open) => open.page.clone(),
            None => self.doc_page(&job, kept.as_ref().map(words_of).unwrap_or_default(), kept.as_ref().map_or(BLANK, |one| one.title.as_str()).to_string(), window, cx),
        };
        if kept.is_none() {
            self.doc_save(&job, false, window, cx);
        }
        let title = kept.map_or_else(|| BLANK.to_string(), |one| one.title);
        self.doc_tab_front(&job, title, window, cx);
        // The tab takes the keys as it comes to the front; the caret goes in his words after.
        cx.defer_in(window, move |_, window, cx| page.update(cx, |page, cx| page.live_focus(window, cx)));
        cx.notify();
    }

    /// Job `job`'s doc page, made from the words Fleet keeps. Each edit moves his notes with their words and is saved.
    fn doc_page(&mut self, job: &SharedString, words: String, title: String, window: &mut Window, cx: &mut Context<Self>) -> Entity<BlockPage> {
        let made = cx.new(|cx| BlockPage::new(Place::Doc, job.clone(), format!("doc\u{1f}{job}"), 0, window, cx));
        made.update(cx, |page, cx| {
            page.drafted(&title, super::draft::as_markdown(&words), cx);
            page.set_world(World { notes: Some(Vec::new()), ..Default::default() }, cx);
        });
        let named = job.clone();
        let edits = cx.subscribe_in(&made, window, move |this, page, event: &BlockEvent, window, cx| match event {
            BlockEvent::Edited { .. } => this.doc_edited(&named, window, cx),
            BlockEvent::Noted { block, quote, text, request, on } => {
                let Some(open) = this.block_pages.docs.get_mut(named.as_ref()) else { return };
                let thread = format!("note-{}", open.notes.len() + 1);
                open.notes.push(Note { thread, block: block.clone(), quote: quote.clone(), request: *request, said: text.clone(), answer: None, on: on.clone() });
                let world = World { notes: Some(open.notes.clone()), ..Default::default() };
                page.update(cx, |page, cx| page.set_world(world, cx));
                cx.notify();
            }
            BlockEvent::Link(address) => cx.open_url(address),
            _ => {}
        });
        let open = OpenDoc { page: made.clone(), _edits: edits, notes: Vec::new(), saved: words, shared: None, failed: None, _saving: None };
        self.block_pages.docs.insert(job.to_string(), open);
        made
    }

    /// His words changed: each note stands on the words that still hold what it quotes, or goes where none do, and the
    /// words go to Fleet once he stops typing.
    fn doc_edited(&mut self, job: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.block_pages.docs.get_mut(job.as_ref()) else { return };
        let before = open.notes.len();
        let page = open.page.clone();
        {
            let read = page.read(cx);
            open.notes.retain_mut(|note| match read.anchor_of(note.on.as_deref(), &note.quote, cx) {
                Some(on) => {
                    note.on = Some(on);
                    true
                }
                None => false,
            });
        }
        if open.notes.len() != before {
            let world = World { notes: Some(open.notes.clone()), ..Default::default() };
            page.update(cx, |page, cx| page.set_world(world, cx));
        }
        let named = job.clone();
        open._saving = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(SAVE_AFTER).await;
            let _ = this.update_in(cx, |this, window, cx| this.doc_save(&named, false, window, cx));
        }));
        cx.notify();
    }

    /// His words to Fleet, which keeps them as the doc and answers with it. `shared` where his Share sent them, which the
    /// message route keeps; only the mock Fleet, which keeps nothing, is told here.
    fn doc_save(&mut self, job: &SharedString, shared: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.block_pages.docs.get(job.as_ref()).map(|open| open.text(cx)) else { return };
        let (markdown, title) = (doc_sent(&text), title_of(&text));
        if self.fleet.is_none() {
            let kept = mock_doc(self.artifact_of(job, JOB_DOC), &title, &markdown, shared);
            self.doc_landed(job, &markdown, kept, cx);
            return;
        }
        if shared {
            return;
        }
        let body = ipc::encode(&SaveJobDoc { session_id: ipc::SessionId::carried(job.to_string()), title, markdown: markdown.clone() });
        let named = job.clone();
        let done: crate::job_view::wire::Done = Box::new(move |this, answer, _, cx| {
            match answer.map(|bytes| ipc::decode::<JobArtifact>("his doc", &bytes)) {
                Ok(Ok(kept)) => this.doc_landed(&named, &markdown, kept, cx),
                Ok(Err(why)) => this.doc_failed(&named, format!("{why:?}"), cx),
                Err(why) => this.doc_failed(&named, why, cx),
            }
        });
        self.post("/sessions/doc".into(), body, window, cx, done);
    }

    /// Fleet kept `markdown` as the doc it answered with: the Job's artifacts list it as it now stands.
    fn doc_landed(&mut self, job: &SharedString, markdown: &str, kept: JobArtifact, cx: &mut Context<Self>) {
        if let Some(open) = self.block_pages.docs.get_mut(job.as_ref()) {
            open.saved = markdown.to_string();
            open.failed = None;
        }
        let title = kept.title.clone();
        self.doc_artifact_kept(job, kept, cx);
        self.doc_tab_named(job, title, cx);
        self.story_doc(job, cx);
        cx.notify();
    }

    fn doc_failed(&mut self, job: &SharedString, why: String, cx: &mut Context<Self>) {
        if let Some(open) = self.block_pages.docs.get_mut(job.as_ref()) {
            open.failed = Some(why);
        }
        cx.notify();
    }

    /// Share: one line in the thread, and the doc whole with his notes on it to the Job's agent. He can edit on and Share
    /// again.
    fn doc_share(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let Some(open) = self.block_pages.docs.get(job.as_ref()) else { return };
        let text = open.text(cx);
        let markdown = doc_sent(&text);
        if markdown.is_empty() {
            return;
        }
        let title = title_of(&text);
        let title = if title.is_empty() { BLANK.to_string() } else { title };
        let notes = open.notes.iter().map(|note| ItemNote { text: note.said.clone(), on: Some(NoteOn { quote: note.quote.clone(), block: note.block.clone() }), request: note.request }).collect();
        let doc = SentDoc { title: title.clone(), markdown: markdown.clone(), notes };
        if !self.send_doc(format!("{SHARED}{title}"), doc, window, cx) {
            return;
        }
        if let Some(open) = self.block_pages.docs.get_mut(job.as_ref()) {
            open.notes.clear();
            open.shared = Some(markdown);
            open._saving = None;
            let page = open.page.clone();
            page.update(cx, |page, cx| page.set_world(World { notes: Some(Vec::new()), ..Default::default() }, cx));
        }
        self.doc_save(&job, true, window, cx);
        cx.notify();
    }

    /// The doc's state: Shared where the Job has these words, Edited where it has an older version, Not saved where Fleet
    /// did not keep his last words.
    fn doc_stand(open: &OpenDoc, text: &str) -> Option<(Token, &'static str, String)> {
        if let Some(why) = &open.failed {
            return Some((token::STATUS_COMPLETED_FAILED, "Not saved", format!("Fleet did not keep your last words: {why}")));
        }
        match open.shared.as_deref() {
            Some(shared) if shared == doc_sent(text) => Some((token::STATUS_COMPLETED_SUCCESS, "Shared", "The Job has this version".into())),
            Some(_) => Some((token::STATUS_AWAITING_REVIEW, "Edited", "Changed since you shared it".into())),
            None => None,
        }
    }

    /// Esc while a note box is open on his doc: the box shuts. False where none was open.
    pub(in crate::job_view) fn doc_note_dropped(&mut self, job: &str, cx: &mut Context<Self>) -> bool {
        let Some(page) = self.block_pages.docs.get(job).map(|open| open.page.clone()) else { return false };
        page.update(cx, |page, cx| page.drop_note(cx))
    }

    /// The doc's tab: its title, its state and Share over his words, which he edits in place and notes beside.
    /// The page is drawn from gpui's cache and the caret over it by a view of its own, so the caret's blink draws the caret
    /// alone.
    pub(in crate::job_view) fn doc_body(&self, id: &SharedString, look: &Look, cx: &Context<Self>) -> AnyElement {
        let body = div().id("row-tab-body").track_focus(&self.row_focus).size_full();
        let Some(open) = self.block_pages.docs.get(id.as_ref()) else { return body.into_any_element() };
        let text = open.text(cx);
        let title = title_of(&text);
        let stand = Self::doc_stand(open, &text);
        let off = self.off_to(id, crate::job_view::composer::MESSAGE, cx);
        let current = matches!(stand, Some((_, "Shared", _)));
        let can = off.is_none() && !doc_sent(&text).is_empty() && !current;
        let said: SharedString = match (&off, current) {
            (Some(why), _) => why.clone(),
            (None, true) => "The Job has this version".into(),
            (None, false) => "Send the doc and your notes on it to the Job".into(),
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
        let head = div()
            .flex()
            .flex_none()
            .items_center()
            .min_w_0()
            .gap(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_4))
            .py(look.length(token::SPACE_3))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .child(glyph_tile(look, "notebook-pen", token::YOU))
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
                    .child(SharedString::from(if title.is_empty() { BLANK.to_string() } else { title.clone() })),
            )
            .children(stand.map(|(ink, word, said)| dot_chip(look, "doc-state".into(), ink, word, said, word)))
            .child(share);
        let held = open.page.read(cx);
        let drawn = crate::labels::kept(open.page.clone().cached(StyleRefinement::default().size_full()), held.kept.clone(), held.drawn.clone());
        let stage = div().id("doc-words").relative().flex_1().min_w_0().min_h_0().flex().child(drawn).children(held.live_caret());
        let name = if title.is_empty() { BLANK.to_string() } else { format!("Doc: {title}") };
        let job = id.to_string();
        labelled(
            body.capture_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _, cx| {
                // Esc shuts a note box he is writing in, and the note with it.
                if event.keystroke.key == "escape" && this.doc_note_dropped(&job, cx) {
                    cx.stop_propagation();
                }
            }))
            .flex()
            .flex_col()
            .child(head)
            .child(stage),
            Role::Article,
            name,
        )
        .into_any_element()
    }
}
