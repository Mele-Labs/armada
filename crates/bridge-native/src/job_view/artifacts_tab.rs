//! The Artifacts tab, in the layout every list of the side pane shares (`side_list.rs`, picked 4 Dec 2026): each of the
//! Job's own sketches, drafts and pages as one row under where it stands, with the archived ones folded apart. Fleet's `get_job_artifacts` is the
//! list; the cards in the thread read the same list for their revision, who made it and whether it is folded away,
//! and a page's first screen (the card's well) is made here once, from the sealed page Fleet serves.
//!
//! The list is read again when the Job's thread, record or waiting items move, which is when Fleet says the Job
//! changed. With no Fleet, as on mock data, it is built from the thread's own cards.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use chrono::Local;
use gpui::{div, prelude::*, AnyElement, Context, RenderImage, Role, SharedString, Window};
use ipc::{ArtifactArchived, ArtifactBy, ArtifactForm, ArtifactRef, ArtifactRevision, ArtifactState, DraftHow, Instant, JobArtifact, SessionId, SessionRow, SketchHow, ThreadItem};

use super::band_card::{kind_look, Stand};
use super::rows::tip;
use super::side_list::{Glyph, Item, Mark, Tab};
/// The cursor's step along a list, which the For you and Q&A tabs take from here.
pub(super) use super::side_list::step;
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look, Token};

/// What a page's first screen is: asked for, drawn at a height in points, or one Fleet or the web view would not give.
pub(super) enum Picture {
    Asked,
    Ready(Arc<RenderImage>, f32),
    Failed,
}

/// One picture of a page: the revision, the width it is drawn at and the theme, so a resize or a theme change draws it again.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct PictureKey {
    pub job: String,
    pub page: String,
    pub revision: u32,
    pub width: u32,
    pub dark: bool,
}

/// The width a page is laid out at for its card, in CSS points: the width a page reads at, whatever the well's own.
const READING_WIDTH: f32 = 960.;

/// How much the page laid out at the reading width is scaled to fill a well `width` points across, so every line shows whole.
fn fit_scale(width: u32) -> f32 {
    width.max(1) as f32 / READING_WIDTH
}

/// How many first screens are made at once: a thread of twelve pages opens two web views, not twelve.
const MAKING: usize = 2;

/// What the Job view holds of its Jobs' artifacts.
#[derive(Default)]
pub(super) struct Artifacts {
    read: HashMap<String, Read>,
    pictures: HashMap<PictureKey, Picture>,
    waiting: VecDeque<PictureKey>,
    making: usize,
    /// What the mock Fleet folded away or restored here, by Job and artifact, since it keeps nothing.
    folded_here: HashMap<(String, String), bool>,
    /// What the mock Fleet was told he opened and edited here, by Job and artifact, since it keeps nothing: the newest
    /// revision he opened, and who wrote each revision kept here.
    seen_here: HashMap<(String, String), u32>,
    edits_here: HashMap<(String, String), Vec<ArtifactBy>>,
    /// What the mock Fleet keeps of the artifact of parts, since it keeps nothing: the artifact as it stands once he has answered
    /// parts of it, and every `answer_part` it was sent, in order.
    mock_parts: Vec<JobArtifact>,
    mock_posts: Vec<ipc::AnswerPart>,
    /// Every `mark_artifact_seen` the mock Fleet was sent, in order.
    mock_seen: Vec<ipc::MarkArtifactSeen>,
    /// His doc in each Job as the mock Fleet keeps it, since it keeps nothing (`blocks/doc.rs`).
    mock_docs: HashMap<String, JobArtifact>,
}

struct Read {
    /// What the list was read for: the thread's version and how much the record held, so a change of either reads again.
    stamp: (u64, usize, usize),
    /// None until the first answer, so the tab draws its shapes.
    rows: Option<Vec<JobArtifact>>,
}

/// A Job's artifacts as the mock Fleet would list them: the thread's own sketches, pages and drafts, newest first.
pub(super) fn mock_artifacts(items: &[ThreadItem]) -> Vec<JobArtifact> {
    let revisions = |count: u32, at: &Instant, form: ArtifactForm, by_last: ArtifactBy| -> Vec<ArtifactRevision> {
        (1..=count.max(1)).map(|number| ArtifactRevision { number, at: at.clone(), by: if number == count.max(1) { by_last } else { ArtifactBy::Agent }, form }).collect()
    };
    let state_of = |settled: Option<&ipc::CardSettled>, asked: bool| match settled {
        Some(settled) if settled.how == SketchHow::Approved => ArtifactState::Approved,
        Some(_) => ArtifactState::SentBack,
        None if asked => ArtifactState::Asking,
        None => ArtifactState::Reading,
    };
    let mut out: Vec<JobArtifact> = Vec::new();
    let mut put = |one: JobArtifact| {
        out.retain(|held| held.id != one.id);
        out.push(one);
    };
    for item in items {
        match item {
            ThreadItem::Sketch(card) if !card.replaced => {
                let state = if card.withdrawn { ArtifactState::Withdrawn } else { state_of(card.settled.as_ref(), card.asked) };
                put(JobArtifact {
                    id: card.sketch.clone(),
                    title: card.title.clone(),
                    form: ArtifactForm::Sketch,
                    revisions: revisions(card.revisions.len() as u32, &card.at, ArtifactForm::Sketch, ArtifactBy::Agent),
                    state,
                    words: card.settled.as_ref().and_then(|settled| settled.words.clone()),
                    item: (state == ArtifactState::Asking).then(|| card.sketch.clone()),
                    in_plan: None,
                    archived: None,
                    for_line: card.for_line.clone(),
                    presses: Vec::new(),
                    votes: Vec::new(),
                    seen: None,
                    parts: Vec::new(),
                });
            }
            ThreadItem::Document(card) => {
                let state = state_of(card.settled.as_ref(), card.asked);
                put(JobArtifact {
                    id: card.page.clone(),
                    title: card.title.clone(),
                    form: ArtifactForm::Page,
                    revisions: revisions(card.revision, &card.at, ArtifactForm::Page, ArtifactBy::Agent),
                    state,
                    words: card.settled.as_ref().and_then(|settled| settled.words.clone()),
                    item: (state == ArtifactState::Asking).then(|| format!("document:{}", card.page)),
                    in_plan: None,
                    archived: None,
                    for_line: card.for_line.clone(),
                    presses: Vec::new(),
                    votes: Vec::new(),
                    seen: None,
                    parts: Vec::new(),
                });
            }
            ThreadItem::Row { row: SessionRow::Draft { id, at, title, settled, change: None, for_line, before, .. } } => {
                let (state, words, mine) = match settled.as_ref().map(|settled| (settled.how, settled.words.clone())) {
                    Some((DraftHow::Approved, _)) => (ArtifactState::Approved, None, false),
                    Some((DraftHow::Fixed, words)) => (ArtifactState::Approved, words, true),
                    Some((DraftHow::SentBack, words)) => (ArtifactState::SentBack, words, false),
                    Some((DraftHow::Withdrawn, words)) => (ArtifactState::Dismissed, words, false),
                    None => (ArtifactState::Asking, None, false),
                };
                put(JobArtifact {
                    id: format!("draft:{title}"),
                    title: title.clone(),
                    form: ArtifactForm::Draft,
                    revisions: revisions(if mine || before.is_some() { 2 } else { 1 }, at, ArtifactForm::Draft, if mine { ArtifactBy::Owner } else { ArtifactBy::Agent }),
                    state,
                    words,
                    item: (state == ArtifactState::Asking).then(|| format!("draft:{id}")),
                    in_plan: None,
                    archived: None,
                    for_line: for_line.clone(),
                    presses: Vec::new(),
                    votes: Vec::new(),
                    seen: before.is_some().then_some(1),
                    parts: Vec::new(),
                });
            }
            _ => {}
        }
    }
    out.sort_by(|a, b| b.revisions.last().map(|r| &r.at).cmp(&a.revisions.last().map(|r| &r.at)));
    out
}

