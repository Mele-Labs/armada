//! Files' search: one field over the Files tab that finds a word in the files' paths and lines, marks each match,
//! narrows the file list to the files that hold one, and steps from match to match.

use std::cell::Cell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use gpui::{div, point, prelude::*, px, AnyElement, Context, Entity, HighlightStyle, KeyDownEvent, Role, Subscription, Window};
use gpui_component::input::{Input, InputEvent, InputState};
use ipc::PullRequestFileStatus;

use super::find::{count_said, fills, spans, stepped};
use super::head::{act_button, icon_button};
use super::pr_panel::{PullPanel, PullTab};
use super::rows::{glyph, mono, Size};
use super::JobView;
use crate::diff;
use crate::labels::labelled;
use crate::look::{token, Look};

/// One match: in a file's path where `line` is None, else in that line of its diff, as bytes of the line's text.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct FileHit {
    pub path: String,
    pub line: Option<usize>,
    pub range: Range<usize>,
}

/// The search over a pull request's Files.
pub(super) struct FilesSearch {
    pub input: Entity<InputState>,
    pub query: String,
    hits: Vec<FileHit>,
    /// Each file's matches, by their place in `hits`.
    by_path: HashMap<String, Vec<usize>>,
    pub at: Option<usize>,
    /// The current match waits to be scrolled into view once its line is drawn.
    due: Rc<Cell<bool>>,
    _typed: Subscription,
}

impl FilesSearch {
    pub(super) fn new(window: &mut Window, cx: &mut Context<JobView>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Search files"));
        let typed = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.files_search_typed(cx);
            }
        });
        Self { input, query: String::new(), hits: Vec::new(), by_path: HashMap::new(), at: None, due: Rc::new(Cell::new(false)), _typed: typed }
    }

    /// Whether the file list shows `path`: every file until a word is typed, then those with a match.
    pub(super) fn lists(&self, path: &str) -> bool {
        self.query.is_empty() || self.by_path.contains_key(path)
    }

    fn keep(&mut self, hits: Vec<FileHit>) {
        self.by_path.clear();
        for (ix, hit) in hits.iter().enumerate() {
            self.by_path.entry(hit.path.clone()).or_default().push(ix);
        }
        self.hits = hits;
    }

    /// The marks on a file's path in its head: empty where the search has no match in it.
    pub(super) fn path_marks(&self, path: &str, look: &Look) -> Vec<(Range<usize>, HighlightStyle)> {
        let (all, now) = fills(look);
        self.by_path
            .get(path)
            .into_iter()
            .flatten()
            .filter(|ix| self.hits[**ix].line.is_none())
            .map(|ix| (self.hits[*ix].range.clone(), HighlightStyle { background_color: Some(if self.at == Some(*ix) { now } else { all }), ..Default::default() }))
            .collect()
    }

    /// The marks on a file's lines, the current match's line scrolled into the panel's body once drawn.
    pub(super) fn found(&self, path: &str, scroll: &gpui::ScrollHandle, look: &Look) -> Option<diff::Found> {
        let mut lines: HashMap<usize, Vec<Range<usize>>> = HashMap::new();
        let mut current = None;
        for ix in self.by_path.get(path)? {
            let hit = &self.hits[*ix];
            let Some(line) = hit.line else { continue };
            let ranges = lines.entry(line).or_default();
            if self.at == Some(*ix) {
                current = Some((line, ranges.len()));
            }
            ranges.push(hit.range.clone());
        }
        if lines.is_empty() {
            return None;
        }
        let (scroll, due) = (scroll.clone(), self.due.clone());
        Some(diff::Found {
            lines,
            current,
            fills: fills(look),
            drawn: Rc::new(move |line, window| {
                let body = scroll.bounds();
                if !due.get() || body.size.height <= px(0.) {
                    return;
                }
                due.set(false);
                // A line already in view stays where it is; one out of it stands a third of the way down.
                if line.origin.y >= body.origin.y && line.origin.y + line.size.height <= body.origin.y + body.size.height {
                    return;
                }
                let lead = line.origin.y - ((body.size.height - line.size.height) / 3.).max(px(0.));
                let at = scroll.offset();
                scroll.set_offset(point(at.x, (at.y - (lead - body.origin.y)).min(px(0.))));
                window.refresh();
            }),
        })
    }
}

/// Whether Files draws a file's lines: not a picture, nor a Markdown file shown as its Preview.
fn lines_drawn(panel: &PullPanel, path: &str, status: PullRequestFileStatus) -> bool {
    let whole = panel.commit.is_none();
    let picture = whole && super::pr_whole::picture_format(path).is_some();
    let previewing = whole && status != PullRequestFileStatus::Removed && super::pr_whole::is_markdown(path) && panel.previews.contains(path);
    !picture && !previewing
}

