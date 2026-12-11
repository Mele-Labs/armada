//! The Job view's side of a block document: which pages are open, reading each from Fleet
//! (`get_artifact_page_source`, a `.json` revision as the Job wrote it), handing each what Fleet holds besides, and
//! carrying its presses to the wire and the margin.

use std::collections::{BTreeMap, HashMap};

use gpui::{div, prelude::*, AnyElement, Bounds, Context, Entity, KeyDownEvent, Pixels, Role, SharedString, Subscription, Window};
use ipc::blocks::{is_block_document, BlockBody, BlockDocument};
use ipc::{ArtifactForm, CastPageVote, JobLamp, SessionId, VoteCast, VoteResult};

use super::{BlockEvent, BlockPage, CardFacts, Note, Place, World};
use crate::job_view::pulls::{pull_of, Pull, PullChecks, PullState};
use crate::job_view::reader::{reader_id, Reader};
use crate::job_view::row_tabs::RowKind;
use crate::job_view::JobView;
use crate::labels::labelled;
use crate::look::{token, ActiveLook as _, Look};
use crate::web::reader as ask;

/// The block pages open, each with its presses carried: in the shown Job's tabs and in the review sheet.
#[derive(Default)]
pub(in crate::job_view) struct Held {
    pages: HashMap<String, (Entity<BlockPage>, Subscription)>,
    /// What a card shows of a revision, by job, page and revision: its kind and its first prose.
    previews: HashMap<String, Shown>,
    /// Each draft drawn whole, on its card or in the review sheet (`draft.rs`).
    pub(super) drafts: HashMap<String, (Entity<BlockPage>, Subscription)>,
    /// His notes on each draft the review sheet showed, by the sheet's key for it, until Ask for changes sends them.
    pub(super) draft_notes: HashMap<String, Vec<super::Note>>,
    /// His edits to each draft sent as text, by the sheet's key for it, until his answer sends them.
    pub(super) draft_edits: HashMap<String, super::draft::HeldEdits>,
    /// The draft whose Copy reads Copied, for a moment.
    pub(super) copied: Option<String>,
    pub(super) _copying: Option<gpui::Task<()>>,
}

/// A card's preview: coming, read, or not to be read.
enum Shown {
    Waiting,
    Ready(Preview),
    Refused,
}

/// What a card shows of a block document: its kind and its first prose, as plain words.
#[derive(Clone)]
pub(in crate::job_view) struct Preview {
    kind: String,
    words: String,
}

fn preview_key(job: &str, page: &str, revision: u32) -> String {
    format!("{job}\u{1f}{page}\u{1f}{revision}")
}