/// One of the Job's graphs as the tab lists it: Fleet's card, and when the thread last showed it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct GraphRow {
    pub id: String,
    pub title: String,
    pub live: bool,
    pub at: Option<Instant>,
}

impl GraphRow {
    /// The row's key among the tab's, for its cursor: no artifact id starts so.
    pub fn key(&self) -> String {
        format!("graph:{}", self.id)
    }
}

/// One link the tab lists under Armada's own rows.
pub(super) struct LinkRow {
    pub url: String,
    /// The site an external artifact is on, as Fleet named it.
    pub site: Option<String>,
    pub by_you: bool,
    pub since: Instant,
    /// Whether it is a Claude artifact.
    pub claude: bool,
}

impl LinkRow {
    /// The row's key among the tab's, for its cursor: no artifact id starts so.
    pub fn key(&self) -> String {
        format!("link:{}", self.url)
    }
}

/// The Job's links in the tab's sections, each newest first: Claude artifacts, external ones, then every other link. A section
/// with none is left out. Fleet says what each points at (`place`); a link it says nothing of is a plain one.
pub(super) fn link_sections(attachments: &[ipc::Attachment]) -> Vec<(&'static str, Vec<LinkRow>)> {
    let (mut claude, mut external, mut plain) = (Vec::new(), Vec::new(), Vec::new());
    for one in attachments.iter().filter(|one| one.kind == "link").rev() {
        let place = one.detail.get("place").map(String::as_str);
        let row = LinkRow { url: one.target.clone(), site: one.detail.get("site").cloned(), by_you: one.detail.get("by").is_some_and(|by| by == "you"), since: one.since.clone(), claude: place == Some("claude") };
        match place {
            Some("claude") => claude.push(row),
            Some("external") => external.push(row),
            _ => plain.push(row),
        }
    }
    [("Claude", claude), ("External", external), ("Links", plain)].into_iter().filter(|(_, rows)| !rows.is_empty()).collect()
}

/// The chip besides All that lets an artifact through.
fn chip_of(form: ArtifactForm) -> usize {
    match form {
        ArtifactForm::Page | ArtifactForm::Doc => 1,
        ArtifactForm::Sketch => 2,
        ArtifactForm::Draft => 3,
    }
}

/// The hue a kind's glyph wears in the list: a page the awaiting-review hue, a sketch the accent, a draft the running hue.
fn kind_hue(form: ArtifactForm) -> Token {
    match form {
        ArtifactForm::Page => token::STATUS_AWAITING_REVIEW,
        ArtifactForm::Sketch => token::ACCENT,
        ArtifactForm::Draft => token::STATUS_RUNNING,
        ArtifactForm::Doc => token::YOU,
    }
}