impl JobView {
    /// The matches of `query` in the files the panel shows, file by file: its path's, then its lines'. A file read
    /// whole is searched once it is read.
    fn files_hits(&self, panel: &PullPanel, query: &str) -> Vec<FileHit> {
        let (Some(page), Some(key)) = (panel.files_page(), panel.shown_patches_key()) else { return Vec::new() };
        if query.is_empty() {
            return Vec::new();
        }
        let patches = match self.panes.patches.get(&key) {
            Some(Ok(patches)) => Some(patches),
            _ => None,
        };
        let mut hits = Vec::new();
        for file in &page.files {
            hits.extend(spans(&file.path, query).into_iter().map(|range| FileHit { path: file.path.clone(), line: None, range }));
            let Some(patches) = patches.filter(|_| lines_drawn(panel, &file.path, file.status)) else { continue };
            let (drawn, _, _) = self.parsed_coloured(&key, &file.path, patches.files.iter().find(|one| one.path == file.path));
            let Some(lines) = drawn.files.first() else { continue };
            for (at, line) in lines.lines.iter().enumerate().filter(|(_, line)| line.kind != diff::LineKind::Hunk) {
                // The sign is the diff's, not the file's: a match starts past it.
                let skip = line.text.chars().next().map_or(0, char::len_utf8);
                hits.extend(spans(&line.text[skip..], query).into_iter().map(|range| FileHit { path: file.path.clone(), line: Some(at), range: range.start + skip..range.end + skip }));
            }
        }
        hits
    }

    fn files_search_typed(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel() else { return };
        let query = panel.search.input.read(cx).value().to_string();
        if query == panel.search.query {
            return;
        }
        let hits = self.files_hits(panel, &query);
        let Some(panel) = self.pull_panel_mut() else { return };
        panel.search.query = query;
        panel.search.at = (!hits.is_empty()).then_some(0);
        panel.search.keep(hits);
        self.go_to_file_hit(cx);
    }

    /// Files read or changed under a search: its matches are counted again, and the current one kept.
    pub(super) fn recount_files_search(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel().filter(|panel| !panel.search.query.is_empty()) else { return };
        let was = panel.search.at.and_then(|at| panel.search.hits.get(at)).cloned();
        let hits = self.files_hits(panel, &panel.search.query);
        let Some(panel) = self.pull_panel_mut() else { return };
        panel.search.at = was.and_then(|was| hits.iter().position(|hit| *hit == was)).or((!hits.is_empty()).then_some(0));
        panel.search.keep(hits);
        cx.notify();
    }

    /// Enter, ⇧Enter, ⌘G and ⇧⌘G: the next or the previous match, round the ends.
    pub(super) fn files_search_step(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel_mut() else { return };
        let Some(at) = panel.search.at else { return };
        panel.search.at = Some(stepped(at, by, panel.search.hits.len()));
        self.go_to_file_hit(cx);
    }

    /// The current match's file is marked current; a match in a path scrolls to the file's head, one in a line waits
    /// for the line to be drawn.
    fn go_to_file_hit(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel_mut() else { return };
        if let Some(hit) = panel.search.at.and_then(|at| panel.search.hits.get(at)).cloned() {
            panel.land = None;
            // A match in a folded file opens it.
            panel.shut.remove(&hit.path);
            panel.current = Some(hit.path.clone());
            match hit.line {
                Some(_) => panel.search.due.set(true),
                None => {
                    let at = panel.files_page().and_then(|page| page.files.iter().position(|file| file.path == hit.path));
                    if let Some(item) = at.and_then(|at| panel.sections.bounds_for_item(at)) {
                        let (body, offset) = (panel.scroll.bounds(), panel.scroll.offset());
                        panel.scroll.set_offset(point(offset.x, (offset.y - (item.origin.y - body.origin.y)).min(px(0.))));
                    }
                }
            }
        }
        cx.notify();
    }

    /// ⌘F where a pull request's panel holds the keys: Files comes forward with the keys in its search.
    pub(super) fn search_pull_files(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((focus, panel)) = self.pull_panel_focus() else { return false };
        if !focus.contains_focused(window, cx) {
            return false;
        }
        let input = panel.search.input.clone();
        // A folded list holds the search, so the search opens it.
        let over = panel.tab != PullTab::Files || !panel.list_beside.get();
        // Where the list stands over the files, its head scrolls with them, so the body goes back to its top.
        if panel.tab == PullTab::Files && !panel.list_beside.get() {
            panel.scroll.set_offset(point(panel.scroll.offset().x, px(0.)));
        }
        if panel.tab != PullTab::Files {
            self.pull_tab(PullTab::Files, window, cx);
        }
        if over {
            if let Some(panel) = self.pull_panel_mut() {
                panel.list_open = true;
            }
        }
        input.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
        true
    }