/// Inline markdown as the words read: emphasis and code marks dropped, a link its words.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('[') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        match after.find("](").and_then(|close| after[close..].find(')').map(|end| (close, close + end))) {
            Some((close, end)) => {
                out.push_str(&after[..close]);
                rest = &after[end + 1..];
            }
            None => {
                out.push('[');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out.replace("**", "").replace('`', "").replace('*', "").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn key_of(place: Place, job: &str, page: &str) -> String {
    format!("{place:?}\u{1f}{job}\u{1f}{page}")
}

impl Held {
    pub(in crate::job_view) fn get(&self, place: Place, job: &str, page: &str) -> Option<Entity<BlockPage>> {
        self.pages.get(&key_of(place, job, page)).map(|(page, _)| page.clone())
    }
}

/// The day an instant falls on, as `3 Dec`.
fn day_of(at: &str) -> Option<String> {
    let at = chrono::DateTime::parse_from_rfc3339(at).ok()?;
    Some(at.with_timezone(&chrono::Local).format("%-d %b").to_string())
}

impl JobView {
    /// The newest revision of page `page` of Job `job`: its card's in the thread, else Fleet's artifact's.
    fn blocks_newest(&self, job: &str, page: &str, cx: &gpui::App) -> Option<u32> {
        let carded = self.thread(job, cx).and_then(|held| crate::job_view::review::document_card(&held.items, page)).map(|card| card.revision);
        carded.or_else(|| self.artifact_of(job, page).and_then(|one| one.revisions.last()).map(|last| last.number))
    }

    /// Every block page wanted now has its page, read from Fleet once and again when its newest revision moves; one no
    /// longer wanted is let go. Each is then handed what Fleet holds besides the document.
    pub(in crate::job_view) fn blocks_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut wanted: Vec<(Place, SharedString, String, u32)> = Vec::new();
        if let Some(id) = self.shown.clone() {
            for tab in self.row_tab_list(&id).into_iter().filter(|tab| tab.kind == RowKind::Document && is_block_document(&tab.key)) {
                // The revision the band's picker shows, else the newest.
                let picked = self.reader_of(&id, &reader_id(RowKind::Document, &tab.key)).and_then(|held| held.viewing);
                if let Some(revision) = picked.or_else(|| self.blocks_newest(&id, &tab.key, cx)) {
                    wanted.push((Place::Tab, id.clone(), tab.key, revision));
                }
            }
        }
        // Each block document card in the shown Job's thread draws a miniature of its page.
        if let Some(id) = self.shown.clone() {
            let cards = self.thread(&id, cx).map(|held| held.items.iter().filter_map(|item| match item {
                ipc::ThreadItem::Document(card) if is_block_document(&card.page) => Some((card.page.clone(), card.revision)),
                _ => None,
            }).collect::<Vec<_>>()).unwrap_or_default();
            wanted.extend(cards.into_iter().map(|(page, revision)| (Place::Card, id.clone(), page, revision)));
        }
        if let Some(item) = self.review_chosen().filter(|_| self.review_open()) {
            for (page, revision, _) in self.panel_pages_of(&item, cx).into_iter().filter(|(page, _, _)| is_block_document(page)) {
                wanted.push((Place::Sheet, SharedString::from(item.job.clone()), page, revision));
            }
        }
        let keys: Vec<String> = wanted.iter().map(|(place, job, page, _)| key_of(*place, job, page)).collect();
        self.block_pages.pages.retain(|key, _| keys.contains(key));
        for (place, job, page, revision) in wanted {
            let key = key_of(place, &job, &page);
            match self.block_pages.pages.get(&key).map(|(held, _)| held.clone()) {
                Some(held) => {
                    if held.update(cx, |held, _| held.newer(revision)) {
                        self.blocks_fetch(held, window, cx);
                    }
                }
                None => {
                    let made = cx.new(|cx| BlockPage::new(place, job.clone(), page.clone(), revision, window, cx));
                    let carrying = cx.subscribe_in(&made, window, |this, made, event: &BlockEvent, window, cx| this.blocks_pressed(made, event, window, cx));
                    self.block_pages.pages.insert(key, (made.clone(), carrying));
                    self.blocks_fetch(made, window, cx);
                }
            }
        }
        self.blocks_previews(window, cx);
        self.blocks_worlds(cx);
        self.drafts_sync(window, cx);
    }

    /// Each open page told what Fleet and the view hold besides it.
    pub(in crate::job_view) fn blocks_worlds(&mut self, cx: &mut Context<Self>) {
        let open: Vec<Entity<BlockPage>> = self.block_pages.pages.values().map(|(page, _)| page.clone()).collect();
        for page in open {
            let world = self.blocks_world(&page, cx);
            page.update(cx, |page, cx| page.set_world(world, cx));
        }
    }

    /// Every block document the review sheet holds has its preview read once.
    fn blocks_previews(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut wanted: Vec<(String, String, u32)> = Vec::new();
        if let Some(item) = self.review_chosen().filter(|_| self.review_open()) {
            wanted.extend(self.panel_pages_of(&item, cx).into_iter().filter(|(page, _, _)| is_block_document(page)).map(|(page, revision, _)| (item.job.clone(), page, revision)));
        }
        for (job, page, revision) in wanted {
            let key = preview_key(&job, &page, revision);
            if self.block_pages.previews.contains_key(&key) {
                continue;
            }
            self.block_pages.previews.insert(key.clone(), Shown::Waiting);
            let read = move |bytes: Result<Vec<u8>, String>| {
                let document = ipc::decode::<BlockDocument>("BlockDocument", &bytes.ok()?).ok()?;
                let words = document.every_block().into_iter().find_map(|block| match &block.body {
                    BlockBody::Prose { text, .. } => Some(plain(text)),
                    _ => None,
                });
                Some(Preview { kind: document.kind.trim().to_string(), words: words.unwrap_or_default() })
            };
            let keep = move |this: &mut JobView, preview: Option<Preview>, cx: &mut Context<JobView>| {
                this.block_pages.previews.insert(key.clone(), preview.map_or(Shown::Refused, Shown::Ready));
                cx.notify();
            };
            if self.fleet.is_none() {
                let bytes = crate::data_source::get().page_source(&page, revision, &[]).map(String::into_bytes);
                let parsed = cx.background_executor().spawn(async move { read(bytes) });
                cx.spawn(async move |this, cx| {
                    let parsed = parsed.await;
                    this.update(cx, |this, cx| keep(this, parsed, cx)).ok();
                })
                .detach();
                continue;
            }
            let route = format!("/sessions/artifacts/page/source?session_id={}&artifact={}&revision={revision}", crate::job_view::wire::encoded(&job), crate::job_view::wire::encoded(&page));
            self.get(
                route,
                window,
                cx,
                Box::new(move |_, answer, _, cx| {
                    let parsed = cx.background_executor().spawn(async move { read(answer) });
                    cx.spawn(async move |this, cx| {
                        let parsed = parsed.await;
                        this.update(cx, |this, cx| keep(this, parsed, cx)).ok();
                    })
                    .detach();
                }),
            );
        }
    }

    /// A block document's card body: its kind, then its first prose clipped to three lines. Placeholder shapes while it
    /// comes; None where it could not be read, or was never asked for.
    pub(in crate::job_view) fn blocks_preview(&self, job: &str, page: &str, revision: u32, look: &Look) -> Option<AnyElement> {
        let bar = |wide: f32| div().h(look.length(token::SPACE_3)).w(gpui::relative(wide)).rounded(look.length(token::RADIUS_SM)).bg(look.color(token::FG_DEFAULT).opacity(0.07));
        let held = self.block_pages.previews.get(&preview_key(job, page, revision));
        let body = div().w_full().flex().flex_col().gap(look.length(token::SPACE_1)).px(look.length(token::SPACE_4)).pb(look.length(token::SPACE_3));
        match held? {
            Shown::Ready(preview) => {
                let kind = (!preview.kind.is_empty()).then(|| {
                    let mut chars = preview.kind.chars();
                    let raised: String = chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default();
                    div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(raised))
                });
                let words = (!preview.words.is_empty()).then(|| {
                    div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_MUTED)).line_clamp(3).text_ellipsis().child(SharedString::from(preview.words.clone()))
                });
                Some(body.children(kind).children(words).into_any_element())
            }
            Shown::Waiting => Some(body.child(bar(0.2)).child(bar(1.)).child(bar(0.7)).into_any_element()),
            Shown::Refused => None,
        }
    }

    /// The revision the page wants, as the Job wrote it, read off the main thread.
    fn blocks_fetch(&mut self, page: Entity<BlockPage>, window: &mut Window, cx: &mut Context<Self>) {
        let (job, path, revision) = {
            let held = page.read(cx);
            (held.job.clone(), held.page.clone(), held.revision)
        };
        let read = move |bytes: Result<Vec<u8>, String>| bytes.and_then(|bytes| ipc::decode::<BlockDocument>("BlockDocument", &bytes).map_err(|why| why.to_string()));
        if self.fleet.is_none() {
            let bytes = crate::data_source::get().page_source(&path, revision, &[]).map(String::into_bytes);
            let parsed = cx.background_executor().spawn(async move { read(bytes) });
            cx.spawn(async move |_, cx| {
                let parsed = parsed.await;
                page.update(cx, |page, cx| page.arrived(parsed, cx));
            })
            .detach();
            return;
        }
        let route = format!("/sessions/artifacts/page/source?session_id={}&artifact={}&revision={revision}", crate::job_view::wire::encoded(&job), crate::job_view::wire::encoded(&path));
        self.get(
            route,
            window,
            cx,
            Box::new(move |_, answer, _, cx| {
                let parsed = cx.background_executor().spawn(async move { read(answer) });
                cx.spawn(async move |_, cx| {
                    let parsed = parsed.await;
                    page.update(cx, |page, cx| page.arrived(parsed, cx));
                })
                .detach();
            }),
        );
    }

    /// What Fleet holds besides the document: where it stands, its threads, its votes, and what its cards name.
    fn blocks_world(&self, page: &Entity<BlockPage>, cx: &Context<Self>) -> World {
        let held = page.read(cx);
        let (job, path) = (held.job.clone(), held.page.clone());
        let record = self.list.read(cx).record(&job);
        let project = record.and_then(|record| record.hosted.as_ref()).and_then(|hosted| hosted.project.clone()).map(|id| {
            let projects = match &self.fleet {
                Some(fleet) => fleet.read(cx).held().projects.clone(),
                None => Some(crate::data_source::get().projects()),
            };
            projects.and_then(|all| all.projects.into_iter().find(|one| one.id == id)).map_or(id, |one| one.name)
        });
        let artifact = self.artifact_of(&job, &path).filter(|one| one.form == ArtifactForm::Page);
        let when = artifact.and_then(|one| one.revisions.iter().find(|revision| revision.number == held.revision).or(one.revisions.last())).and_then(|revision| day_of(revision.at.as_str()));
        let live = record.and_then(|record| record.mark).is_some_and(|mark| mark.lamp == JobLamp::Running);
        let reader = self.reader_of(&job, &reader_id(RowKind::Document, &path));
        let notes = reader.map(|reader| notes_of(reader));
        let mut votes: HashMap<String, String> = HashMap::new();
        let kept = self.row_tabs.get(&job).and_then(|tabs| tabs.mock_kept.get(&path)).map(|kept| kept.votes.clone()).unwrap_or_default();
        for cast in artifact.map(|one| one.votes.clone()).unwrap_or_default().into_iter().chain(kept) {
            if let VoteResult::Pick { take, .. } = cast.result {
                votes.insert(cast.vote, take);
            }
        }
        let mut jobs = HashMap::new();
        let mut pulls = HashMap::new();
        if let Some(document) = held.document() {
            for block in document.every_block() {
                match &block.body {
                    BlockBody::Job { refers, .. } => {
                        if let Some(facts) = self.list.read(cx).record(&refers.job).map(job_facts) {
                            jobs.insert(refers.job.clone(), facts);
                        }
                    }
                    BlockBody::Pr { refers, .. } => {
                        if let Some(pull) = self.blocks_pull(refers.pr, &job, cx) {
                            pulls.insert(refers.pr, pull_facts(&pull));
                        }
                    }
                    _ => {}
                }
            }
        }
        let runs = self.blocks_runs(&job);
        let more = self.quiz_more(&job, &path, held.document().map(|one| one.as_ref()), cx);
        // The card open in the gutter, on the one page of the document that holds its talk.
        let talks = held.place != Place::Card && Some(held.place) == self.blocks_talk_place(&job, &path, cx);
        let open = reader.filter(|_| talks).and_then(|reader| reader.margin.pop.as_ref()).and_then(|pop| match &pop.what {
            crate::job_view::margin::Pop::Thread(thread) => Some(super::Open::Thread(thread.clone())),
            crate::job_view::margin::Pop::New => Some(super::Open::New),
            crate::job_view::margin::Pop::Resolved => None,
        });
        World { project, when, live, notes, votes, jobs, pulls, runs, more, open }
    }

    /// Each command run in Job `job`'s view, as its run reads: its glyph and words.
    fn blocks_runs(&self, job: &str) -> HashMap<String, (&'static str, SharedString)> {
        self.dock_of(job).map(|dock| dock.runs.iter().map(|(command, mark)| (command.clone(), mark.look())).collect()).unwrap_or_default()
    }

    /// Pull request `number`: the document's Job's own first, else any Job's that holds one of that number.
    fn blocks_pull(&self, number: u64, job: &str, cx: &gpui::App) -> Option<Pull> {
        let list = self.list.read(cx);
        let records = list.records();
        let own = records.iter().filter(|record| record.id.as_str() == job);
        let rest = records.iter().filter(|record| record.id.as_str() != job);
        own.chain(rest).find_map(|record| record.attachments.iter().filter_map(|one| pull_of(record, one, None)).find(|pull| pull.number == number))
    }

    /// A press in a block page, carried to the wire or the margin.
    fn blocks_pressed(&mut self, page: &Entity<BlockPage>, event: &BlockEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (job, path) = {
            let held = page.read(cx);
            (held.job.clone(), held.page.clone())
        };
        let name = reader_id(RowKind::Document, &path);
        match event {
            BlockEvent::Vote { block, take } => self.blocks_vote(page.clone(), block.clone(), take.clone(), window, cx),
            BlockEvent::Comment { quote, block, section, at } => {
                if self.reader_of(&job, &name).is_none() {
                    return;
                }
                self.margin_begin(&job, &name, ask::Picked { quote: quote.clone(), block: block.clone(), section: section.clone() }, window, cx);
                self.blocks_panel_at(&job, &name, *at, cx);
            }
            BlockEvent::Note { thread, at } => {
                self.margin_on(&job, &name, thread, cx);
                self.blocks_panel_at(&job, &name, *at, cx);
                // Its card opens in the gutter with the caret in its Reply, so he answers it where it stands.
                let card = self.reader_of(&job, &name).and_then(|held| self.blocks_talk(&job, held, cx)).is_some_and(|page| {
                    let weak = page.downgrade();
                    matches!(page.read(cx).talk(&super::Open::Thread(thread.clone()), weak, cx), super::Talk::Card(_))
                });
                if card {
                    self.margin_into(&job, &name, window, cx);
                }
            }
            BlockEvent::SendHeld => self.margin_send_held(&job, &name, window, cx),
            BlockEvent::OpenJob(id) => {
                self.blocks_uncover(window, cx);
                self.open_job(id.clone(), cx);
            }
            BlockEvent::OpenPull(number) => {
                if let Some(pull) = self.blocks_pull(*number, &job, cx) {
                    self.blocks_uncover(window, cx);
                    self.open_pull(pull, window, cx);
                }
            }
            BlockEvent::Run(command) => self.run_item(command.clone(), window, cx),
            // A document keeps its notes as margin threads: this is a draft's alone.
            BlockEvent::Noted { .. } | BlockEvent::Edited { .. } | BlockEvent::EditLeft => {}
            BlockEvent::More { row } => self.quiz_more_pressed(page, row, window, cx),
            BlockEvent::Link(address) => {
                if crate::job_parts::pulls::pull_address(address).is_some() {
                    self.blocks_uncover(window, cx);
                }
                if !self.open_pull_address(address, window, cx) {
                    cx.open_url(address);
                }
            }
        }
    }

    /// A card or a pull request's address pressed opens a tab of the Job: the review sheet over the panes shuts, and a
    /// pane zoomed over the rest gives way, so the tab that opens is in front.
    fn blocks_uncover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.review_open() {
            self.close_review(window, cx);
        }
        self.end_zoom();
    }

    /// The margin's panel opens under the words it is on, where the page said where they stand.
    fn blocks_panel_at(&mut self, job: &SharedString, name: &str, at: Option<Bounds<Pixels>>, cx: &mut Context<Self>) {
        let Some(at) = at else { return };
        if let Some(pop) = self.reader_mut(job, name).and_then(|held| held.margin.pop.as_mut()) {
            pop.at = Some(ask::Spot { left: f64::from(f32::from(at.left())), top: f64::from(f32::from(at.top())), bottom: f64::from(f32::from(at.bottom())) });
        }
        cx.notify();
    }

    /// Send pick: the take cast as his pick on the takes block, its id the vote's.
    fn blocks_vote(&mut self, page: Entity<BlockPage>, block: String, take: String, window: &mut Window, cx: &mut Context<Self>) {
        let (job, path, revision) = {
            let held = page.read(cx);
            (held.job.clone(), held.page.clone(), held.revision)
        };
        let result = VoteResult::Pick { take: take.clone(), notes: BTreeMap::new() };
        if self.fleet.is_none() {
            let cast = VoteCast { revision, vote: block.clone(), form: ipc::VoteForm::Pick, result, at: ipc::Instant::carried(chrono::Local::now().to_rfc3339()) };
            let kept = self.row_tabs.entry(job).or_default().mock_kept.entry(path).or_default();
            kept.votes.retain(|one| one.vote != block);
            kept.votes.push(cast);
            page.update(cx, |page, cx| page.voted(&block, Ok(take), cx));
            return;
        }
        let body = ipc::encode(&CastPageVote { session_id: SessionId::carried(job.to_string()), artifact: path, revision, vote: block.clone(), result });
        self.post(
            "/sessions/artifacts/vote".to_string(),
            body,
            window,
            cx,
            Box::new(move |_, answer, _, cx| {
                let took = answer.and_then(|bytes| ipc::decode::<VoteCast>("VoteCast", &bytes).map_err(|why| why.to_string())).map(|cast| match cast.result {
                    VoteResult::Pick { take, .. } => take,
                    _ => take,
                });
                page.update(cx, |page, cx| page.voted(&block, took, cx));
            }),
        );
    }

    /// A block document read in its Job's tab: the page at the whole width, its own contents, head and notes, and the
    /// margin's panel over it while one is open.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::job_view) fn blocks_body(&self, id: &SharedString, name: &str, held: &Reader, title: &str, head: AnyElement, foot: Option<AnyElement>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let page = self.block_pages.get(Place::Tab, id, &held.key);
        let view = div().id(SharedString::from(format!("reader-blocks:{name}"))).relative().flex_1().min_h_0().min_w_0().flex().children(page.clone());
        let over = self.margin_over(id, name, held, look, cx);
        let (job, reader) = (id.clone(), name.to_string());
        let acts_page = page.clone();
        labelled(
            div()
                .id("row-tab-body")
                .track_focus(&self.row_focus)
                .size_full()
                .flex()
                .flex_col()
                .bg(look.color(token::BG_BASE))
                // ⌘F finds in the document, and ⌘G and ⇧⌘G step while its box is open; the rest are the Job's.
                .on_action(cx.listener(move |this, act: &crate::keymap::Act, window, cx| {
                    let Some(page) = acts_page.clone() else { return cx.propagate() };
                    if act.is("thread_find") {
                        this.blocks_open_find(&page, window, cx);
                    } else if (act.is("thread_find_next") || act.is("thread_find_previous")) && page.read(cx).finding {
                        let by = if act.is("thread_find_next") { 1 } else { -1 };
                        page.update(cx, |page, cx| page.find_step(by, cx));
                    } else {
                        cx.propagate();
                    }
                }))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    let mods = &event.keystroke.modifiers;
                    if mods.modified() {
                        return;
                    }
                    // While a box holds the caret every key is its own: a letter is a letter.
                    let finding = page.as_ref().is_some_and(|page| page.read(cx).find_focused(window, cx));
                    if finding || this.reader_of(&job, &reader).is_some_and(|held| held.typing(window, cx)) {
                        return;
                    }
                    match event.keystroke.key.as_str() {
                        "escape" if this.margin_close(&job, &reader, window, cx) => cx.stop_propagation(),
                        // N comments on the words he selected, as in any reader.
                        "n" => {
                            if let Some(page) = page.clone() {
                                cx.stop_propagation();
                                page.update(cx, |page, cx| page.comment_on_selection(cx));
                            }
                        }
                        // T opens the contents, as on a page.
                        "t" => {
                            cx.stop_propagation();
                            this.blocks_contents(&job, &reader, true, window, cx);
                        }
                        // D, R and S are the band's, as on a page.
                        key @ ("d" | "r" | "s") => {
                            if let Some(act) = crate::job_view::reader_draw::key_of(key, false, false, true) {
                                cx.stop_propagation();
                                this.reader_key(&job, &reader, act, window, cx);
                            }
                        }
                        _ => {}
                    }
                }))
                .child(head)
                .child(view.children(over.into_iter().flatten()))
                .children(foot),
            Role::Region,
            format!("Reader: {title}"),
        )
        .into_any_element()
    }

    /// The size of the block page a reader's margin panel floats over: the review sheet's where the sheet holds its talk,
    /// else the Job tab's. None until it is laid out.
    pub(in crate::job_view) fn blocks_frame(&self, job: &str, held: &Reader, cx: &gpui::App) -> Option<gpui::Size<Pixels>> {
        self.blocks_talk(job, held, cx).map(|page| page.read(cx).frame.get().size).filter(|size| size.height > gpui::px(0.))
    }

    /// The block page a reader's talk is drawn over: the review sheet's where the sheet holds it, else the Job tab's.
    pub(in crate::job_view) fn blocks_talk(&self, job: &str, held: &Reader, cx: &gpui::App) -> Option<Entity<BlockPage>> {
        let place = self.blocks_talk_place(job, &held.key, cx)?;
        self.block_pages.get(place, job, &held.key)
    }

    /// Where page `page`'s talk is drawn: the review sheet where it holds the page's margin, else the Job's tab.
    fn blocks_talk_place(&self, job: &str, page: &str, cx: &gpui::App) -> Option<Place> {
        Some(if self.sheet_margin_page(job, cx).as_deref() == Some(page) { Place::Sheet } else { Place::Tab })
    }

    /// The review sheet's drawing of a block document, where it holds one.
    pub(in crate::job_view) fn blocks_sheet_page(&self, job: &str, page: &str) -> Option<AnyElement> {
        self.block_pages.get(Place::Sheet, job, page).map(|drawn| drawn.into_any_element())
    }

    /// A block document in the review sheet: the page filling the detail, and the margin's panel over it where the sheet
    /// holds its talk.
    pub(in crate::job_view) fn blocks_sheet_stage(&self, job: &str, page: &str, key: &str, cx: &Context<Self>) -> AnyElement {
        let look = cx.look();
        let drawn = self.block_pages.get(Place::Sheet, job, page);
        let view = div().id(SharedString::from(format!("review-page:{key}"))).relative().flex_1().min_w_0().min_h_0().flex().children(drawn);
        let job = SharedString::from(job.to_string());
        let name = reader_id(RowKind::Document, page);
        let over = self.sheet_margin_page(&job, cx).filter(|one| one == page).and_then(|_| self.reader_of(&job, &name)).and_then(|held| self.margin_over(&job, &name, held, look, cx));
        view.children(over.into_iter().flatten()).into_any_element()
    }
}