/// The tab's rows: each artifact under where it stands, the graphs among the ones to read, the archived apart, then the
/// links under Claude, External and Links. Each group newest first.
pub(super) fn artifact_items(rows: &[JobArtifact], graphs: &[GraphRow], links: Vec<(&'static str, Vec<LinkRow>)>) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::new();
    for one in rows {
        let (glyph, _, word) = kind_look(one.form);
        let stand = Stand::of(one.state);
        let group = match (one.archived.is_some(), one.state) {
            (true, _) => 3,
            (false, ArtifactState::Asking) => 0,
            (false, ArtifactState::Approved) => 2,
            (false, _) => 1,
        };
        let line = one.for_line.as_ref().and_then(|line| line.text.clone()).filter(|text| !text.trim().is_empty());
        let text = [line.clone(), one.words.clone()].into_iter().flatten().collect::<Vec<_>>().join("\n");
        out.push(Item {
            key: one.id.clone(),
            group,
            chip: chip_of(one.form),
            title: one.title.clone(),
            tooltip: line.or_else(|| one.words.clone()),
            card: None,
            text,
            at: one.revisions.last().map(|last| last.at.clone()),
            glyph: Glyph { icon: glyph, hue: kind_hue(one.form), sunken: false, said: format!("{word}, {}", stand.word().to_lowercase()) },
            number: None,
            // An archived artifact asks nothing of him, whatever it stood at.
            mark: match (group, one.state) {
                (0, _) => Some(Mark::Asks),
                (_, ArtifactState::Approved) => Some(Mark::Approved),
                _ => None,
            },
            name: format!("Open {} {}", word.to_lowercase(), one.title),
        });
    }
    for graph in graphs {
        out.push(Item {
            key: graph.key(),
            group: 1,
            chip: 0,
            title: graph.title.clone(),
            text: String::new(),
            tooltip: None,
            card: None,
            at: graph.at.clone(),
            glyph: Glyph { icon: "chart-line", hue: if graph.live { token::STATUS_RUNNING } else { token::STATUS_NOT_STARTED }, sunken: !graph.live, said: if graph.live { "Graph, live".into() } else { "Graph, ended".into() } },
            number: None,
            mark: None,
            name: format!("Open graph {}", graph.title),
        });
    }
    for (label, links) in links {
        let group = match label {
            "Claude" => 4,
            "External" => 5,
            _ => 6,
        };
        for link in links {
            let title = super::ledger::link_title(&link.url);
            let (icon, hue, said) = if link.claude {
                ("sparkles", token::STATUS_HANDED_IN, "Claude artifact")
            } else if link.site.is_some() {
                ("external-link", token::TOOL_LOOK, "External artifact")
            } else {
                ("link", token::ACCENT, "Link")
            };
            let by = [link.site.clone(), Some(if link.by_you { "You" } else { "Agent" }.to_string())].into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ");
            out.push(Item {
                key: link.key(),
                group,
                chip: 0,
                name: format!("Open {title}"),
                title,
                text: format!("{} {by}", link.url),
                tooltip: Some(link.url.clone()),
                card: None,
                at: Some(link.since.clone()),
                glyph: Glyph { icon, hue, sunken: false, said: format!("{said}, {by}") },
                number: None,
                mark: None,
            });
        }
    }
    // Stable, so a group keeps Fleet's order for rows of the same moment; one with no time goes last.
    out.sort_by(|a, b| b.at.cmp(&a.at));
    out
}


impl JobView {
    /// The artifact of Job `job` by its id, as Fleet last listed it.
    pub(super) fn artifact_of(&self, job: &str, id: &str) -> Option<&JobArtifact> {
        self.artifacts.read.get(job)?.rows.as_ref()?.iter().find(|one| one.id == id)
    }

    /// Every artifact of Job `job` as Fleet last listed them, newest first; none until the first answer.
    pub(super) fn artifact_rows(&self, job: &str) -> &[JobArtifact] {
        self.artifacts.read.get(job).and_then(|read| read.rows.as_deref()).unwrap_or_default()
    }

    /// Job `job`'s graphs as the Graphs tab holds them, each with when the thread last showed it.
    pub(super) fn graph_rows(&self, job: &str, cx: &gpui::App) -> Vec<GraphRow> {
        let items = self.thread(job, cx).map(|held| held.items.as_slice()).unwrap_or_default();
        let shown_at = |id: &str| {
            items.iter().rev().find_map(|item| match item {
                ThreadItem::Graph(graph) if graph.graph == id => Some(graph.at.clone()),
                _ => None,
            })
        };
        crate::graph::feeds::of_job(job, cx).iter().map(|card| GraphRow { id: card.id.clone(), title: card.title.clone(), live: card.live, at: shown_at(&card.id) }).collect()
    }

    /// A held artifact to change in place, for a test that needs one unlike the mock's.
    #[cfg(test)]
    pub(super) fn artifact_mut(&mut self, job: &str, id: &str) -> Option<&mut JobArtifact> {
        self.artifacts.read.get_mut(job)?.rows.as_mut()?.iter_mut().find(|one| one.id == id)
    }

    /// The artifact a waiting item of Job `job` names, from the item as Fleet kept it: the id of one of the Job's artifacts.
    pub(super) fn row_artifact(&self, job: &str, item: &str, cx: &gpui::App) -> Option<String> {
        self.record(job, cx)?.waiting_for.iter().find(|one| one.id == item)?.artifact.clone()
    }

    /// Whether Fleet has listed Job `job`'s artifacts and `artifact` is not among them: it no longer holds it. Until the list
    /// is read nothing is said to be gone.
    pub(super) fn artifact_gone(&self, job: &str, artifact: &str) -> bool {
        // A card is held by the thread, and its row says whether it is there: Fleet lifts the item with the card.
        if super::ready_card::is_card(artifact) {
            return false;
        }
        self.artifacts.read.get(job).is_some_and(|read| read.rows.as_ref().is_some_and(|rows| rows.iter().all(|one| one.id != artifact)))
    }

    /// The words of a Needs you row whose press keeps its own act: a press on them opens the artifact the item names. A tab stop
    /// that Enter presses, named for the artifact.
    pub(super) fn artifact_words(&self, job: &str, artifact: &str, text: String, truncate: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let title = self.artifact_of(job, artifact).map_or_else(|| artifact.to_string(), |one| one.title.clone());
        let named = artifact.to_string();
        labelled(
            div()
                .id(SharedString::from(format!("needs-artifact:{artifact}")))
                .flex_1()
                .min_w_0()
                .rounded(look.length(token::RADIUS_SM))
                .cursor_pointer()
                .tab_index(0)
                .focus_visible(|style| style.border_1().border_color(look.color(token::ACCENT)))
                .hover(|style| style.text_color(look.color(token::ACCENT)))
                .tooltip(tip(format!("Open {title}")))
                .when(truncate, |words| words.truncate())
                .child(SharedString::from(text))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.open_named(&named, window, cx);
                })),
            Role::Button,
            format!("Open {title}"),
        )
        .into_any_element()
    }

    /// Open the artifact of the shown Job where it is read, as every press that names one does: the Artifacts tab's row, a card's
    /// Open, a Needs you item and a folded line. Returns whether the Job holds it: one it no longer holds opens nothing.
    pub(super) fn open_named(&mut self, artifact: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(job) = self.shown.clone() else { return false };
        self.review_from = window.focused(cx);
        // A Ready to try card is no artifact of the Job: its id names the card in the thread (`try:<branch>@<tip>`).
        if super::ready_card::is_card(artifact) {
            let held = self.open_ready_review(&job, artifact, window, cx);
            // The panel shut the Needs you panel as it opened and holds the keys; a build opened in the thread does not.
            if held && !self.review_open() {
                self.set_needs(false, None, window, cx);
            }
            return held;
        }
        if self.artifact_of(&job, artifact).is_none() {
            return false;
        }
        self.set_needs(false, None, window, cx);
        self.open_artifact(&job, artifact, window, cx);
        cx.notify();
        true
    }

    /// Every artifact of Job `job`, as Fleet last listed them.
    pub(super) fn artifacts_of(&self, job: &str) -> Vec<&JobArtifact> {
        self.artifacts.read.get(job).and_then(|read| read.rows.as_ref()).map(|rows| rows.iter().collect()).unwrap_or_default()
    }

    /// Fleet lists artifact `artifact` of Job `job` as archived.
    #[cfg(test)]
    pub(super) fn mock_archived(&mut self, job: &str, artifact: &str, archived: ipc::ArtifactArchived) {
        let rows = self.artifacts.read.get_mut(job).and_then(|read| read.rows.as_mut());
        for one in rows.into_iter().flatten().filter(|one| one.id == artifact) {
            one.archived = Some(archived.clone());
        }
    }

    /// Every `answer_part` the mock Fleet was sent, oldest first.
    #[cfg(test)]
    pub(super) fn mock_part_posts(&self) -> &[ipc::AnswerPart] {
        &self.artifacts.mock_posts
    }

    /// Mock data: Fleet takes the answer to a part as it does, in its own words where it refuses, and lists the artifact again.
    pub(super) fn mock_part_answered(&mut self, job: &SharedString, body: Result<String, String>, cx: &mut Context<Self>) -> Result<(), String> {
        let said = body.and_then(|body| ipc::decode::<ipc::AnswerPart>("AnswerPart", body.as_bytes()).map_err(|why| why.to_string()))?;
        self.artifacts.mock_posts.push(said.clone());
        let mut kept = self.artifacts.mock_parts.iter().find(|one| one.id == said.artifact).cloned().ok_or_else(|| "the mock Fleet holds no such artifact of parts".to_string())?;
        crate::mock_parts::apply(&mut kept, &said)?;
        // A Job that is sent a part back draws it again, as the next revision, which asks.
        if crate::mock_parts::folds() && kept.state == ArtifactState::SentBack {
            crate::mock_parts::redraw(&mut kept, Instant::carried(Local::now().to_rfc3339()));
        }
        self.mock_parts_kept(job, kept, cx);
        Ok(())
    }

    /// Mock data: Fleet keeps a press on a buttons part and lists the artifact again.
    pub(super) fn mock_part_pressed(&mut self, job: &SharedString, body: Result<String, String>, cx: &mut Context<Self>) {
        let Ok(pressed) = body.map_err(|_| ()).and_then(|body| ipc::decode::<ipc::PressPageAction>("PressPageAction", body.as_bytes()).map_err(|_| ())) else { return };
        let Some(mut kept) = self.artifacts.mock_parts.iter().find(|one| one.id == pressed.artifact).cloned() else { return };
        let Some(action) = kept.parts.iter().find_map(|part| match &part.content {
            ipc::PartContent::Buttons { actions } => actions.iter().find(|action| action.id == pressed.action).cloned(),
            _ => None,
        }) else {
            return;
        };
        kept.presses.push(ipc::PagePress { revision: pressed.revision, action: action.id, item: action.item, act: action.act, at: Instant::carried(Local::now().to_rfc3339()), did: ipc::PressDid::Sent });
        self.mock_parts_kept(job, kept, cx);
    }

    /// The mock Fleet lists artifact `artifact` of the shown Job again, changed by `tune`.
    #[cfg(test)]
    pub(super) fn mock_parts_tuned(&mut self, artifact: &str, tune: impl FnOnce(&mut JobArtifact), cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let Some(mut kept) = self.artifact_of(&job, artifact).cloned() else { return };
        tune(&mut kept);
        self.mock_parts_kept(&job, kept, cx);
    }

    /// The Job's artifacts as the page holds them now, None before Fleet's first answer.
    pub(super) fn artifacts_read(&self, job: &str) -> Option<&Vec<JobArtifact>> {
        self.artifacts.read.get(job).and_then(|read| read.rows.as_ref())
    }

    /// The Job's artifacts are `rows` now. Only `land_artifacts` (`typing.rs`) puts them, so a list held while he types stays held.
    pub(super) fn put_artifact_rows(&mut self, job: &str, rows: Vec<JobArtifact>) {
        if let Some(read) = self.artifacts.read.get_mut(job) {
            read.rows = Some(rows);
        }
    }

    /// His doc as Fleet answered it, or as the mock Fleet keeps it: listed with the Job's artifacts at once.
    pub(super) fn doc_artifact_kept(&mut self, job: &SharedString, kept: JobArtifact, cx: &mut Context<Self>) {
        if self.fleet.is_none() {
            self.artifacts.mock_docs.insert(job.to_string(), kept.clone());
        }
        if let Some(mut rows) = self.artifacts_listed(job) {
            match rows.iter_mut().find(|one| one.id == kept.id) {
                Some(one) => *one = kept,
                None => rows.insert(0, kept),
            }
            self.land_artifacts(job, rows);
        }
        self.offer_artifacts(job, cx);
    }

    pub(super) fn mock_parts_kept(&mut self, job: &SharedString, kept: JobArtifact, cx: &mut Context<Self>) {
        if let Some(mut rows) = self.artifacts_listed(job) {
            match rows.iter_mut().find(|one| one.id == kept.id) {
                Some(one) => *one = kept.clone(),
                None => rows.insert(0, kept.clone()),
            }
            self.land_artifacts(job, rows);
        }
        match self.artifacts.mock_parts.iter_mut().find(|one| one.id == kept.id) {
            Some(one) => *one = kept,
            None => self.artifacts.mock_parts.push(kept),
        }
        // As Fleet's list arriving: the cards are placed again, since a new revision is a card of its own.
        self.parts_arrived(job, cx);
        self.parts_redrawn(job, cx);
    }

    /// A page's first screen, as it stands.
    pub(super) fn picture_of(&self, key: &PictureKey) -> Option<&Picture> {
        self.artifacts.pictures.get(key)
    }

    /// Read the shown Job's list where its thread or record moved. Called as the view draws, never from a row.
    pub(super) fn sync_artifacts(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let Some(version) = self.thread(id, cx).map(|held| held.version) else { return };
        // A Designs row on a feature's page asked for one of this Job's artifacts: it opens once the list holds it, as its row here opens it.
        if let Some(asked) = crate::features::artifact_link::peek(cx).filter(|asked| asked.job == id.as_ref() && self.artifact_of(&asked.job, &asked.artifact).is_some()) {
            crate::features::artifact_link::take(cx);
            cx.defer_in(window, move |this, window, cx| {
                this.open_named(&asked.artifact, window, cx);
            });
        }
        let record = self.record(id, cx).map(|record| (record.attachments.len(), record.waiting_for.len())).unwrap_or_default();
        let stamp = (version, record.0, record.1);
        if self.artifacts.read.get(id.as_ref()).is_some_and(|read| read.stamp == stamp) {
            return;
        }
        let rows = self.artifacts.read.get(id.as_ref()).and_then(|read| read.rows.clone());
        self.artifacts.read.insert(id.to_string(), Read { stamp, rows });
        self.read_artifacts(id, window, cx);
    }

    fn read_artifacts(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if self.fleet.is_none() {
            let mut rows = self.thread(id, cx).map(|held| mock_artifacts(&held.items)).unwrap_or_default();
            if id.as_ref() == crate::mock_parts::holder() {
                if let Some(initial) = crate::mock_parts::initial() {
                    if self.artifacts.mock_parts.is_empty() {
                        self.artifacts.mock_parts = initial;
                        // What he said of an older revision before this run, which the mock Fleet cannot say.
                        for (artifact, revision, note) in crate::mock_parts::earlier_verdicts() {
                            let verdict = super::parts_fold::Verdict { stand: Stand::SentBack, word: Stand::SentBack.word().into(), note: Some(note.into()) };
                            self.keep_verdict(id, artifact, revision, &verdict, cx);
                        }
                    }
                    for (at, kept) in self.artifacts.mock_parts.iter().enumerate() {
                        rows.retain(|one| one.id != kept.id);
                        rows.insert(at.min(rows.len()), kept.clone());
                    }
                }
            }
            rows.extend(self.artifacts.mock_docs.get(id.as_ref()).cloned());
            for one in &mut rows {
                match self.artifacts.folded_here.get(&(id.to_string(), one.id.clone())) {
                    Some(true) => one.archived = Some(ArtifactArchived { by: ArtifactBy::Owner, at: Instant::carried(Local::now().to_rfc3339()) }),
                    Some(false) => one.archived = None,
                    None => {}
                }
                let key = (id.to_string(), one.id.clone());
                for by in self.artifacts.edits_here.get(&key).cloned().unwrap_or_default() {
                    let number = one.revisions.last().map_or(1, |last| last.number) + 1;
                    let at = Instant::carried(Local::now().to_rfc3339());
                    one.revisions.push(ipc::ArtifactRevision { number, at, by, form: one.form });
                }
                one.seen = self.artifacts.seen_here.get(&key).copied().or(one.seen);
            }
            self.land_artifacts(id, rows);
            self.parts_arrived(id, cx);
            self.offer_artifacts(id, cx);
            return;
        }
        let (job, path) = (id.to_string(), format!("/sessions/artifacts?session_id={}", super::wire::encoded(id)));
        self.get(
            path,
            window,
            cx,
            Box::new(move |this, answer, _, cx| {
                // A refusal leaves what the tab held; the next change reads again.
                if let Some(rows) = answer.ok().and_then(|bytes| ipc::decode::<Vec<JobArtifact>>("Job artifacts", &bytes).ok()) {
                    this.land_artifacts(&job, rows);
                    let job = SharedString::from(job.clone());
                    this.parts_arrived(&job, cx);
                    this.offer_artifacts(&job, cx);
                    cx.notify();
                }
            }),
        );
    }

    /// The Job's first artifact puts its Artifacts tab beside Now, behind, once (his ask of 15 Nov 2026). It waits for the
    /// store's answer, so a layout kept from an earlier run is not lost to it.
    pub(super) fn offer_artifacts(&mut self, job: &SharedString, cx: &mut Context<Self>) {
        let any = self.artifacts.read.get(job.as_ref()).and_then(|read| read.rows.as_ref()).is_some_and(|rows| !rows.is_empty())
            || self.record(job, cx).is_some_and(|record| record.attachments.iter().any(|one| one.kind == "link"));
        if any && self.panes_answered(job) {
            self.look_in(job, |was| super::panes_place::offer_beside_now(was, "artifacts"), cx);
        }
    }

    /// An artifact he folded away or restored here is drawn so at once, before Fleet's list says it.
    pub(super) fn archived_here(&mut self, job: &str, artifact: &str, on: bool) {
        self.artifacts.folded_here.insert((job.to_string(), artifact.to_string()), on);
        if let Some(one) = self.artifacts.read.get_mut(job).and_then(|read| read.rows.as_mut()).and_then(|rows| rows.iter_mut().find(|one| one.id == artifact)) {
            one.archived = on.then(|| ArtifactArchived { by: ArtifactBy::Owner, at: Instant::carried(Local::now().to_rfc3339()) });
        }
    }

    /// He opened this revision, on mock data: it is the newest he has opened from here on, an older one moving nothing.
    pub(super) fn seen_here(&mut self, job: &str, artifact: &str, revision: u32) {
        let kept = self.artifacts.seen_here.entry((job.to_string(), artifact.to_string())).or_default();
        *kept = (*kept).max(revision);
        let kept = *kept;
        if let Some(one) = self.artifacts.read.get_mut(job).and_then(|read| read.rows.as_mut()).and_then(|rows| rows.iter_mut().find(|one| one.id == artifact)) {
            one.seen = Some(kept);
        }
    }

    /// The mock Fleet takes that he opened a revision: it keeps the post, and the revision is seen as Fleet would keep it.
    pub(super) fn artifacts_seen_post(&mut self, job: &str, artifact: &str, revision: u32) {
        self.artifacts.mock_seen.push(ipc::MarkArtifactSeen { session_id: SessionId::carried(job.to_string()), artifact: artifact.to_string(), revision });
        self.seen_here(job, artifact, revision);
    }

    /// Every `mark_artifact_seen` the mock Fleet was sent, oldest first.
    #[cfg(test)]
    pub(super) fn mock_seen_posts(&self) -> &[ipc::MarkArtifactSeen] {
        &self.artifacts.mock_seen
    }

    /// He saved an edit, on mock data: one more revision, his.
    pub(super) fn edited_here(&mut self, job: &str, artifact: &str) {
        self.revised_here(job, artifact, ArtifactBy::Owner);
    }

    /// One more revision on mock data, written by `by`: an Accept in the margin writes one the wire does not call his.
    pub(super) fn revised_here(&mut self, job: &str, artifact: &str, by: ArtifactBy) {
        self.artifacts.edits_here.entry((job.to_string(), artifact.to_string())).or_default().push(by);
        // The list already read takes it at once, as a re-read would.
        if let Some(one) = self.artifacts.read.get_mut(job).and_then(|read| read.rows.as_mut()).and_then(|rows| rows.iter_mut().find(|one| one.id == artifact)) {
            let number = one.revisions.last().map_or(1, |last| last.number) + 1;
            one.revisions.push(ipc::ArtifactRevision { number, at: Instant::carried(Local::now().to_rfc3339()), by, form: one.form });
        }
    }

    // ---- a page's first screen ------------------------------------------------------------

    /// The first screen of a card the thread drew: asked for once, off the draw, by a canvas that notices it was not there.
    pub(super) fn asking_picture(&self, key: &PictureKey, shape: AnyElement, cx: &Context<Self>) -> AnyElement {
        let (me, want) = (cx.entity().downgrade(), key.clone());
        div()
            .relative()
            .child(shape)
            .child(
                gpui::canvas(
                    move |_, window, cx| {
                        let (me, want) = (me.clone(), want.clone());
                        window.defer(cx, move |window, cx| {
                            let _ = me.update(cx, |this, cx| this.want_picture(want, window, cx));
                        });
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .into_any_element()
    }

    fn want_picture(&mut self, key: PictureKey, window: &mut Window, cx: &mut Context<Self>) {
        if self.artifacts.pictures.contains_key(&key) {
            return;
        }
        // A document written as blocks has no web page to take a picture of, and Fleet refuses to seal one.
        if ipc::blocks::is_block_document(&key.page) {
            self.artifacts.pictures.insert(key, Picture::Failed);
            cx.notify();
            return;
        }
        self.artifacts.pictures.insert(key.clone(), Picture::Asked);
        self.artifacts.waiting.push_back(key);
        self.make_pictures(window, cx);
    }

    /// Start the pictures that wait, while fewer than two are being made.
    fn make_pictures(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        while self.artifacts.making < MAKING {
            let Some(key) = self.artifacts.waiting.pop_front() else { return };
            self.artifacts.making += 1;
            self.make_picture(key, window, cx);
        }
    }

    fn make_picture(&mut self, key: PictureKey, window: &mut Window, cx: &mut Context<Self>) {
        if self.fleet.is_none() {
            let html = crate::mock::sealed_page(&key.page, key.revision, &[], &[]);
            self.paint_picture(key, html, window, cx);
            return;
        }
        let path = format!("/sessions/artifacts/page?session_id={}&artifact={}&revision={}", super::wire::encoded(&key.job), super::wire::encoded(&key.page), key.revision);
        self.get(
            path,
            window,
            cx,
            Box::new(move |this, answer, window, cx| {
                let html = answer.and_then(|bytes| String::from_utf8(bytes).map_err(|_| "Fleet's page is not text".to_string()));
                this.paint_picture(key, html, window, cx);
            }),
        );
    }

    /// The sealed page drawn once by the web view the app lends, which runs none of its script. It is laid out at the reading
    /// width and the whole picture is scaled to the card's width, so the well shows the first screen small and whole.
    fn paint_picture(&mut self, key: PictureKey, html: Result<String, String>, window: &mut Window, cx: &mut Context<Self>) {
        use crate::scene::mock_view::Appearance;
        let painter = crate::scene::mock_view::painter(cx);
        let (Ok(html), Some(painter)) = (html, painter) else {
            self.picture_made(key, Err(String::new()), window, cx);
            return;
        };
        let appearance = if key.dark { Appearance::Dark } else { Appearance::Light };
        let fit = fit_scale(key.width);
        let task = painter(html, READING_WIDTH, window.scale_factor() * fit, appearance, cx);
        cx.spawn_in(window, async move |this, cx| {
            // The picture's height comes in points at the reading width; it is drawn at the well's.
            let made = task.await.map(|(image, height, parts)| (image, height * fit, parts));
            let _ = this.update_in(cx, |this, window, cx| this.picture_made(key, made, window, cx));
        })
        .detach();
    }

    fn picture_made(&mut self, key: PictureKey, made: Result<crate::scene::mock_view::Picture, String>, window: &mut Window, cx: &mut Context<Self>) {
        self.artifacts.making = self.artifacts.making.saturating_sub(1);
        // Older revisions, and another width or theme of this one, are let go. A newer revision stays when an older one comes
        // after it, as a card still showing the older would otherwise ask again and push the newer out without end.
        let gone: Vec<PictureKey> = self.artifacts.pictures.keys().filter(|held| held.job == key.job && held.page == key.page && held.revision <= key.revision).cloned().collect();
        for gone in gone {
            if let Some(Picture::Ready(image, _)) = self.artifacts.pictures.remove(&gone) {
                crate::web::let_go(image, cx);
            }
        }
        self.artifacts.pictures.insert(key, made.map_or(Picture::Failed, |(image, height, _)| Picture::Ready(image, height)));
        self.pages.values().for_each(|page| page.list.remeasure());
        cx.notify();
        self.make_pictures(window, cx);
    }

    // ---- the tab -------------------------------------------------------------------------

    /// The Artifacts tab, in the lists' shared layout: Armada's own under Asks you, Reading and Approved, the graphs among
    /// the ones to read, the archived folded apart, then the Job's links. The bottle while the Job has none of any.
    pub(super) fn pane_artifacts(&self, id: &SharedString, look: &Look, window: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        self.pages.get(id)?;
        let Some(rows) = self.artifacts.read.get(id.as_ref()) else { return None };
        let Some(rows) = rows.rows.as_ref() else { return Some(self.artifact_shapes(look)) };
        let graphs = self.graph_rows(id, cx);
        let links = self.record(id, cx).map(|record| link_sections(&record.attachments)).unwrap_or_default();
        if rows.is_empty() && graphs.is_empty() && links.is_empty() {
            // Read, and none: the message in a bottle, with no words.
            return Some(crate::job_parts::empty_places::empty_place(look, crate::job_parts::empty_places::Scene::Bottle));
        }
        let items = artifact_items(rows, &graphs, links);
        let now = Local::now();
        let draw = |item: &Item, on: bool| {
            let (job, key) = (id.to_string(), item.key.clone());
            let row = self.side_row(Tab::Artifacts, item, on, None, None, now, look).on_click(cx.listener(move |this, _, window, cx| {
                this.list_pressed(&job, Tab::Artifacts, &key, window, cx);
                this.open_artifact_row(&job, &key, window, cx);
            }));
            labelled(row, Role::Button, item.name.clone()).into_any_element()
        };
        self.side_list(id, Tab::Artifacts, &items, &draw, look, window, cx)
    }

    /// A row's key opened: a link in the browser, a graph at the top of the Graphs tab, an artifact where it is read.
    pub(super) fn open_artifact_row(&mut self, job: &str, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(url) = key.strip_prefix("link:") {
            cx.open_url(url);
        } else if let Some(graph) = key.strip_prefix("graph:") {
            self.open_graph(graph, window, cx);
        } else {
            self.open_artifact(job, key, window, cx);
        }
    }

    /// The tab's shapes while Fleet has not answered.
    fn artifact_shapes(&self, look: &Look) -> AnyElement {
        use gpui::AnimationExt as _;
        let bar = |width: f32| div().h(look.length(token::SPACE_3)).w(gpui::relative(width)).rounded(look.length(token::RADIUS_SM)).bg(look.color(token::FG_DEFAULT).opacity(0.07));
        labelled(
            div().id("artifacts-loading").w_full().p(look.length(token::SPACE_4)).child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(look.length(token::SPACE_3))
                    .child(bar(0.5))
                    .child(bar(0.9))
                    .child(bar(0.7))
                    .with_animation(
                        "artifacts-loading-pulse",
                        gpui::Animation::new(look.duration(token::DURATION_PULSE)).repeat().with_easing(gpui::pulsating_between(0.5, 1.)),
                        |shapes, at| shapes.opacity(at),
                    ),
            ),
            Role::Status,
            "Loading",
        )
        .into_any_element()
    }

    /// Every artifact is read whole in its own tab. One that holds parts opens in the artifact's tab, with every part answerable
    /// and its drawing large; a page opens in its tab, a draft in its tab, and a sketch large over the window, where it zooms.
    pub(super) fn open_artifact(&mut self, job: &str, artifact: &str, window: &mut Window, cx: &mut Context<Self>) {
        if super::ready_card::is_card(artifact) {
            self.open_ready_review(job, artifact, window, cx);
            return;
        }
        let Some(one) = self.artifact_of(job, artifact).cloned() else { return };
        // His doc is his to write, never to review: it opens in its tab, where he writes it.
        if one.form == ArtifactForm::Doc {
            self.open_doc_tab(window, cx);
            return;
        }
        if !one.parts.is_empty() {
            self.open_artifact_tab(&one.id, window, cx);
            return;
        }
        // A sketch or draft that still asks opens in the review sheet on its ask, as a page and parts do; one that only informs
        // is read where it always was.
        if matches!(one.form, ArtifactForm::Draft | ArtifactForm::Sketch) && self.shown.as_deref() == Some(job) {
            if let Some(item) = self.asking_item(job, artifact, cx) {
                self.open_ask(&item, window, cx);
                return;
            }
        }
        match one.form {
            ArtifactForm::Page => self.open_document(&one.id, window, cx),
            ArtifactForm::Doc => {}
            ArtifactForm::Draft => {
                let row = self.thread(job, cx).and_then(|held| {
                    held.items.iter().rev().find_map(|item| match item {
                        ThreadItem::Row { row: SessionRow::Draft { id, title, .. } } if *title == one.title => Some(id.clone()),
                        _ => None,
                    })
                });
                if let Some(row) = row {
                    self.open_draft_tab(&row, window, cx);
                }
            }
            ArtifactForm::Sketch => {
                // By its ledger id, else by its newest title: a sketch retitled `against` an earlier one keeps the
                // first title's id while its newest card carries the new title's.
                let card = self.thread(job, cx).and_then(|held| {
                    let newest = |hit: &dyn Fn(&ipc::ThreadSketch) -> bool| {
                        held.items.iter().rev().find_map(|item| match item {
                            ThreadItem::Sketch(card) if hit(card) => Some(card.id.clone()),
                            _ => None,
                        })
                    };
                    newest(&|card| card.sketch == one.id).or_else(|| newest(&|card| card.title == one.title))
                });
                if let Some(card) = card {
                    self.read_sketch(&card, &card, window, cx);
                }
            }
        }
    }

    /// ⇧R on an archived row lifts the archive (`restore_artifact`); the row is drawn restored at once.
    pub(super) fn restore_artifact_row(&mut self, job: &str, artifact: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.artifact_of(job, artifact).is_some_and(|one| one.archived.is_some()) {
            return;
        }
        self.archived_here(job, artifact, false);
        cx.notify();
        let body = ipc::encode(&ArtifactRef { artifact: artifact.to_string(), session_id: Some(SessionId::carried(job.to_string())) });
        let (job, artifact) = (SharedString::from(job.to_string()), artifact.to_string());
        let back = (job.clone(), artifact);
        self.post(
            "/sessions/artifacts/restore".into(),
            body,
            window,
            cx,
            Box::new(move |this, answer, window, cx| {
                // A refusal puts the row back where it was, and the next read says the rest.
                if answer.is_err() {
                    this.archived_here(&back.0, &back.1, true);
                    cx.notify();
                    return;
                }
                if this.fleet.is_some() {
                    this.read_artifacts(&back.0, window, cx);
                }
            }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items() -> Vec<ThreadItem> {
        let at = |when: &str| Instant::carried(format!("2026-11-14T{when}:00Z"));
        let page = |name: &str, revision: u32, when: &str, asked: bool| ThreadItem::Document(ipc::ThreadDocument { id: format!("document:{name}:r{revision}"), at: at(when), page: name.into(), title: name.into(), revision, asked, settled: None, for_line: None });
        let draft = |row: &str, title: &str, when: &str, how: Option<DraftHow>| ThreadItem::Row {
            row: SessionRow::Draft {
                id: row.into(),
                at: at(when),
                title: title.into(),
                text: "words".into(),
                blocks: None,
                before: None,
                settled: how.map(|how| ipc::DraftSettled { how, words: None, at: at(when) }),
                change: None,
                for_line: None,
            },
        };
        vec![page("design", 1, "09:00", true), draft("dra-1", "Release note", "10:00", Some(DraftHow::Fixed)), page("design", 2, "11:00", true), draft("dra-2", "Comment", "08:00", None)]
    }

    #[test]
    fn the_list_is_newest_first_with_one_row_for_each_page_at_its_newest_revision() {
        let rows = mock_artifacts(&items());
        assert_eq!(rows.iter().map(|one| one.id.as_str()).collect::<Vec<_>>(), ["design", "draft:Release note", "draft:Comment"]);
        assert_eq!(rows[0].revisions.len(), 2);
        assert_eq!(rows[0].state, ArtifactState::Asking);
    }

    #[test]
    fn a_draft_he_fixed_reads_approved_with_his_revision_last() {
        let rows = mock_artifacts(&items());
        let note = rows.iter().find(|one| one.id == "draft:Release note").unwrap();
        assert_eq!(note.state, ArtifactState::Approved);
        assert_eq!(note.revisions.last().map(|last| last.by), Some(ArtifactBy::Owner));
        assert_eq!(note.item, None, "nothing waits on him");
    }

    fn graph(id: &str, when: Option<&str>) -> GraphRow {
        GraphRow { id: id.into(), title: id.into(), live: true, at: when.map(|when| Instant::carried(format!("2026-11-14T{when}:00Z"))) }
    }

    #[test]
    fn artifacts_stand_under_asks_you_reading_and_approved_with_the_archived_apart_and_graphs_among_the_read() {
        let mut rows = mock_artifacts(&items());
        rows.push(JobArtifact { id: "old".into(), title: "Old page".into(), archived: Some(ArtifactArchived { by: ArtifactBy::Owner, at: Instant::carried("2026-11-14T12:00:00Z") }), ..rows[0].clone() });
        rows[0].state = ArtifactState::Reading;
        let listed = artifact_items(&rows, &[graph("p99", Some("09:30"))], Vec::new());
        let placed: Vec<(&str, usize, usize, Option<Mark>)> = listed.iter().map(|one| (one.key.as_str(), one.group, one.chip, one.mark)).collect();
        assert_eq!(
            placed,
            [
                ("design", 1, 1, None),
                ("old", 3, 1, None),
                ("draft:Release note", 2, 3, Some(Mark::Approved)),
                ("graph:p99", 1, 0, None),
                ("draft:Comment", 0, 3, Some(Mark::Asks)),
            ],
            "newest revision first; a page lets Pages through, a draft Drafts, a graph only All; the archived page asks nothing"
        );
        assert_eq!(listed[0].glyph.hue, token::STATUS_AWAITING_REVIEW, "a page wears the awaiting-review hue");
        assert_eq!(listed[2].glyph.hue, token::STATUS_RUNNING, "a draft the running hue");
        assert_eq!(listed[0].glyph.said, "Page, reading");
        assert_eq!(listed[4].name, "Open draft Comment");
    }

    #[test]
    fn links_fall_under_claude_external_and_links_newest_first_and_an_empty_section_is_left_out() {
        let link = |url: &str, detail: &[(&str, &str)]| ipc::Attachment {
            kind: "link".into(),
            manifest_id: None,
            target: url.into(),
            state: ipc::AttachmentState::Spent,
            detail: detail.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect(),
            since: Instant::carried("2026-11-25T10:00:00Z"),
            changed_at: Instant::carried("2026-11-25T10:00:00Z"),
        };
        let held = vec![
            link("https://docs.rs/gpui", &[("by", "agent")]),
            link("https://www.figma.com/a", &[("by", "you"), ("place", "external"), ("site", "Figma")]),
            link("https://claude.ai/public/artifacts/x", &[("place", "claude")]),
            link("https://docs.google.com/document/d/1", &[("place", "external"), ("site", "Google Docs")]),
        ];
        let sections = link_sections(&held);
        let named: Vec<(&str, Vec<&str>)> = sections.iter().map(|(label, rows)| (*label, rows.iter().map(|row| row.url.as_str()).collect())).collect();
        assert_eq!(
            named,
            vec![
                ("Claude", vec!["https://claude.ai/public/artifacts/x"]),
                ("External", vec!["https://docs.google.com/document/d/1", "https://www.figma.com/a"]),
                ("Links", vec!["https://docs.rs/gpui"]),
            ]
        );
        assert!(sections[0].1[0].claude);
        assert_eq!(sections[1].1[1].site.as_deref(), Some("Figma"));
        assert!(sections[1].1[1].by_you);
        assert!(link_sections(&held[..1]).iter().all(|(label, _)| *label == "Links"));
    }

    #[test]
    fn artifacts_is_a_tab_a_pane_can_hold_and_a_zone_that_draws_it() {
        assert!(super::super::pane_tree::is_tab_kind("artifacts"));
        assert_eq!(super::super::panes_place::zone_of("artifacts").map(super::super::side::Zone::id), Some("artifacts"));
    }

    #[test]
    fn a_page_is_scaled_from_the_reading_width_to_the_wells() {
        assert_eq!(fit_scale(480), 0.5, "half as wide: every line at half size");
        assert_eq!(fit_scale(960), 1.);
        assert!(fit_scale(1100) > 1., "a wide well magnifies the whole page, not a corner of it");
        assert!(fit_scale(0) > 0., "a zero width never collapses the picture to nothing");
        assert_eq!(READING_WIDTH * fit_scale(600), 600., "the scaled page is exactly the well's width");
    }

    /// The artifact-parts Job on screen with its thread read, drawn once, and Needs you open.
    fn parts_job<'a>(cx: &'a mut gpui::TestAppContext) -> (gpui::Entity<JobView>, &'a mut gpui::VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let jobs = crate::mock::jobs("artifact-parts").expect("the fixture decodes");
        let threads = crate::mock::threads("artifact-parts").expect("the threads decode");
        let list = cx.new(|cx| crate::jobs::JobsList::mock(&jobs, cx));
        let (view, cx) = cx.add_window_view({
            let list = list.clone();
            move |window, cx| JobView::new(list, Some(threads), window, cx)
        });
        list.update(cx, |list, cx| list.open(crate::mock_parts::JOB.into(), cx));
        cx.run_until_parked();
        view.update_in(cx, |view, window, cx| view.set_needs(true, None, window, cx));
        cx.run_until_parked();
        (view, cx)
    }

    #[gpui::test]
    fn an_item_that_names_an_artifact_opens_it_and_an_unknown_one_opens_nothing(cx: &mut gpui::TestAppContext) {
        let (view, cx) = parts_job(cx);
        let job = crate::mock_parts::JOB;
        let (held, retired) = (crate::mock_parts::ID, "sketch:Retired step bar");
        view.read_with(cx, |view, cx| {
            assert_eq!(view.row_artifact(job, "agent-parts", cx).as_deref(), Some(held), "the item carries the id Fleet kept");
            assert!(!view.artifact_gone(job, held));
            assert!(view.artifact_gone(job, retired), "an id the Job does not hold reads as no longer held");
        });
        let open = |view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext| view.read_with(cx, |view, _| view.dock_of(job).and_then(|dock| dock.open));
        assert_eq!(open(&view, cx), Some(true), "Needs you is open");
        let opened = view.update_in(cx, |view, window, cx| view.open_named(retired, window, cx));
        assert!(!opened, "the Job holds no such artifact");
        assert_eq!(open(&view, cx), Some(true), "nothing moved");
        let opened = view.update_in(cx, |view, window, cx| view.open_named(held, window, cx));
        assert!(opened);
        assert_eq!(open(&view, cx), Some(false), "Needs you gives way to the artifact");
    }

    #[gpui::test]
    fn an_artifact_a_features_designs_row_asked_for_opens_when_its_job_draws(cx: &mut gpui::TestAppContext) {
        use crate::features::artifact_link::{self, ArtifactRequest};
        let (view, cx) = parts_job(cx);
        let job = crate::mock_parts::JOB;
        let open = |view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext| view.read_with(cx, |view, _| view.dock_of(job).and_then(|dock| dock.open));
        assert_eq!(open(&view, cx), Some(true), "Needs you is open");
        let elsewhere = ArtifactRequest { job: "another-job".into(), artifact: crate::mock_parts::ID.into() };
        cx.update(|_, cx| artifact_link::leave(elsewhere.clone(), cx));
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert_eq!(cx.update(|_, cx| artifact_link::peek(cx)), Some(elsewhere), "another Job's artifact waits for that Job");
        assert_eq!(open(&view, cx), Some(true), "nothing moved");
        cx.update(|_, cx| artifact_link::leave(ArtifactRequest { job: job.into(), artifact: crate::mock_parts::ID.into() }, cx));
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert_eq!(cx.update(|_, cx| artifact_link::peek(cx)), None, "the Job's view took it");
        assert_eq!(open(&view, cx), Some(false), "the artifact opened, so Needs you gave way to it, as a press on its row does");
    }

    #[gpui::test]
    fn showing_a_revision_tells_fleet_once_however_often_it_draws(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let jobs = crate::mock::jobs("reader").expect("the fixture decodes");
        let threads = crate::mock::threads("reader").expect("the threads decode");
        let list = cx.new(|cx| crate::jobs::JobsList::mock(&jobs, cx));
        let (view, cx) = cx.add_window_view({
            let list = list.clone();
            move |window, cx| JobView::new(list, Some(threads), window, cx)
        });
        list.update(cx, |list, cx| list.open("draft-job".into(), cx));
        cx.run_until_parked();
        view.update_in(cx, |view, window, cx| view.open_document_tab("design", window, cx));
        cx.run_until_parked();
        let posts = |view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext| {
            view.read_with(cx, |view, _| view.mock_seen_posts().iter().map(|one| (one.artifact.clone(), one.revision)).collect::<Vec<_>>())
        };
        assert_eq!(posts(&view, cx), [("design".to_string(), 2)], "the newest revision shown is told at once");
        for _ in 0..3 {
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
        }
        assert_eq!(posts(&view, cx), [("design".to_string(), 2)], "a redraw tells nothing again");
        let name = super::super::reader::reader_id(super::super::row_tabs::RowKind::Document, "design");
        view.update_in(cx, |view, window, cx| view.reader_view(&"draft-job".into(), &name, 1, window, cx));
        for _ in 0..3 {
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
        }
        assert_eq!(posts(&view, cx), [("design".to_string(), 2), ("design".to_string(), 1)], "an older revision posts its own number, once");
    }

    #[gpui::test]
    fn an_artifact_tab_of_several_parts_scrolls_to_its_last_part(cx: &mut gpui::TestAppContext) {
        let (view, cx) = parts_job(cx);
        cx.simulate_resize(gpui::size(gpui::px(1100.), gpui::px(520.)));
        let held = crate::mock_parts::ID;
        view.update_in(cx, |view, window, cx| view.open_named(held, window, cx));
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let (room, offset) = view.read_with(cx, |view, _| (view.body_scroll.max_offset().y, view.body_scroll.offset().y));
        assert!(room > gpui::px(0.), "the tab's body is taller than its pane, so it has room to scroll: {room:?}");
        assert_eq!(offset, gpui::px(0.));
        // Wherever the pointer is in the panel's detail between its band and its foot: over the words, the takes' pictures, the drawing or the gaps between.
        for y in (260..340).step_by(40) {
            view.update(cx, |view, _| view.body_scroll.set_offset(gpui::point(gpui::px(0.), gpui::px(0.))));
            cx.simulate_event(gpui::ScrollWheelEvent { position: gpui::point(gpui::px(500.), gpui::px(y as f32)), delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(-300.))), ..Default::default() });
            cx.run_until_parked();
            let moved = view.read_with(cx, |view, _| view.body_scroll.offset().y);
            assert!(moved < gpui::px(0.), "the wheel with the pointer {y} down scrolls the tab: {moved:?}");
        }
    }

    #[gpui::test]
    fn a_long_take_title_never_runs_over_the_buttons_of_the_row_under_it(cx: &mut gpui::TestAppContext) {
        let (view, cx) = parts_job(cx);
        let held = crate::mock_parts::ID;
        // The card is read whole in its own tab once it asks nothing: while it asks, the sheet alone holds it.
        view.update(cx, |view, cx| {
            for part in view.artifact_mut(crate::mock_parts::JOB, held).map(|one| one.parts.iter_mut()).into_iter().flatten() {
                part.asks = false;
            }
            view.parts_changed(held, cx);
        });
        view.update_in(cx, |view, window, cx| view.open_artifact_reader(held, window, cx));
        cx.run_until_parked();
        let key = super::super::parts_card::part_key(held, "bar");
        view.update(cx, |view, cx| view.large_take(&key, Some(2), cx));
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let title = "C \u{b7} Dots, set out in a row of three, a title long enough to run past a whole line of the strip and be cut after the second";
        assert!(title.chars().count() >= 120);
        let at = |cx: &mut gpui::VisualTestContext, role: gpui::Role, name: &str| cx.update(|window, cx| super::super::head::drawn(window, cx, role, name));
        let heading = at(cx, gpui::Role::Heading, title).expect("the title is drawn");
        let back = at(cx, gpui::Role::Button, "Back").expect("Back is drawn");
        // The takes either side are arrows at the picture's edges, named by their tooltips.
        let before = at(cx, gpui::Role::Button, "Previous take").expect("the arrow to the take before is drawn");
        assert!(heading.right() <= back.left(), "the title ends before Back: {heading:?} {back:?}");
        assert!(heading.bottom() <= before.top(), "the title stays over the picture and its arrows: {heading:?} {before:?}");
    }

    /// Every width the thread takes makes the page's first screen again, and each one painted held a GPU texture for the run:
    /// 36 pictures of 1920 by 16000 pixels in the owner's Bridge after two hours. Only the one shown may stay.
    #[gpui::test]
    fn a_first_screen_made_again_at_a_new_width_lets_the_old_one_go(cx: &mut gpui::TestAppContext) {
        use gpui::Styled as _;
        let (view, cx) = parts_job(cx);
        let picture = || Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::new(4, 4))]));
        let at = |width: u32| PictureKey { job: crate::mock_parts::JOB.into(), page: "long-page".into(), revision: 1, width, dark: true };
        let mut shown = Vec::new();
        for width in [600, 610, 620, 630] {
            let image = picture();
            view.update_in(cx, |view, window, cx| view.picture_made(at(width), Ok((image.clone(), 80., Arc::default())), window, cx));
            cx.run_until_parked();
            cx.draw(gpui::point(gpui::px(0.), gpui::px(0.)), gpui::size(gpui::px(100.), gpui::px(100.)), |_, _| gpui::img(image.clone()).size(gpui::px(4.)));
            assert!(cx.update(|window, _| window.has_image_atlas_entry(&image)), "the picture shown is on the GPU");
            shown.push(image);
        }
        let (last, older) = shown.split_last().expect("four drawn");
        cx.run_until_parked();
        cx.update(|window, _| {
            for image in older {
                assert!(!window.has_image_atlas_entry(image), "a first screen at an old width leaves the GPU");
            }
            assert!(window.has_image_atlas_entry(last));
        });
        assert_eq!(view.read_with(cx, |view, _| view.artifacts.pictures.keys().filter(|key| key.page == "long-page").count()), 1, "one picture of the revision is kept");
    }

    /// Every revision of every page kept its first screen for the run. A newer revision lets the older go; an older one that comes
    /// after it, for a card still showing it, leaves the newer where it is.
    #[gpui::test]
    fn a_newer_revision_lets_the_older_first_screen_go(cx: &mut gpui::TestAppContext) {
        use gpui::Styled as _;
        let (view, cx) = parts_job(cx);
        let picture = || Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::new(4, 4))]));
        let at = |revision: u32| PictureKey { job: crate::mock_parts::JOB.into(), page: "long-page".into(), revision, width: 600, dark: true };
        let held = |view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext| {
            view.read_with(cx, |view, _| {
                let mut revisions: Vec<u32> = view.artifacts.pictures.keys().filter(|key| key.page == "long-page").map(|key| key.revision).collect();
                revisions.sort_unstable();
                revisions
            })
        };
        let (first, second) = (picture(), picture());
        view.update_in(cx, |view, window, cx| view.picture_made(at(1), Ok((first.clone(), 80., Arc::default())), window, cx));
        cx.run_until_parked();
        cx.draw(gpui::point(gpui::px(0.), gpui::px(0.)), gpui::size(gpui::px(100.), gpui::px(100.)), |_, _| gpui::img(first.clone()).size(gpui::px(4.)));
        view.update_in(cx, |view, window, cx| view.picture_made(at(2), Ok((second.clone(), 80., Arc::default())), window, cx));
        cx.run_until_parked();
        assert_eq!(held(&view, cx), [2], "the newer revision alone is kept");
        assert!(!cx.update(|window, _| window.has_image_atlas_entry(&first)), "the older revision's first screen leaves the GPU");
        view.update_in(cx, |view, window, cx| view.picture_made(at(1), Ok((picture(), 80., Arc::default())), window, cx));
        cx.run_until_parked();
        assert_eq!(held(&view, cx), [1, 2], "an older revision asked for again does not push the newer out");
    }
}