    /// Whether the keys are in the open panel's search.
    pub(super) fn files_searching(&self, window: &Window, cx: &gpui::App) -> bool {
        self.pull_panel().is_some_and(|panel| panel.tab == PullTab::Files && gpui::Focusable::focus_handle(panel.search.input.read(cx), cx).is_focused(window))
    }

    /// Esc in the search: its words go. An empty search leaves Esc to the panel.
    pub(super) fn clear_files_search(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(input) = self.pull_panel().filter(|panel| !panel.search.query.is_empty()).map(|panel| panel.search.input.clone()) else { return false };
        // Setting the words tells the field's watchers nothing, so the search is read again here.
        input.update(cx, |input, cx| input.set_value("", window, cx));
        self.files_search_typed(cx);
        true
    }

    /// The search over Files, in the file list's head: the field with the count in it, then the previous and next
    /// match; the clearing stands inside the field while words are typed.
    pub(super) fn files_search_bar(&self, panel: &PullPanel, look: &Look, cx: &Context<Self>) -> AnyElement {
        let search = &panel.search;
        let said = count_said(&search.query, search.at, search.hits.len());
        let none = said.is_some() && search.at.is_none();
        let edge = look.color(if none { token::STATUS_COMPLETED_FAILED } else if said.is_some() { token::ACCENT } else { token::BORDER_DEFAULT });
        let counted = said.is_some();
        let count = said.map(|said| {
            labelled(
                div()
                    .id("pull-files-search-count")
                    .flex_none()
                    .font_family(mono(look))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .text_color(look.color(if none { token::STATUS_COMPLETED_FAILED } else { token::FG_MUTED }))
                    .child(said.clone()),
                Role::Status,
                said,
            )
        });
        // The clear stands inside the field at its right end, while it holds words, and the two step buttons are
        // the compact size, a hairline apart, so the field has the width.
        let compact = look.length(token::H_CONTROL_SM);
        let clear = (!search.query.is_empty()).then(|| {
            labelled(
                icon_button(look, "pull-files-search-clear", "x", "Clear search".into(), false, false).size(compact).on_click(cx.listener(|this, _, window, cx| {
                    this.clear_files_search(window, cx);
                })),
                Role::Button,
                "Clear search",
            )
        });
        let field = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .h(look.length(token::H_CONTROL))
            .pl(look.length(token::SPACE_2))
            .pr(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_MD))
            .bg(look.color(token::BG_BASE))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(edge)
            .child(glyph(look, "search", Size::Small, if counted { edge } else { look.color(token::FG_MUTED) }))
            .child(labelled(
                div().id("pull-files-search-input").key_context(crate::keymap::TEXT_BOX).flex_1().min_w_0().text_size(look.length(token::TEXT_SM)).child(Input::new(&search.input).appearance(false)),
                Role::SearchInput,
                "Search files",
            ))
            .children(count)
            .children(clear);
        let off = search.at.is_none();
        let previous = labelled(
            act_button(look, "pull-files-search-previous", "chevron-up", "thread_find_previous", "Previous match".into(), false, off).size(compact).on_click(cx.listener(|this, _, _, cx| this.files_search_step(-1, cx))),
            Role::Button,
            "Previous match",
        );
        let next = labelled(
            act_button(look, "pull-files-search-next", "chevron-down", "thread_find_next", "Next match".into(), false, off).size(compact).on_click(cx.listener(|this, _, _, cx| this.files_search_step(1, cx))),
            Role::Button,
            "Next match",
        );
        labelled(
            div()
                .id("pull-files-search")
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                // Enter steps through the matches before the field reads it.
                .capture_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                    let key = &event.keystroke;
                    if key.key != "enter" || key.modifiers.platform || key.modifiers.control || key.modifiers.alt {
                        return;
                    }
                    this.files_search_step(if key.modifiers.shift { -1 } else { 1 }, cx);
                    cx.stop_propagation();
                }))
                .child(field)
                .child(div().flex_none().flex().items_center().gap(look.length(token::BORDER_WIDTH)).child(previous).child(next)),
            Role::Toolbar,
            "Search files",
        )
        .into_any_element()
    }
}