impl BlockPage {
    /// N: a comment on the words he selected, where he selected any.
    pub(in crate::job_view) fn comment_on_selection(&mut self, cx: &mut Context<Self>) {
        let Some((block, quote)) = self.selected.take() else { return };
        let at = self.begin(self.picked_spot().or_else(|| self.spot(&block)));
        let section = self.section_of(&block);
        cx.emit(BlockEvent::Comment { quote: quote.trim().to_string(), block, section, at });
        cx.notify();
    }
}

/// The open threads of a reader's margin, as notes. A thread whose words are gone from the page stands nowhere.
fn notes_of(reader: &Reader) -> Vec<Note> {
    reader
        .margin
        .open()
        .filter(|one| !one.gone)
        .map(|one| {
            let first = one.messages.first();
            let answer = one.messages.iter().rev().find(|said| said.by == ipc::MarginVoice::Agent).map(|said| said.text.clone());
            Note {
                thread: one.id.clone(),
                block: one.anchor.block.clone().unwrap_or_default(),
                quote: one.anchor.quote.clone(),
                request: one.state == ipc::MarginState::Held || one.messages.iter().any(|said| said.held),
                said: first.map(|said| said.text.clone()).unwrap_or_default(),
                answer,
                on: None,
            }
        })
        .collect()
}

/// A Job's card from Fleet's record: its state's glyph, word and hue, how far through its workflow it is, and what it last did.
fn job_facts(record: &ipc::SessionRecord) -> CardFacts {
    let state = record.mark.map(|mark| mark.state);
    let (glyph, word) = state.map_or(("circle-dashed", "Not started".into()), |state| crate::jobs::glyph_of(state, None));
    let hue = state.map_or(token::STATUS_NOT_STARTED, crate::jobs::hue_of);
    let steps = record.workflow_copy.as_ref().map_or(0, |copy| copy.steps.len());
    let progress = record.workflow_step.filter(|_| steps > 0).map(|step| (step as f32 / steps as f32).clamp(0., 1.));
    CardFacts { title: record.title.clone().unwrap_or_else(|| record.id.as_str().to_string()), glyph, word, hue, progress, line: record.so_far.clone(), live: true }
}

/// A pull request's card from the Job that holds it: open or merged, and where its Checks stand.
fn pull_facts(pull: &Pull) -> CardFacts {
    let (glyph, hue) = match pull.state {
        PullState::Merged => ("git-merge", token::STEP_ADVANCED),
        PullState::Closed => ("git-pull-request-closed", token::STATUS_NOT_STARTED),
        PullState::Open | PullState::Draft => ("git-pull-request", token::STATUS_RUNNING),
    };
    let (word, hue) = match (pull.state, pull.checks) {
        (PullState::Merged, _) => ("Merged", hue),
        (PullState::Closed, _) => ("Closed", hue),
        (_, PullChecks::Passed) => ("Checks passed", token::STATUS_COMPLETED_SUCCESS),
        (_, PullChecks::Failed) => ("Checks failed", token::STATUS_COMPLETED_FAILED),
        (_, PullChecks::Running) => ("Checks running", token::STATUS_RUNNING),
    };
    let line = if pull.branch.is_empty() { format!("#{}", pull.number) } else { format!("#{} \u{b7} {}", pull.number, pull.branch) };
    CardFacts { title: pull.title.clone(), glyph, word: word.into(), hue, progress: None, line: Some(line), live: true }
}

#[cfg(test)]
mod tests {
    use gpui::{point, px, size, Bounds, Entity, Modifiers, MouseButton, Pixels, Role, SharedString};

    use super::super::{BlockEvent, BlockPage, Place};
    use crate::job_view::parts_fold::{drawn, redraw, rooted_job};
    use crate::job_view::reader::reader_id;
    use crate::job_view::row_tabs::RowKind;
    use crate::job_view::JobView;

    /// A Job that owes two documents to read, as Fleet lists a page he is asked only to read.
    const JOB: &str = "plugin-manifest";
    const PAGE: &str = "better-way-of-working.json";
    /// The first cell of the Decisions table, and its block.
    const CELL: &str = "decision-table#c0.0";
    const TABLE: &str = "decision-table";

    fn bounds_of(cx: &mut gpui::VisualTestContext, role: Role, name: &str) -> Bounds<Pixels> {
        cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().rev().find(|one| one.role == role && one.name == name).map(|one| one.bounds))
            .unwrap_or_else(|| panic!("{name} was not drawn"))
    }

    /// The Job open, Review all pressed: the sheet reads the first document from its blocks.
    fn in_the_sheet(cx: &mut gpui::TestAppContext) -> (Entity<JobView>, &mut gpui::VisualTestContext, Entity<BlockPage>) {
        let (view, cx) = rooted_job(cx, "blocks-document", JOB, size(px(2400.), px(1200.)), |_| {});
        view.update_in(cx, |view, window, cx| view.review_all(window, cx));
        redraw(cx);
        redraw(cx);
        let page = view.read_with(cx, |view, _| view.block_pages.get(Place::Sheet, JOB, PAGE)).expect("the sheet draws the page from its blocks");
        (view, cx, page)
    }

    /// His note of 4 Dec: Comment did nothing on a document read in the review sheet. A page he is only asked to read
    /// had no talk there, so the comment had nowhere to open.
    #[gpui::test]
    fn comment_on_a_document_read_in_the_review_sheet_opens_its_note_box(cx: &mut gpui::TestAppContext) {
        let (view, cx, page) = in_the_sheet(cx);
        page.update(cx, |_, cx| cx.emit(BlockEvent::Comment { quote: "Documents".into(), block: TABLE.into(), section: "Decisions".into(), at: None }));
        redraw(cx);
        let name = reader_id(RowKind::Document, PAGE);
        let anchor = view.read_with(cx, |view, _| view.reader_of(JOB, &name).and_then(|held| held.margin.new.as_ref()).map(|new| (new.anchor.quote.clone(), new.anchor.block.clone())));
        assert_eq!(anchor, Some(("Documents".to_string(), Some(TABLE.to_string()))), "the comment opens on the words and their block");
        assert!(drawn(cx, Role::TextInput, "Comment"), "its box is drawn over the sheet's page");
    }

    /// His note of 4 Dec, after the fix above: Comment still did nothing on his own block document. Fleet names it by its
    /// absolute path, a space in it, lists it as the artifact of its one page part, raises no item for a page only to
    /// read, and its card is older than the thread Bridge holds: so it opens from his Artifacts in the review sheet as an
    /// artifact, not as a document. And its first column's words ran past the room reckoned for them and were cut, and
    /// cut words cannot be selected.
    #[gpui::test]
    fn a_block_document_only_to_read_opened_from_its_artifacts_takes_a_note_in_the_review_sheet(cx: &mut gpui::TestAppContext) {
        const ALONE: &str = crate::mock_parts::PAGE_ALONE;
        const ALONE_TABLE: &str = "blocks-table";
        const ALONE_CELL: &str = "blocks-table#c0.0";
        let (view, cx) = rooted_job(cx, "blocks-document", JOB, size(px(2400.), px(1200.)), |_| {});
        assert!(ALONE.starts_with('/') && ALONE.contains(' '), "the id is shaped as Fleet's: absolute, with a space");
        view.update_in(cx, |view, window, cx| view.open_document(ALONE, window, cx));
        redraw(cx);
        redraw(cx);
        redraw(cx);
        assert!(view.read_with(cx, |view, _| view.review_open()), "it opens in the review sheet");
        let page = view.read_with(cx, |view, _| view.block_pages.get(Place::Sheet, JOB, ALONE)).expect("the sheet draws the page from its blocks");
        page.update(cx, |page, cx| page.go_to(ALONE_TABLE, cx));
        redraw(cx);
        redraw(cx);
        let cell = page.read_with(cx, |page, _| page.gutter.words.get(ALONE_CELL).map(|laid| laid.get().0)).expect("the cell's words take notes");
        let (from, to) = (point(cell.left() + px(1.), cell.center().y), point(cell.right() - px(1.), cell.center().y));
        // The pointer comes to the words, and the window draws the drag, before he lets go: as under his hand.
        cx.simulate_mouse_move(from, None, Modifiers::default());
        redraw(cx);
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
        redraw(cx);
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        redraw(cx);
        let selected = page.read_with(cx, |page, _| page.selected.clone());
        assert_eq!(selected.as_ref().map(|(block, _)| block.as_str()), Some(ALONE_TABLE), "the words are on the table: {selected:?}");
        assert!(drawn(cx, Role::Toolbar, "Selected words"), "the bar stands over them");
        page.update(cx, |page, cx| page.comment_on_selection(cx));
        redraw(cx);
        assert!(drawn(cx, Role::TextInput, "Comment"), "Comment opens its box over the sheet's page");
        let job = SharedString::from(JOB);
        let name = reader_id(RowKind::Document, ALONE);
        view.update_in(cx, |view, window, cx| {
            let area = view.reader_of(JOB, &name).and_then(|held| held.margin.new.as_ref()).map(|new| new.area.clone()).expect("the comment opened");
            area.update(cx, |area, cx| area.set_value("Say where a note on a card goes", window, cx));
            view.margin_send_new(&job, &name, true, window, cx);
        });
        redraw(cx);
        redraw(cx);
        let quote = selected.map(|(_, words)| words.trim().to_string()).unwrap_or_default();
        assert!(drawn(cx, Role::Button, &format!("Note on \u{201c}{quote}\u{201d}")), "Hold keeps the note on the page");
    }

    /// His note of 4 Dec: a pull request card pressed in the review sheet opened its tab behind the sheet.
    #[gpui::test]
    fn a_pull_request_card_pressed_in_the_review_sheet_shuts_it_and_its_tab_is_in_front(cx: &mut gpui::TestAppContext) {
        let (view, cx, page) = in_the_sheet(cx);
        assert!(view.read_with(cx, |view, _| view.review_open()), "the sheet is up");
        page.update(cx, |_, cx| cx.emit(BlockEvent::OpenPull(4245)));
        redraw(cx);
        assert!(!view.read_with(cx, |view, _| view.review_open()), "the sheet shuts");
        assert_eq!(view.read_with(cx, |view, _| view.pull_panel().map(|panel| panel.pull.number)), Some(4245), "the pull request opens");
        let front = view.read_with(cx, |view, _| {
            let id = view.pull_panel().map(|panel| crate::job_view::pr_panel::pull_tab_id(&panel.pull)).expect("the pull request opens");
            let arrangement = view.arrangement_of(JOB).expect("the Job's panes");
            crate::pane_tree::panes_of(&arrangement.root).into_iter().filter_map(crate::job_view::panes_place::front_of).any(|tab| tab.terminal.as_deref() == Some(id.as_str()))
        });
        assert!(front, "its tab is in front of its pane");
        assert!(drawn(cx, Role::Region, "Pull request #4245"), "and drawn");
    }

    /// His note of 4 Dec: a table could take no note. Words dragged across in a cell are selected as prose's are, Comment
    /// opens on them, and the note held stands level with them.
    #[gpui::test]
    fn words_selected_in_a_table_cell_take_a_note_that_stands_level_with_them(cx: &mut gpui::TestAppContext) {
        let (view, cx, page) = in_the_sheet(cx);
        page.update(cx, |page, cx| page.go_to(TABLE, cx));
        redraw(cx);
        let cell = page.read_with(cx, |page, _| page.gutter.words.get(CELL).map(|laid| laid.get().0)).expect("the cell's words take notes");
        assert!(cell.size.width > px(0.), "and were laid out: {cell:?}");
        let (from, to) = (point(cell.left() + px(1.), cell.center().y), point(cell.right() - px(1.), cell.center().y));
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        redraw(cx);
        let selected = page.read_with(cx, |page, _| page.selected.clone());
        assert_eq!(selected.as_ref().map(|(block, _)| block.as_str()), Some(TABLE), "the words are on the table: {selected:?}");
        assert!(drawn(cx, Role::Toolbar, "Selected words"), "the bar stands over them");
        page.update(cx, |page, cx| page.comment_on_selection(cx));
        redraw(cx);
        let job = SharedString::from(JOB);
        let name = reader_id(RowKind::Document, PAGE);
        view.update_in(cx, |view, window, cx| {
            let area = view.reader_of(JOB, &name).and_then(|held| held.margin.new.as_ref()).map(|new| new.area.clone()).expect("the comment opened");
            area.update(cx, |area, cx| area.set_value("Say which round settled this", window, cx));
            view.margin_send_new(&job, &name, true, window, cx);
        });
        redraw(cx);
        redraw(cx);
        let quote = selected.map(|(_, words)| words.trim().to_string()).unwrap_or_default();
        let note = bounds_of(cx, Role::Button, &format!("Note on \u{201c}{quote}\u{201d}"));
        let cell = page.read_with(cx, |page, _| page.gutter.words.get(CELL).map(|laid| laid.get().0)).expect("the cell");
        assert!(note.left() > cell.right(), "the note stands in the gutter: {note:?} beside {cell:?}");
        assert!((note.top() - cell.top()).abs() < px(24.), "level with the cell's words: {note:?} beside {cell:?}");
    }

    /// His note of 4 Dec (armada-8d5t): a note on a table cell pressed in the review sheet opened its thread at the
    /// sheet's foot. The note said where its whole table stands, not its words. Then his note of 4 Dec: the thread opened
    /// under the cell, over the table, away from the note he pressed. It opens in the note's own place in the gutter,
    /// grown left short of the cell, with the caret in its Reply.
    #[gpui::test]
    fn a_note_on_a_table_cell_pressed_in_the_review_sheet_opens_its_thread_in_its_card_beside_the_cell(cx: &mut gpui::TestAppContext) {
        let (view, cx, page) = in_the_sheet(cx);
        page.update(cx, |page, cx| page.go_to(TABLE, cx));
        redraw(cx);
        page.update(cx, |_, cx| cx.emit(BlockEvent::Comment { quote: "Documents".into(), block: TABLE.into(), section: "Decisions".into(), at: None }));
        redraw(cx);
        let job = SharedString::from(JOB);
        let name = reader_id(RowKind::Document, PAGE);
        view.update_in(cx, |view, window, cx| {
            let area = view.reader_of(JOB, &name).and_then(|held| held.margin.new.as_ref()).map(|new| new.area.clone()).expect("the comment opened");
            area.update(cx, |area, cx| area.set_value("Say which round settled this", window, cx));
            view.margin_send_new(&job, &name, true, window, cx);
        });
        redraw(cx);
        redraw(cx);
        let note = bounds_of(cx, Role::Button, "Note on \u{201c}Documents\u{201d}");
        cx.simulate_click(note.center(), Modifiers::default());
        redraw(cx);
        redraw(cx);
        let card = bounds_of(cx, Role::Dialog, "Comment thread");
        let cell = bounds_of(cx, Role::Cell, "Documents");
        assert!(card.left() > cell.right(), "the card stands clear of the cell: {card:?} beside {cell:?}");
        assert!((card.top() - note.top()).abs() < px(2.) && (card.right() - note.right()).abs() < px(2.), "its top and right edge where the note stood: {card:?} from {note:?}");
        assert!(card.size.width > note.size.width && card.size.height > note.size.height, "it grew left and down: {card:?} from {note:?}");
        assert!(drawn(cx, Role::TextInput, "Reply"), "its Reply is in it");
        assert!(view.update_in(cx, |view, window, cx| view.reader_of(JOB, &name).is_some_and(|held| held.margin.typing(window, cx))), "the caret is in its Reply");
        cx.simulate_keystrokes("escape");
        redraw(cx);
        assert!(!drawn(cx, Role::Dialog, "Comment thread"), "Esc folds it back");
        assert!(drawn(cx, Role::Button, "Note on \u{201c}Documents\u{201d}"), "into its note");
    }

    /// A note held on words at the foot of the view ran past it, cut off until he scrolled: the page scrolls so it is
    /// whole.
    #[gpui::test]
    fn a_note_held_on_words_at_the_foot_of_the_view_is_scrolled_into_it_whole(cx: &mut gpui::TestAppContext) {
        let (view, cx, page) = in_the_sheet(cx);
        page.update(cx, |page, cx| page.go_to(TABLE, cx));
        redraw(cx);
        // The first cell of a row the view's foot cuts off, scrolled to stand a line above the foot.
        let (key, words) = page.update(cx, |page, cx| {
            let foot = page.scroll.bounds().bottom();
            let (key, cell) = (0..)
                .map(|row| format!("{TABLE}#c{row}.0"))
                .map_while(|key| page.gutter.words.get(&key).map(|laid| (key, laid.get().0)))
                .find(|(_, cell)| cell.top() > foot - px(40.))
                .expect("a row under the view's foot");
            let offset = page.scroll.offset();
            page.scroll.set_offset(point(offset.x, offset.y - (cell.top() - (foot - px(40.)))));
            cx.notify();
            let words = page.plain.get(&key).map(|(_, words)| words.clone()).unwrap_or_default();
            (key, words)
        });
        redraw(cx);
        redraw(cx);
        let cell = page.read_with(cx, |page, _| page.gutter.words.get(&key).map(|laid| laid.get().0)).expect("the cell");
        let foot = page.read_with(cx, |page, _| page.scroll.bounds().bottom());
        assert!(cell.top() < foot && cell.top() > foot - px(80.), "the cell stands just above the foot: {cell:?} over {foot:?}");
        let (from, to) = (point(cell.left() + px(1.), cell.center().y), point(cell.right() - px(1.), cell.center().y));
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        redraw(cx);
        page.update(cx, |page, cx| page.comment_on_selection(cx));
        redraw(cx);
        let job = SharedString::from(JOB);
        let name = reader_id(RowKind::Document, PAGE);
        view.update_in(cx, |view, window, cx| {
            let area = view.reader_of(JOB, &name).and_then(|held| held.margin.new.as_ref()).map(|new| new.area.clone()).expect("the comment opened");
            area.update(cx, |area, cx| area.set_value("Say which round settled this", window, cx));
            view.margin_send_new(&job, &name, true, window, cx);
        });
        for _ in 0..4 {
            redraw(cx);
        }
        let note = bounds_of(cx, Role::Button, &format!("Note on \u{201c}{}\u{201d}", words.trim()));
        assert!(note.bottom() <= foot, "the note is whole in the view: {note:?} over a foot at {foot:?}");
    }

    /// He drags; he does not double press. A drag that started in a cell's padding selected words from the cells before
    /// it, so a drag from anywhere in a cell has to start on its words.
    #[gpui::test]
    fn a_drag_from_a_table_cells_padding_selects_the_words_it_covers(cx: &mut gpui::TestAppContext) {
        let (_, cx, page) = in_the_sheet(cx);
        page.update(cx, |page, cx| page.go_to(TABLE, cx));
        redraw(cx);
        // The last cell of a row whose Decision wraps, from the row's room above its words.
        const LATER: &str = "decision-table#c2.2";
        let cell = page.read_with(cx, |page, _| page.gutter.words.get(LATER).map(|laid| laid.get().0)).expect("the cell's words take notes");
        let words = page.read_with(cx, |page, _| page.plain.get(LATER).map(|(_, words)| words.clone())).expect("the cell's words");
        let (from, to) = (point(cell.left() + px(2.), cell.top() - px(6.)), point(cell.right() - px(1.), cell.center().y));
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        redraw(cx);
        let selected = page.read_with(cx, |page, _| page.selected.clone());
        assert_eq!(selected, Some((TABLE.to_string(), words)), "the drag selects the cell's words and no others");
    }

    /// A link in a text cell is pressable as a prose link is. A drag that starts on it still selects, and a press on the
    /// rest of the table opens nothing.
    #[gpui::test]
    fn a_link_in_a_table_cell_opens_as_a_prose_link_does(cx: &mut gpui::TestAppContext) {
        const WROTE: &str = "findings-job";
        const SAMPLE: &str = "check-bay.json";
        const LINK: &str = "runs-table#c2.1";
        const CODE: &str = "runs-table#c2.0";
        let (view, cx) = rooted_job(cx, "blocks-document", WROTE, size(px(2400.), px(1200.)), |_| {});
        view.update_in(cx, |view, window, cx| view.open_document(SAMPLE, window, cx));
        redraw(cx);
        redraw(cx);
        redraw(cx);
        let page = view.read_with(cx, |view, _| view.block_pages.get(Place::Tab, WROTE, SAMPLE)).expect("the tab draws the page from its blocks");
        page.update(cx, |page, cx| page.go_to("runs-table", cx));
        redraw(cx);
        let laid = |cx: &mut gpui::VisualTestContext, key: &str| page.read_with(cx, |page, _| page.gutter.words.get(key).map(|laid| laid.get().0)).expect("the cell's words were laid out");
        let (link, code) = (laid(cx, LINK), laid(cx, CODE));
        assert!(link.size.width > px(0.), "the link's cell was laid out: {link:?}");
        // The walk hovers it by the words it shows.
        assert!(drawn(cx, Role::Cell, "Plugin manifest"), "the cell is named by its visible words");
        // The cell beside it is code and no link: a press there opens nothing.
        cx.simulate_mouse_move(code.center(), None, Modifiers::default());
        cx.simulate_click(code.center(), Modifiers::default());
        redraw(cx);
        assert_eq!(cx.opened_url(), None, "a press on words that are no link opens nothing");
        // A drag that starts on the link selects its words and follows nothing.
        let (from, to) = (point(link.left() + px(2.), link.center().y), point(link.right() - px(2.), link.center().y));
        cx.simulate_mouse_move(from, None, Modifiers::default());
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        redraw(cx);
        assert_eq!(cx.opened_url(), None, "a drag from a link follows nothing");
        assert!(page.read_with(cx, |page, _| page.selected.is_some()), "and selects the words it covers");
        // A press on the link follows it, as a prose link does.
        cx.simulate_mouse_move(link.center(), None, Modifiers::default());
        cx.simulate_click(link.center(), Modifiers::default());
        redraw(cx);
        assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/plugin-manifest"));
    }

    /// The chart's readout stood over Comment and Request change once he pressed the chart: while the bar stands, no
    /// chart reads out under the pointer.
    #[gpui::test]
    fn the_charts_readout_hides_while_the_bar_stands_over_it(cx: &mut gpui::TestAppContext) {
        const WROTE: &str = "findings-job";
        const SAMPLE: &str = "check-bay.json";
        let (view, cx) = rooted_job(cx, "blocks-document", WROTE, size(px(2400.), px(1200.)), |_| {});
        view.update_in(cx, |view, window, cx| view.open_document(SAMPLE, window, cx));
        redraw(cx);
        redraw(cx);
        redraw(cx);
        let page = view.read_with(cx, |view, _| view.block_pages.get(Place::Tab, WROTE, SAMPLE)).expect("the tab draws the page from its blocks");
        page.update(cx, |page, cx| page.go_to("queue-chart", cx));
        redraw(cx);
        let chart = bounds_of(cx, Role::Image, "Chart");
        let (left, right) = (point(chart.center().x - px(80.), chart.center().y), point(chart.center().x + px(80.), chart.center().y));
        cx.simulate_mouse_move(left, None, Modifiers::default());
        redraw(cx);
        assert!(drawn(cx, Role::Tooltip, "Chart readout"), "the pointer reads the chart out");
        cx.simulate_click(chart.center(), Modifiers::default());
        redraw(cx);
        assert!(drawn(cx, Role::Toolbar, "Selected chart"), "the bar stands over it");
        cx.simulate_mouse_move(right, None, Modifiers::default());
        redraw(cx);
        assert!(!drawn(cx, Role::Tooltip, "Chart readout"), "and nothing reads out over the bar");
    }

    /// He asked for notes on rich sections, and a chart is one: a press on a chart takes it whole, and the note on it
    /// quotes nothing and stands level with the chart's top.
    #[gpui::test]
    fn a_press_on_a_chart_takes_a_note_on_the_whole_chart_level_with_its_top(cx: &mut gpui::TestAppContext) {
        // The Job that wrote it, and reads it in a tab.
        const WROTE: &str = "findings-job";
        const SAMPLE: &str = "check-bay.json";
        let (view, cx) = rooted_job(cx, "blocks-document", WROTE, size(px(2400.), px(1200.)), |_| {});
        view.update_in(cx, |view, window, cx| view.open_document(SAMPLE, window, cx));
        redraw(cx);
        redraw(cx);
        redraw(cx);
        let page = view.read_with(cx, |view, _| view.block_pages.get(Place::Tab, WROTE, SAMPLE)).expect("the tab draws the page from its blocks");
        page.update(cx, |page, cx| page.go_to("queue-chart", cx));
        redraw(cx);
        let chart = bounds_of(cx, Role::Image, "Chart");
        cx.simulate_click(chart.center(), Modifiers::default());
        redraw(cx);
        assert_eq!(page.read_with(cx, |page, _| page.selected.clone()), Some(("queue-chart".to_string(), String::new())), "the press takes the whole chart");
        assert!(drawn(cx, Role::Toolbar, "Selected chart"), "the bar stands over it");
        page.update(cx, |page, cx| page.comment_on_selection(cx));
        redraw(cx);
        let job = SharedString::from(WROTE);
        let name = reader_id(RowKind::Document, SAMPLE);
        view.update_in(cx, |view, window, cx| {
            let area = view.reader_of(WROTE, &name).and_then(|held| held.margin.new.as_ref()).map(|new| new.area.clone()).expect("the comment opened");
            area.update(cx, |area, cx| area.set_value("Mark the minute a car waits too long", window, cx));
            view.margin_send_new(&job, &name, true, window, cx);
        });
        redraw(cx);
        redraw(cx);
        let note = bounds_of(cx, Role::Button, "Note on the chart");
        let chart = bounds_of(cx, Role::Image, "Chart");
        assert!(note.left() > chart.right(), "the note stands in the gutter: {note:?} beside {chart:?}");
        assert!((note.top() - chart.top()).abs() < px(24.), "level with the chart's top: {note:?} beside {chart:?}");
    }
}
