//! A pull request panel's Files tab (`PullRequestFiles`): the file list floating beside the panel,
//! then one section a file, its head over its lines, with the review threads on that file under the
//! head. A judge note on a drawn line stands under that line, beside his own notes; one that names no
//! line stands at the top, above every file.

use std::rc::Rc;

use chrono::Local;
use gpui::{div, point, prelude::*, px, AnyElement, Bounds, Context, FontWeight, KeyDownEvent, Pixels, Role, SharedString, Window};
use ipc::{JudgeKind, JudgeNote, PullRequestFile, PullRequestFileStatus, PullRequestFilePatches, PullRequestPage, PullReviewThread};

use super::head::icon_button;
use super::pr_panel::{diff_size, mark, stand_ins, PullPanel, Tone};
use super::rows::{glyph, mono, tip, Size};
use super::judge::Pinned;
use super::pr_whole::{Content, EMPTY_SAID, WHOLE_SAID};
use super::JobView;
use crate::diff;
use crate::labels::labelled;
use crate::look::{token, Look};

/// A file's status as its glyph, word and hue (`STATUS`).
fn status_look(status: PullRequestFileStatus) -> (&'static str, &'static str, Option<Tone>) {
    match status {
        PullRequestFileStatus::Added => ("square-plus", "Added", Some(Tone::Success)),
        PullRequestFileStatus::Modified => ("file-pen-line", "Modified", Some(Tone::Running)),
        PullRequestFileStatus::Removed => ("trash", "Removed", Some(Tone::Failed)),
        PullRequestFileStatus::Renamed => ("corner-up-right", "Renamed", None),
    }
}

/// The files one commit changed, as its patches say them, in the forge's order: the lines each adds and takes
/// out counted from its patch, and Added or Removed read from its first hunk, since the pull request's own
/// status for the file is its whole change, not this commit's. A file with no patch keeps the pull request's
/// status where it has one.
pub(super) fn commit_files(page: &PullRequestPage, patches: &PullRequestFilePatches) -> Vec<PullRequestFile> {
    patches
        .files
        .iter()
        .map(|one| {
            let Some(patch) = one.patch.as_deref() else {
                let status = page.files.iter().find(|file| file.path == one.path).map_or(PullRequestFileStatus::Modified, |file| file.status);
                return PullRequestFile { path: one.path.clone(), additions: 0, deletions: 0, status };
            };
            let lines = || patch.lines().filter(|line| !line.starts_with("@@"));
            let additions = lines().filter(|line| line.starts_with('+')).count() as u64;
            let deletions = lines().filter(|line| line.starts_with('-')).count() as u64;
            let first = patch.lines().next().unwrap_or_default();
            let status = if first.starts_with("@@ -0,0 ") {
                PullRequestFileStatus::Added
            } else if first.contains(" +0,0 @@") {
                PullRequestFileStatus::Removed
            } else {
                PullRequestFileStatus::Modified
            };
            PullRequestFile { path: one.path.clone(), additions, deletions, status }
        })
        .collect()
}

/// A judge note's file and line, where it names both (`path:line`, a range read from its first line).
pub(super) fn line_of(place: &str) -> Option<(&str, u64)> {
    let (path, tail) = place.rsplit_once(':')?;
    let first = tail.split('-').next()?;
    (!path.is_empty() && !first.is_empty() && first.chars().all(|one| one.is_ascii_digit())).then(|| (path, first.parse().ok())).and_then(|(path, line)| Some((path, line?)))
}

/// One judge's notes that name a line of `path`.
fn on_file<'a>(at: &Pinned<'a>, path: &str) -> Vec<&'a JudgeNote> {
    at.whole().into_iter().filter(|note| note.r#where.as_deref().and_then(line_of).is_some_and(|(file, _)| file == path)).collect()
}

/// One judge's notes that name no line of the files the page holds, which stand above every file.
fn lineless<'a>(at: &Pinned<'a>, files: &[PullRequestFile]) -> Vec<&'a JudgeNote> {
    at.whole().into_iter().filter(|note| note.r#where.as_deref().and_then(line_of).is_none_or(|(path, _)| !files.iter().any(|file| file.path == path))).collect()
}

/// One row of the file list: a folder, its one-child folders folded into its name, or a file.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Branch {
    pub name: String,
    /// The file's place in the page's `files`; None for a folder.
    pub file: Option<usize>,
    pub under: Vec<Branch>,
}

/// The files as a tree: folders first, each kind by name, a folder holding one folder alone folded
/// into it (`treeOf`).
pub(super) fn tree_of(paths: &[&str]) -> Vec<Branch> {
    tree_kept(paths, &|_| true)
}

/// [`tree_of`] with only the files `keep` takes by their place in `paths`, each keeping that place.
pub(super) fn tree_kept(paths: &[&str], keep: &dyn Fn(usize) -> bool) -> Vec<Branch> {
    let mut root: Vec<Branch> = Vec::new();
    for (at, path) in paths.iter().enumerate().filter(|(at, _)| keep(*at)) {
        let parts: Vec<&str> = path.split('/').collect();
        let mut level = &mut root;
        for (depth, part) in parts.iter().enumerate() {
            let last = depth + 1 == parts.len();
            let found = level.iter().position(|one| one.name == *part && one.file.is_none() != last);
            let ix = match found {
                Some(ix) => ix,
                None => {
                    level.push(Branch { name: (*part).to_string(), file: last.then_some(at), under: Vec::new() });
                    level.len() - 1
                }
            };
            level = &mut level[ix].under;
        }
    }
    fn settle(level: &mut Vec<Branch>) {
        for one in level.iter_mut() {
            while one.file.is_none() && one.under.len() == 1 && one.under[0].file.is_none() {
                let only = one.under.remove(0);
                one.name = format!("{}/{}", one.name, only.name);
                one.under = only.under;
            }
            settle(&mut one.under);
        }
        level.sort_by(|a, b| a.file.is_some().cmp(&b.file.is_some()).then_with(|| a.name.cmp(&b.name)));
    }
    settle(&mut root);
    root
}

/// A row of the file list the keys can land on: a folder by its path, a file by its place in the page,
/// or a test under an opened file by its place under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum FileNav {
    Dir(String),
    File(usize),
    Test(usize, usize),
}

/// One test that reaches a changed file, and the Check it runs under (`ReachTest`).
#[derive(Clone, Debug)]
pub(super) struct Reach {
    check: String,
    test: String,
    source: &'static str,
    file_grain: bool,
    stale: bool,
}

/// The tests under each changed path (`FilesReach`). An empty list is a file the map holds edges for
/// and none reaches; a path the map was not asked about has no entry.
pub(super) type FilesReach = std::collections::HashMap<String, Vec<Reach>>;

/// The Files list's reading of Fleet's answer (`reachOf`). A map that holds no edge says nothing of any
/// path, so it draws no marks rather than the mark for none.
pub(super) fn reach_of(answer: &ipc::TestsReaching) -> Option<FilesReach> {
    if !answer.holds_edges {
        return None;
    }
    let mut out: FilesReach = answer.unreached.iter().map(|path| (path.clone(), Vec::new())).collect();
    for one in &answer.checks {
        for edge in &one.tests {
            out.entry(edge.file.clone()).or_default().push(Reach {
                check: one.check.clone(),
                test: edge.test.clone(),
                source: edge.source.as_wire(),
                file_grain: edge.grain.as_wire() == "file",
                stale: edge.stale,
            });
        }
    }
    Some(out)
}

/// A mark's glyph and word (`SOURCE`, `STALE`, `UNREACHED`).
type Said = (&'static str, &'static str);
const STALE: Said = ("clock-alert", "Stale");
const UNREACHED: Said = ("unplug", "No test reaches this file");

/// The marks for a set of edges: its sharpest source, then stale where any edge is. None reaching it
/// is one mark (`marksOf`).
fn marks_of<'a>(tests: impl IntoIterator<Item = &'a Reach>) -> Vec<Said> {
    let tests: Vec<&Reach> = tests.into_iter().collect();
    if tests.is_empty() {
        return vec![UNREACHED];
    }
    let sharpest = [("measured", ("gauge", "Measured")), ("static", ("route", "Static graph")), ("reading", ("scan-text", "A model's reading")), ("declared", ("folder-tree", "Declared in the Manifest"))]
        .into_iter()
        .find(|(source, _)| tests.iter().any(|test| test.source == *source))
        .map(|(_, said)| said);
    sharpest.into_iter().chain(tests.iter().any(|test| test.stale).then_some(STALE)).collect()
}

/// A narrow panel cuts a test's directories or modules and keeps its own name whole (`cutAt`).
fn cut_at(name: &str) -> usize {
    let slash = name.rfind('/').map_or(0, |at| at + 1);
    let colons = name.rfind("::").map_or(0, |at| at + 2);
    slash.max(colons)
}

/// Where a press elsewhere opened Files: a file and its lines on the head's side, marked while the panel shows
/// them, and scrolled to the first time they are drawn, whenever the page and its patches come in.
pub(super) struct Landing {
    pub path: String,
    pub start: u64,
    pub end: u64,
    /// The lines are the removed side's numbers, as a note on a removed line has.
    pub old: bool,
    pub due: std::rc::Rc<std::cell::Cell<bool>>,
}

/// One file's patch split into lines, kept while the patch is the same, so a frame does not split it again.
pub(super) struct Parsed {
    pub patch: Option<String>,
    pub said: Option<String>,
    pub drawn: Rc<diff::Drawn>,
    pub places: Rc<Vec<Option<(u64, bool)>>>,
    /// Each line's coloured code, once it is read off the main thread (`pr_hues`); plain until then.
    pub hues: Option<Rc<Vec<Option<crate::syntax::Pieces>>>>,
}

/// Where a file's runs of lines stood in the last frame, and the body's scroll then.
pub(super) struct Placed {
    scrolled: Pixels,
    runs: Vec<Bounds<Pixels>>,
}

/// The rows drawn before a file's runs have been laid out once: about a tall window's worth.
const FIRST_ROWS: usize = 96;

/// Whether a run at `top`..`bottom` is near the view: within a view's height above or below it.
fn near(view: Bounds<Pixels>, top: Pixels, bottom: Pixels) -> bool {
    let reach = view.size.height;
    bottom > view.top() - reach && top < view.bottom() + reach
}

/// The diff's rows that show lines `start` to `end` of the head, or of the base where `old`.
fn rows_landed(lines: &[diff::DiffLine], start: u64, end: u64, old: bool) -> Vec<usize> {
    diff::places(lines).into_iter().enumerate().filter_map(|(at, place)| place.filter(|(line, left)| *left == old && (start..=end).contains(line)).map(|_| at)).collect()
}

impl JobView {
    /// Open the pull request on Files at one file's lines: the file is marked current, its lines are marked,
    /// and the body scrolls to them once they are drawn.
    pub(super) fn open_pull_at(&mut self, pull: super::pulls::Pull, path: &str, start: u64, end: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.open_pull(pull, window, cx);
        self.pull_tab(super::pr_panel::PullTab::Files, window, cx);
        if let Some(panel) = self.pull_panel_mut() {
            panel.current = Some(path.to_string());
            panel.land = Some(Landing { path: path.to_string(), start, end: end.max(start), old: false, due: std::rc::Rc::new(std::cell::Cell::new(true)) });
        }
        self.want_pull_patches(window, cx);
        cx.notify();
    }

    /// The file list takes its keys here, wherever it is drawn.
    fn files_keyed(&self, tree: gpui::Stateful<gpui::Div>, cx: &Context<Self>) -> gpui::Stateful<gpui::Div> {
        tree.on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
            if this.files_key(event, window, cx) {
                cx.stop_propagation();
            }
        }))
    }

    /// The tests that reach the open pull request's files, read with its patches (`readReach`). Nothing
    /// back, or no read at all, draws no marks. Removed files are not asked about.
    pub(super) fn want_pull_reach(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel() else { return };
        let Some(key) = panel.patches_key() else { return };
        if self.panes.reach.contains_key(&key) {
            return;
        }
        let Some(page) = panel.page() else { return };
        let paths: Vec<String> = page.files.iter().filter(|file| file.status != PullRequestFileStatus::Removed).map(|file| file.path.clone()).collect();
        let Some(manifest) = panel.pull.manifest.clone() else { return };
        if paths.is_empty() {
            return;
        }
        if self.fleet.is_none() {
            if let Some(answer) = crate::data_source::get().tests_reaching(&key) {
                self.panes.reach.insert(key, reach_of(&answer));
            }
            return;
        }
        self.get(
            format!("/test_map/reaching?manifest_id={}&paths={}", super::wire::encoded(&manifest), super::wire::encoded(&paths.join("\n"))),
            window,
            cx,
            Box::new(move |this, answer, _, cx| {
                let read = answer.ok().and_then(|bytes| ipc::decode::<ipc::TestsReaching>("TestsReaching", &bytes).ok()).and_then(|answer| reach_of(&answer));
                this.panes.reach.insert(key, read);
                cx.notify();
            }),
        );
    }

    /// The press at a file row's trailing end: its marks, opening or shutting the tests under it (`ReachToggle`).
    fn reach_toggle(&self, at: usize, path: &str, name: &str, tests: &[Reach], open: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let marks = marks_of(tests);
        let words = marks.iter().map(|(_, said)| *said).collect::<Vec<_>>().join("\n");
        let path = path.to_string();
        labelled(
            div()
                .id(SharedString::from(format!("pull-reach-toggle:{at}")))
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .px(look.length(token::SPACE_1))
                .rounded(look.length(token::RADIUS_SM))
                .cursor_pointer()
                .when(open, |toggle| toggle.bg(look.color(token::BG_HOVER)))
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .tooltip(tip(words))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(panel) = this.pull_panel_mut() {
                        if !panel.reach_open.remove(&path) {
                            panel.reach_open.insert(path.clone());
                        }
                    }
                    cx.notify();
                }))
                .children(marks.iter().map(|(icon, _)| glyph(look, icon, Size::Small, look.color(token::FG_MUTED)))),
            Role::Button,
            format!("Tests reaching {name}"),
        )
        .into_any_element()
    }

    /// The tests under an opened file, one row each: how the map knows, whether the edge is stale, the
    /// test and its Check (`ReachTests`). **A test opens only where it is a file**; the others are rows to read.
    #[allow(clippy::too_many_arguments)]
    fn reach_tests(&self, at: usize, path: &str, tests: &[Reach], indent: Pixels, ringed: Option<usize>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let accent = look.color(token::ACCENT);
        let ring = move |row: gpui::Stateful<gpui::Div>, ix: usize| row.border(look.length(token::BORDER_WIDTH)).rounded(look.length(token::RADIUS_SM)).border_color(if ringed == Some(ix) { accent } else { gpui::transparent_black() });
        let rows: Vec<AnyElement> = if tests.is_empty() {
            vec![ring(div().id(SharedString::from(format!("pull-reach-none:{at}"))).pl(indent).pr(look.length(token::SPACE_3)).py(px(2.)).text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(UNREACHED.1), 0).into_any_element()]
        } else {
            tests
                .iter()
                .enumerate()
                .map(|(ix, test)| {
                    let marks = marks_of([test]);
                    let cut = cut_at(&test.test);
                    let (head, leaf) = test.test.split_at(cut);
                    let label = std::iter::once(test.test.as_str()).chain(marks.iter().map(|(_, said)| *said)).chain(std::iter::once(test.check.as_str())).collect::<Vec<_>>().join(", ");
                    let opens = test.file_grain;
                    let target = test.test.clone();
                    let hover = look.color(token::BG_HOVER);
                    let words = marks.iter().map(|(_, said)| *said).collect::<Vec<_>>().join("\n");
                    let ringed_row = ring(div().id(SharedString::from(format!("pull-reach-test:{at}:{ix}"))), ix);
                    labelled(
                        ringed_row
                            .flex()
                            .items_center()
                            .gap(look.length(token::SPACE_2))
                            .min_w_0()
                            .pl(indent)
                            .pr(look.length(token::SPACE_3))
                            .py(px(2.))
                            .text_size(look.length(token::TEXT_XS))
                            .when(opens, |row| row.cursor_pointer().hover(move |style| style.bg(hover)).on_click(cx.listener(move |this, _, window, cx| this.open_file(target.clone(), window, cx))))
                            .child(div().id(SharedString::from(format!("pull-reach-marks:{at}:{ix}"))).flex_none().flex().gap(look.length(token::SPACE_1)).tooltip(tip(words)).children(marks.iter().map(|(icon, _)| glyph(look, icon, Size::Small, look.color(token::FG_MUTED)))))
                            .child(
                                div()
                                    .id(SharedString::from(format!("pull-reach-name:{at}:{ix}")))
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .overflow_hidden()
                                    .font_family(mono(look))
                                    .tooltip(tip(test.test.clone()))
                                    .child(div().min_w_0().max_w(gpui::relative(0.4)).truncate().text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(head.to_string())))
                                    .child(div().min_w_0().truncate().text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(leaf.to_string()))),
                            )
                            .child(div().flex_none().font_family(mono(look)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(test.check.clone()))),
                        if opens { Role::Button } else { Role::Group },
                        label,
                    )
                    .into_any_element()
                })
                .collect()
        };
        labelled(div().id(SharedString::from(format!("pull-reach:{at}"))).flex().flex_col().children(rows), Role::List, format!("{path}, tests")).into_any_element()
    }

    /// Fleet's patches for the open pull request, read once and kept as the Changes pane keeps them; or the
    /// commit's alone where one was pressed in Commits.
    pub(super) fn want_pull_patches(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel() else { return };
        if panel.commit.is_some() {
            self.want_commit_patches(window, cx);
            return;
        }
        let Some(key) = panel.patches_key() else { return };
        if self.panes.patches.contains_key(&key) {
            self.want_pull_wholes(window, cx);
            return;
        }
        let (Some(manifest), number) = (panel.pull.manifest.clone(), panel.pull.number) else { return };
        if self.fleet.is_none() {
            if let Some(patches) = crate::data_source::get().patches(&key) {
                self.colour_pull_patches(&key, &patches, cx);
                self.panes.patches.insert(key, Ok(patches));
                self.want_pull_wholes(window, cx);
            }
            return;
        }
        self.get(
            format!("/pull_request_patches/{}/{number}", super::wire::encoded(&manifest)),
            window,
            cx,
            Box::new(move |this, answer, window, cx| {
                let read = answer.and_then(|bytes| ipc::decode::<PullRequestFilePatches>("PullRequestFilePatches", &bytes).map_err(|why| why.to_string()));
                if let Ok(patches) = &read {
                    this.colour_pull_patches(&key, patches, cx);
                }
                this.panes.patches.insert(key, read);
                this.want_pull_wholes(window, cx);
                cx.notify();
            }),
        );
    }

    /// `GET /pull_request_commit_patches/:repository/:number/:commit`: the files the pressed commit changed,
    /// kept beside the pull request's, and the page narrowed to them for Files.
    fn want_commit_patches(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel() else { return };
        let (Some(key), Some(manifest), Some(sha), number) = (panel.shown_patches_key(), panel.pull.manifest.clone(), panel.commit.as_ref().map(|commit| commit.sha.clone()), panel.pull.number) else { return };
        if self.panes.patches.contains_key(&key) {
            self.narrow_to_commit(&key, cx);
            return;
        }
        if self.fleet.is_none() {
            let read = crate::data_source::get().commit_patches(&key).ok_or_else(|| "The forge did not answer for this commit".to_string());
            if let Ok(patches) = &read {
                self.colour_pull_patches(&key, patches, cx);
            }
            self.panes.patches.insert(key.clone(), read);
            self.narrow_to_commit(&key, cx);
            return;
        }
        self.get(
            format!("/pull_request_commit_patches/{}/{number}/{sha}", super::wire::encoded(&manifest)),
            window,
            cx,
            Box::new(move |this, answer, _, cx| {
                let read = answer.and_then(|bytes| ipc::decode::<PullRequestFilePatches>("PullRequestFilePatches", &bytes).map_err(|why| why.to_string()));
                if let Ok(patches) = &read {
                    this.colour_pull_patches(&key, patches, cx);
                }
                this.panes.patches.insert(key.clone(), read);
                this.narrow_to_commit(&key, cx);
            }),
        );
    }

    /// The pressed commit's patches are read: Files is narrowed to its files, if that commit is still the one shown.
    fn narrow_to_commit(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(Ok(patches)) = self.panes.patches.get(key) else {
            cx.notify();
            return;
        };
        let patches = patches.clone();
        let Some(panel) = self.pull_panel_mut() else { return };
        if panel.shown_patches_key().as_deref() != Some(key) {
            return;
        }
        let narrowed = panel.page().map(|page| PullRequestPage { files: commit_files(page, &patches), ..page.clone() });
        if let Some(commit) = panel.commit.as_mut() {
            commit.files = narrowed;
        }
        cx.notify();
    }

    /// The patch of one file of the open pull request, where Fleet has read it: the pressed commit's where
    /// it changed the file, else the pull request's.
    fn pull_patch<'a>(&'a self, panel: &PullPanel, path: &str) -> Option<&'a ipc::PullRequestFilePatch> {
        let find = |key: Option<String>| self.panes.patches.get(&key?)?.as_ref().ok()?.files.iter().find(|one| one.path == path);
        find(panel.shown_patches_key()).or_else(|| find(panel.patches_key()))
    }

    /// The lines a thread is about, under its head in Comments and Files.
    pub(super) fn thread_excerpt(&self, panel: &PullPanel, thread: &PullReviewThread, look: &Look) -> Option<AnyElement> {
        let line = thread.line?;
        let patch = self.pull_patch(panel, &thread.path)?.patch.as_deref()?;
        let lines = diff::excerpt(patch, line, thread.side == ipc::DiffSide::Left)?;
        Some(div().border_b(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)).child(diff::lines(format!("pull-thread-code:{}", thread.id), &lines, look)).into_any_element())
    }

    /// A file's patch split into lines, the split kept while the patch is the same.
    /// A file the forge sent no patch for is the file read whole at the head, once it is read.
    pub(super) fn parsed_file(&self, key: &str, path: &str, one: Option<&ipc::PullRequestFilePatch>) -> (Rc<diff::Drawn>, Rc<Vec<Option<(u64, bool)>>>) {
        let (drawn, places, _) = self.parsed_coloured(key, path, one);
        (drawn, places)
    }

    /// [`Self::parsed_file`] with each line's colours, where they have been read.
    pub(super) fn parsed_coloured(&self, key: &str, path: &str, one: Option<&ipc::PullRequestFilePatch>) -> (Rc<diff::Drawn>, Rc<Vec<Option<(u64, bool)>>>, Option<Rc<Vec<Option<crate::syntax::Pieces>>>>) {
        let whole = one.filter(|one| one.patch.is_none()).and_then(|_| self.whole_of(key, path));
        let (patch, said) = match whole.as_deref() {
            Some(whole) => (Some(whole), None),
            None => (one.and_then(|one| one.patch.as_deref()), one.and_then(|one| one.said.as_deref())),
        };
        let at = format!("{key}\0{path}");
        if let Some(kept) = self.panes.parsed.borrow().get(&at).filter(|kept| kept.patch.as_deref() == patch && kept.said.as_deref() == said) {
            return (kept.drawn.clone(), kept.places.clone(), kept.hues.clone());
        }
        let drawn = diff::file_diff_of(path, patch, said);
        let places = Rc::new(drawn.files.first().map(|file| diff::places(&file.lines)).unwrap_or_default());
        let drawn = Rc::new(drawn);
        self.panes.parsed.borrow_mut().insert(at, Parsed { patch: patch.map(str::to_string), said: said.map(str::to_string), drawn: drawn.clone(), places: places.clone(), hues: None });
        (drawn, places, None)
    }

    /// Which runs of a file's `rows` lines are drawn: those near the view as they stood last frame, moved by the
    /// scroll since; before the file was laid out, the first rows of the tab while `first` lasts.
    fn lazy_lines(panel: &PullPanel, path: &str, rows: usize, first: &std::cell::Cell<usize>) -> diff::Lazy {
        let runs = rows.div_ceil(diff::CHUNK);
        let (view, now) = (panel.scroll.bounds(), panel.scroll.offset().y);
        let live: Vec<bool> = match panel.placed.borrow().get(path).filter(|placed| placed.runs.len() == runs) {
            Some(placed) => placed.runs.iter().map(|run| near(view, run.top() + now - placed.scrolled, run.bottom() + now - placed.scrolled)).collect(),
            None => (0..runs)
                .map(|_| {
                    let left = first.get();
                    first.set(left.saturating_sub(diff::CHUNK));
                    left > 0
                })
                .collect(),
        };
        let (store, scroll, key) = (panel.placed.clone(), panel.scroll.clone(), path.to_string());
        diff::Lazy {
            live: Rc::new(move |run| live.get(run).copied().unwrap_or(false)),
            placed: Rc::new(move |runs, drawn, window, cx| {
                let view = scroll.bounds();
                // A blank that came near the view is drawn in the next frame.
                let wanted = runs.iter().zip(drawn).any(|(run, drawn)| !drawn && near(view, run.top(), run.bottom()));
                store.borrow_mut().insert(key.clone(), Placed { scrolled: scroll.offset().y, runs: runs.to_vec() });
                if wanted {
                    let view = window.current_view();
                    window.defer(cx, move |_, cx| cx.notify(view));
                }
            }),
        }
    }

    /// A file pressed in the list: it is marked, and the body scrolls to its section.
    pub(super) fn pull_file_pressed(&mut self, at: usize, path: String, cx: &mut Context<Self>) {
        if let Some(panel) = self.pull_panel_mut() {
            panel.land = None;
            panel.shut.remove(&path);
            panel.current = Some(path);
            if let Some(item) = panel.sections.bounds_for_item(at) {
                let body = panel.scroll.bounds();
                let offset = panel.scroll.offset();
                let y = offset.y - (item.origin.y - body.origin.y);
                panel.scroll.set_offset(point(offset.x, y.min(px(0.))));
            }
        }
        cx.notify();
    }

    /// A file folded to its head, or opened again: `shut` folds it, `Some(false)` opens it and None turns it over.
    pub(super) fn fold_pull_file(&mut self, path: &str, shut: Option<bool>, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel_mut() else { return };
        if shut.unwrap_or(!panel.shut.contains(path)) {
            panel.shut.insert(path.to_string());
        } else {
            panel.shut.remove(path);
        }
        cx.notify();
    }

    /// Fold all or Unfold all, from the file list's head.
    pub(super) fn fold_pull_files(&mut self, shut: bool, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel_mut() else { return };
        let all: std::collections::HashSet<String> = if shut { panel.files_page().map(|page| page.files.iter().map(|file| file.path.clone()).collect()).unwrap_or_default() } else { Default::default() };
        panel.shut = all;
        cx.notify();
    }

    /// The file list's head: its name with Fold all and Unfold all, then the search over the files. Where the list
    /// stands over the files its name is the press that folds it, and a folded list is its name alone.
    fn files_list_head(&self, panel: &PullPanel, page: &PullRequestPage, over: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let open = !over || panel.list_open;
        let all_shut = page.files.iter().all(|file| panel.shut.contains(&file.path));
        let none_shut = !page.files.iter().any(|file| panel.shut.contains(&file.path));
        let fold = labelled(
            icon_button(look, "pull-files-fold-all", "chevrons-down-up", "Fold all files".into(), false, all_shut).when(!all_shut, |button| button.on_click(cx.listener(|this, _, _, cx| this.fold_pull_files(true, cx)))),
            Role::Button,
            "Fold all files",
        );
        let unfold = labelled(
            icon_button(look, "pull-files-unfold-all", "chevrons-up-down", "Unfold all files".into(), false, none_shut).when(!none_shut, |button| button.on_click(cx.listener(|this, _, _, cx| this.fold_pull_files(false, cx)))),
            Role::Button,
            "Unfold all files",
        );
        let name = if over {
            self.files_list_toggle(open, look, cx)
        } else {
            div().flex_1().min_w_0().text_size(look.length(token::TEXT_SM)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child("Files").into_any_element()
        };
        let title = div().flex().items_center().gap(look.length(token::SPACE_1)).child(name).children(open.then_some(fold)).children(open.then_some(unfold));
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .when(open, |head| head.border_b(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_DEFAULT)))
            .child(title)
            .children(open.then(|| self.files_search_bar(panel, look, cx)))
            .into_any_element()
    }

    /// The name of the file list where it stands over the files: a press folds it or opens it, as Enter or Space does with the
    /// keys on it. A narrow pane starts it folded.
    fn files_list_toggle(&self, open: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let (muted, lit) = (look.color(token::FG_MUTED), look.color(token::BG_HOVER));
        labelled(
            div()
                .id("pull-files-list-toggle")
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .h(look.length(token::H_CONTROL_SM))
                .rounded(look.length(token::RADIUS_MD))
                .cursor_pointer()
                .hover(move |style| style.bg(lit))
                .focusable()
                .tab_stop(true)
                .focus_visible(move |style| style.bg(lit))
                .tooltip(tip(if open { "Hide the file list" } else { "Show the file list" }))
                .on_click(cx.listener(|this, _, _, cx| this.toggle_files_list(cx)))
                .child(glyph(look, if open { "chevron-down" } else { "chevron-right" }, Size::Small, muted))
                .child(div().text_size(look.length(token::TEXT_SM)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child("Files")),
            Role::Button,
            "Files",
        )
        .into_any_element()
    }

    /// The file list standing over the files opens or folds.
    pub(super) fn toggle_files_list(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel_mut() else { return };
        panel.list_open = !panel.list_open;
        cx.notify();
    }

    /// Files: the judge's notes that name no line, then each file's section. No files, nothing drawn.
    pub(super) fn pull_files(&self, panel: &PullPanel, page: &PullRequestPage, tree_inside: bool, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        if page.files.is_empty() {
            return None;
        }
        let number = panel.pull.number;
        let key = format!("ledger:pr:{number}");
        let job = self.shown.clone()?;
        let job_page = self.pages.get(&job)?;
        let readings = self.record(&job, cx).map(|record| super::judge::readings_of(record, JudgeKind::PullRequest, &number.to_string())).unwrap_or_default();
        // Each judge's notes stand in lists of their own, since a note's acts settle it in its own judge's reading.
        let pinned: Vec<Pinned> = readings.iter().filter_map(|reading| Pinned::whole_job(super::acts::SHEET, &key, *reading)).collect();
        let top: Vec<AnyElement> = pinned.iter().filter_map(|at| self.notes_list(at, lineless(at, &page.files), "Notes from the judge".into(), job_page, look, cx)).collect();
        let now = Local::now();
        let read_key = panel.shown_patches_key();
        let read = read_key.as_ref().and_then(|key| self.panes.patches.get(key));
        let first_rows = std::cell::Cell::new(FIRST_ROWS);
        let sections: Vec<AnyElement> = page
            .files
            .iter()
            .enumerate()
            .map(|(at, file)| {
                let (icon, said, tone) = status_look(file.status);
                let current = panel.current.as_deref() == Some(file.path.as_str());
                // A picture draws as one, and a Markdown file may draw as its Preview, where Files shows the whole pull request.
                let whole_pull = panel.commit.is_none();
                let picture = whole_pull && super::pr_whole::picture_format(&file.path).is_some();
                let previewable = whole_pull && file.status != PullRequestFileStatus::Removed && super::pr_whole::is_markdown(&file.path);
                let previewing = previewable && panel.previews.contains(&file.path);
                // A file folds to its head: a press on the head, or ← and → while it holds the keys.
                let shut = panel.shut.contains(&file.path);
                let (pressed, keyed) = (file.path.clone(), file.path.clone());
                let (hover, lit) = (look.color(token::BG_HOVER), look.color(token::ACCENT).opacity(0.14));
                let head = div()
                    .id(SharedString::from(format!("pull-file-head:{at}")))
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .min_w_0()
                    .px(look.length(token::SPACE_3))
                    .py(look.length(token::SPACE_2))
                    .bg(look.color(token::BG_RAISED))
                    .when(!shut, |head| head.border_b(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(move |style| style.bg(lit))
                    .tooltip(tip(if shut { "Unfold the file" } else { "Fold the file" }))
                    .on_click(cx.listener(move |this, _, _, cx| this.fold_pull_file(&pressed, None, cx)))
                    .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                        if event.keystroke.modifiers.modified() {
                            return;
                        }
                        let shut = match event.keystroke.key.as_str() {
                            "left" => Some(true),
                            "right" => Some(false),
                            "enter" | "space" => None,
                            _ => return,
                        };
                        cx.stop_propagation();
                        this.fold_pull_file(&keyed, shut, cx);
                    }))
                    .child(div().flex_none().flex().items_center().child(glyph(look, if shut { "chevron-right" } else { "chevron-down" }, Size::Small, look.color(token::FG_SUBTLE))))
                    .child(mark(look, format!("pull-file-status:{at}"), icon, said, tone))
                    .child(div().flex_1().min_w_0().truncate().font_family(mono(look)).text_size(look.length(token::TEXT_XS)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).child({
                        // A search's matches in the path are marked in it.
                        let marks = panel.search.path_marks(&file.path, look);
                        gpui::StyledText::new(file.path.clone()).with_highlights(marks)
                    }))
                    .children(previewable.then(|| self.preview_switch(&file.path, at, previewing, look, cx)))
                    .child(diff_size(look, format!("pull-file-size:{at}"), file.additions, file.deletions));
                let head = labelled(head, Role::Button, format!("{} {}", if shut { "Unfold" } else { "Fold" }, file.path));
                let mine: Vec<(&Pinned, Vec<&JudgeNote>)> = pinned.iter().map(|at| (at, on_file(at, &file.path))).collect();
                // A judge's note on a drawn line stands under it, after his own (`useDiffUnder`); one
                // on a line the diff does not draw stays under the file's head.
                let mut drawn_lines: Vec<u64> = Vec::new();
                // A forge thread on a drawn line stands in the diff under the last line it is on, its lines
                // outlined; one on a line the diff does not draw, or on the file, stays under the file's head.
                let mut placed_threads: Vec<&str> = Vec::new();
                let findings = super::pr_tools::file_findings(panel, &file.path);
                let mut placed_findings: Vec<(&str, usize)> = Vec::new();
                // A folded file draws no lines, and spends none of the first rows on them.
                let body: Option<AnyElement> = (!shut).then(|| match read {
                    _ if picture => self.pull_picture(read_key.as_deref().unwrap_or(""), file, at, look),
                    _ if previewing => self.pull_preview(read_key.as_deref().unwrap_or(""), &file.path, at, look, cx),
                    None => div().p(look.length(token::SPACE_3)).child(stand_ins(look, &format!("pull-file-reading:{at}"), &[0.9, 0.7, 0.8])).into_any_element(),
                    Some(Err(why)) => quiet(look, why),
                    Some(Ok(patches)) => {
                        let one = patches.files.iter().find(|one| one.path == file.path);
                        // A file the forge sent no patch for is read whole at the head, and drawn under a sentence that says so.
                        let whole = one.filter(|one| one.patch.is_none()).and_then(|_| self.whole_read(read_key.as_deref().unwrap_or(""), &file.path));
                        let (drawn, places, hues) = self.parsed_coloured(read_key.as_deref().unwrap_or(""), &file.path, one);
                        let whole_said = matches!(whole, Some(Content::Text { .. })).then(|| noted(look, format!("pull-file-whole:{at}"), WHOLE_SAID));
                        match drawn.files.first() {
                            _ if matches!(whole, Some(Content::Reading)) => div().p(look.length(token::SPACE_3)).child(stand_ins(look, &format!("pull-file-reading:{at}"), &[0.9, 0.7, 0.8])).into_any_element(),
                            None if matches!(whole, Some(Content::Text { text, .. }) if text.is_empty()) => noted(look, format!("pull-file-whole:{at}"), EMPTY_SAID),
                            Some(lines) => {
                                let mut slots = self.note_slots(panel, &file.path, &drawn, &places, look, cx);
                                // Added and removed lines keep their ground; the words take their language's hues.
                                slots.hues = hues.as_deref().cloned().unwrap_or_default();
                                slots.lazy = Some(Self::lazy_lines(panel, &file.path, lines.lines.len(), &first_rows));
                                slots.found = panel.search.found(&file.path, &panel.scroll, look);
                                // The old and new numbers stand in two columns before each line's sign.
                                slots.numbers = diff::numbers(&lines.lines);
                                let inset = diff::past_numbers(&slots.numbers, look);
                                slots.marked = panel.land.as_ref().filter(|land| land.path == file.path).map(|land| {
                                    let (scroll, sections, due, above) = (panel.scroll.clone(), panel.sections.clone(), land.due.clone(), look.length(token::SPACE_3));
                                    let name = if land.end > land.start { format!("Lines {} to {} of {}", land.start, land.end, land.path) } else { format!("Line {} of {}", land.start, land.path) };
                                    let rows = rows_landed(&lines.lines, land.start, land.end, land.old);
                                    let count = rows.len().max(1) as f32;
                                    diff::Marked {
                                        lines: rows,
                                        name: name.into(),
                                        drawn: std::rc::Rc::new(move |line, window| {
                                            let body = scroll.bounds();
                                            if !due.get() || body.size.height <= px(0.) {
                                                return;
                                            }
                                            due.set(false);
                                            // The file's head leads where its lines still show under it; a range further down stands a third of the way down.
                                            let lead = sections.bounds_for_item(at).map(|file| file.origin.y).filter(|top| line.origin.y + line.size.height * count - *top + above * 2. <= body.size.height).unwrap_or(line.origin.y - ((body.size.height - line.size.height * count) / 3.).max(px(0.)));
                                            let at = scroll.offset();
                                            let y = at.y - (lead - body.origin.y) + above;
                                            scroll.set_offset(point(at.x, y.min(px(0.))));
                                            window.refresh();
                                        }),
                                    }
                                });
                                // Only a file a judge noted has lines to look for notes on.
                                let noted = mine.iter().any(|(_, notes)| !notes.is_empty());
                                for (index, place) in places.iter().copied().enumerate().filter(|_| noted) {
                                    let Some((line, false)) = place else { continue };
                                    drawn_lines.push(line);
                                    let judged: Vec<AnyElement> = mine
                                        .iter()
                                        .filter_map(|(at_, notes)| {
                                            let here: Vec<&JudgeNote> = notes.iter().copied().filter(|note| note.r#where.as_deref().and_then(line_of).is_some_and(|(_, at)| at == line)).collect();
                                            self.notes_list(at_, here, format!("Notes on {}:{line}", file.path), job_page, look, cx)
                                        })
                                        .collect();
                                    if judged.is_empty() {
                                        continue;
                                    }
                                    let judged = div().flex().flex_col().gap(look.length(token::SPACE_2)).children(judged).into_any_element();
                                    let stood = match slots.under.remove(&index) {
                                        Some(his) => div().flex().flex_col().gap(look.length(token::SPACE_2)).child(his).child(judged).into_any_element(),
                                        None => judged,
                                    };
                                    slots.under.insert(index, stood);
                                }
                                for thread in page.threads.iter().filter(|thread| thread.path == file.path) {
                                    let Some((first, last)) = super::pr_thread::rows_of(&places, thread) else { continue };
                                    placed_threads.push(thread.id.as_str());
                                    if let Some(said) = super::pr_thread::lines_said(thread) {
                                        slots.outlined.push(diff::Outline { first, last, name: format!("{said} of {}", file.path).into() });
                                    }
                                    let card = div().ml(inset).mr(look.length(token::SPACE_3)).my(look.length(token::SPACE_2)).child(self.pull_thread(panel, &panel.pull, thread, true, look, now, cx)).into_any_element();
                                    let stood = match slots.under.remove(&last) {
                                        Some(before) => div().flex().flex_col().child(before).child(card).into_any_element(),
                                        None => card,
                                    };
                                    slots.under.insert(last, stood);
                                }
                                // A review tool's finding stands under the last of its lines the diff draws, its lines outlined, as a thread does.
                                for one in &findings {
                                    let (start, end, left) = (one.finding.at.start, one.finding.at.end.max(one.finding.at.start), one.finding.at.side == ipc::DiffSide::Left);
                                    let rows: Vec<usize> = places.iter().enumerate().filter(|(_, place)| place.is_some_and(|(line, on_left)| on_left == left && (start..=end).contains(&line))).map(|(row, _)| row).collect();
                                    let (Some(&first), Some(&last)) = (rows.first(), rows.last()) else { continue };
                                    placed_findings.push((one.run, one.at));
                                    let said = if end > start { format!("Lines {start} to {end}") } else { format!("Line {start}") };
                                    slots.outlined.push(diff::Outline { first, last, name: format!("{said} of {}, found by {}", file.path, one.tool).into() });
                                    let card = div().ml(inset).mr(look.length(token::SPACE_3)).my(look.length(token::SPACE_2)).child(super::pr_tools::file_finding_card(one, look, cx)).into_any_element();
                                    let stood = match slots.under.remove(&last) {
                                        Some(before) => div().flex().flex_col().child(before).child(card).into_any_element(),
                                        None => card,
                                    };
                                    slots.under.insert(last, stood);
                                }
                                div().flex().flex_col().children(whole_said).children(drawn.cut.clone().map(|cut| quiet(look, &cut))).child(diff::lines_with(format!("pull-file-lines:{at}"), &lines.lines, look, slots)).into_any_element()
                            }
                            None => quiet(look, drawn.empty.as_deref().unwrap_or("")),
                        }
                    }
                });
                let threads: Vec<AnyElement> = page
                    .threads
                    .iter()
                    .filter(|thread| thread.path == file.path && !placed_threads.contains(&thread.id.as_str()))
                    .map(|thread| self.pull_thread(panel, &panel.pull, thread, true, look, now, cx))
                    .collect();
                let file_notes: Vec<AnyElement> = mine
                    .iter()
                    .filter_map(|(at_, notes)| {
                        let unplaced: Vec<&JudgeNote> = notes.iter().copied().filter(|note| note.r#where.as_deref().and_then(line_of).is_none_or(|(_, line)| !drawn_lines.contains(&line))).collect();
                        self.notes_list(at_, unplaced, format!("Notes from the judge on {}", file.path), job_page, look, cx)
                    })
                    .collect();
                // A finding on lines the diff does not draw stands under the file's head.
                let unplaced: Vec<AnyElement> = findings.iter().filter(|one| !placed_findings.contains(&(one.run, one.at))).map(|one| super::pr_tools::file_finding_card(one, look, cx)).collect();
                let under = (!shut && (!file_notes.is_empty() || !threads.is_empty() || !unplaced.is_empty()))
                    .then(|| div().flex().flex_col().gap(look.length(token::SPACE_2)).p(look.length(token::SPACE_2)).border_b(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)).children(file_notes).children(threads).children(unplaced));
                labelled(
                    div()
                        .id(SharedString::from(format!("pull-file:{at}")))
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .overflow_hidden()
                        .rounded(look.length(token::RADIUS_SM))
                        .border(look.length(token::BORDER_WIDTH))
                        .border_color(if current { look.color(token::ACCENT) } else { look.color(token::BORDER_SUBTLE) })
                        .child(head)
                        .children(under)
                        .children(body),
                    Role::Group,
                    file.path.clone(),
                )
                .into_any_element()
            })
            .collect();
        // Where the window has no room for the list beside the panel, it stands above the files.
        // It starts folded to its name, and the name opens it.
        let tree = tree_inside.then(|| {
            let mut rows: Vec<AnyElement> = Vec::new();
            if panel.list_open {
                let paths: Vec<&str> = page.files.iter().map(|file| file.path.as_str()).collect();
                self.file_rows(panel, page, &tree_kept(&paths, &|at| panel.search.lists(paths[at])), 0, "", look, cx, &mut rows);
            }
            div()
                .flex()
                .flex_col()
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .child(self.files_list_head(panel, page, true, look, cx))
                .children(panel.list_open.then(|| labelled(self.files_keyed(div().id("pull-file-tree").track_focus(&panel.files_focus), cx).flex().flex_col().p(look.length(token::SPACE_1)).children(rows), Role::Tree, "Files")))
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_3))
                .children(top)
                .children(tree)
                .child(div().id("pull-files").track_scroll(&panel.sections).flex().flex_col().gap(look.length(token::SPACE_3)).children(sections))
                .into_any_element(),
        )
    }

    /// The file list, floating beside the panel while Files is in front (`PullRequestFileList`).
    pub(super) fn pull_file_list(&self, panel: &PullPanel, page: &PullRequestPage, wide: Pixels, look: &Look, cx: &Context<Self>) -> AnyElement {
        let paths: Vec<&str> = page.files.iter().map(|file| file.path.as_str()).collect();
        let mut rows: Vec<AnyElement> = Vec::new();
        self.file_rows(panel, page, &tree_kept(&paths, &|at| panel.search.lists(paths[at])), 0, "", look, cx, &mut rows);
        labelled(
            div()
                .id("pull-file-list")
                .occlude()
                .flex_none()
                .w(wide)
                .max_h(gpui::relative(1.))
                .flex()
                .flex_col()
                .overflow_hidden()
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .bg(look.color(token::BG_OVERLAY))
                .shadow(look.shadows(token::SHADOW_OVERLAY))
                .child(self.files_list_head(panel, page, false, look, cx))
                .child(labelled(self.files_keyed(div().id("pull-file-tree").track_focus(&panel.files_focus), cx).track_scroll(&panel.files_scroll).flex_1().min_h_0().overflow_y_scroll().p(look.length(token::SPACE_2)).flex().flex_col().children(rows), Role::Tree, "Files")),
            Role::Complementary,
            "Files",
        )
        .into_any_element()
    }

    /// The tests the map reads under a file of the open pull request, where it was asked about it.
    fn reached_of<'a>(&'a self, panel: &PullPanel, path: &str) -> Option<&'a Vec<Reach>> {
        panel.patches_key().and_then(|key| self.panes.reach.get(&key)).and_then(Option::as_ref).and_then(|reach| reach.get(path))
    }

    /// Every row a key can land on, in the order drawn (`FileRows`' `[data-nav]`): folders, files, and
    /// the tests opened under a file, the line saying none reaches it included.
    fn file_nav(&self, panel: &PullPanel, page: &PullRequestPage, level: &[Branch], above: &str, out: &mut Vec<FileNav>) {
        for one in level {
            match one.file {
                None => {
                    let key = format!("{above}{}/", one.name);
                    out.push(FileNav::Dir(key.clone()));
                    if !panel.folded.contains(&key) {
                        self.file_nav(panel, page, &one.under, &key, out);
                    }
                }
                Some(at) => {
                    out.push(FileNav::File(at));
                    let path = &page.files[at].path;
                    if let Some(tests) = self.reached_of(panel, path).filter(|_| panel.reach_open.contains(path)) {
                        out.extend((0..tests.len().max(1)).map(|ix| FileNav::Test(at, ix)));
                    }
                }
            }
        }
    }

    /// The keys on the file list (`FileRows`): ↑ and ↓ move between every row, tests included
    /// (PullRequestTabs.tsx:861-871); ← and → fold and open a folder (:915-916) and shut and open a
    /// file's tests (:945-950); ← on a test shuts its file and goes back to its row
    /// (PullRequestReach.tsx:181-190); Enter or Space presses the row: a folder folds, a file is
    /// scrolled to, a test that is a file opens it (PullRequestReach.tsx:236).
    pub(super) fn files_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if event.keystroke.modifiers.modified() {
            return false;
        }
        let key = event.keystroke.key.as_str();
        if !matches!(key, "up" | "down" | "left" | "right" | "enter" | "space") {
            return false;
        }
        let Some(panel) = self.pull_panel() else { return false };
        let Some(page) = panel.files_page() else { return false };
        let paths: Vec<&str> = page.files.iter().map(|file| file.path.as_str()).collect();
        let mut nav = Vec::new();
        self.file_nav(panel, page, &tree_kept(&paths, &|at| panel.search.lists(paths[at])), "", &mut nav);
        let here = panel.files_at.clone().filter(|at| nav.contains(at));
        let placed = here.as_ref().and_then(|at| nav.iter().position(|one| one == at));
        let path_of = |at: usize| page.files[at].path.clone();
        let opened = |at: usize| panel.reach_open.contains(&page.files[at].path) && self.reached_of(panel, &page.files[at].path).is_some();
        match (key, here) {
            ("down" | "up", _) => {
                let next = match placed {
                    None => if key == "down" { nav.first() } else { nav.last() },
                    Some(at) if key == "down" => nav.get(at + 1),
                    Some(at) => at.checked_sub(1).and_then(|at| nav.get(at)),
                }
                .cloned();
                if let Some(next) = next {
                    crate::ui_sounds::moved();
                    let item = nav.iter().take_while(|one| **one != next).filter(|one| !matches!(one, FileNav::Test(_, ix) if *ix > 0)).count();
                    let item = if matches!(next, FileNav::Test(_, ix) if ix > 0) { item - 1 } else { item };
                    if let Some(panel) = self.pull_panel_mut() {
                        panel.files_at = Some(next);
                        panel.files_scroll.scroll_to_item(item);
                    }
                }
            }
            ("right", Some(FileNav::Dir(dir))) => {
                if let Some(panel) = self.pull_panel_mut() {
                    panel.folded.remove(&dir);
                }
            }
            ("left", Some(FileNav::Dir(dir))) => {
                if let Some(panel) = self.pull_panel_mut() {
                    panel.folded.insert(dir);
                }
            }
            ("right", Some(FileNav::File(at))) if !opened(at) && self.reached_of(panel, &path_of(at)).is_some() => {
                let path = path_of(at);
                if let Some(panel) = self.pull_panel_mut() {
                    panel.reach_open.insert(path);
                }
            }
            ("left", Some(FileNav::File(at))) if opened(at) => {
                let path = path_of(at);
                if let Some(panel) = self.pull_panel_mut() {
                    panel.reach_open.remove(&path);
                }
            }
            ("left", Some(FileNav::Test(at, _))) => {
                let path = path_of(at);
                if let Some(panel) = self.pull_panel_mut() {
                    panel.reach_open.remove(&path);
                    panel.files_at = Some(FileNav::File(at));
                }
            }
            ("enter" | "space", Some(FileNav::Dir(dir))) => {
                if let Some(panel) = self.pull_panel_mut() {
                    if !panel.folded.remove(&dir) {
                        panel.folded.insert(dir);
                    }
                }
            }
            ("enter" | "space", Some(FileNav::File(at))) => {
                let path = path_of(at);
                self.pull_file_pressed(at, path, cx);
            }
            ("enter" | "space", Some(FileNav::Test(at, ix))) => {
                let test = self.reached_of(panel, &path_of(at)).and_then(|tests| tests.get(ix)).filter(|test| test.file_grain).map(|test| test.test.clone());
                if let Some(test) = test {
                    self.open_file(test, window, cx);
                }
            }
            _ => {}
        }
        cx.notify();
        true
    }

    /// A row's frame: a hairline that takes the accent on the row the keys are on.
    fn nav_ring(&self, panel: &PullPanel, at: &FileNav, row: gpui::Stateful<gpui::Div>, look: &Look) -> gpui::Stateful<gpui::Div> {
        let ringed = panel.files_focused.get() && panel.files_at.as_ref() == Some(at);
        row.border(look.length(token::BORDER_WIDTH))
            .rounded(look.length(token::RADIUS_SM))
            .border_color(if ringed { look.color(token::ACCENT) } else { gpui::transparent_black() })
    }

    #[allow(clippy::too_many_arguments)]
    fn file_rows(&self, panel: &PullPanel, page: &PullRequestPage, level: &[Branch], depth: usize, above: &str, look: &Look, cx: &Context<Self>, out: &mut Vec<AnyElement>) {
        let indent = look.length(token::SPACE_3) + look.length(token::SPACE_4) * depth as f32;
        let hover = look.color(token::BG_HOVER);
        for one in level {
            match one.file {
                None => {
                    let key = format!("{above}{}/", one.name);
                    let open = !panel.folded.contains(&key);
                    let nav = FileNav::Dir(key.clone());
                    let pressed = key.clone();
                    let row = div()
                        .id(SharedString::from(format!("pull-folder:{key}")))
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_2))
                        .pl(indent)
                        .pr(look.length(token::SPACE_3))
                        .py(px(2.))
                        .text_size(look.length(token::TEXT_XS))
                        .text_color(look.color(token::FG_MUTED))
                        .cursor_pointer()
                        .hover(move |style| style.bg(hover))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(panel) = this.pull_panel_mut() {
                                if !panel.folded.remove(&pressed) {
                                    panel.folded.insert(pressed.clone());
                                }
                                panel.files_at = Some(FileNav::Dir(pressed.clone()));
                                window.focus(&panel.files_focus, cx);
                            }
                            cx.notify();
                        }))
                        .child(glyph(look, if open { "chevron-down" } else { "chevron-right" }, Size::Small, look.color(token::FG_SUBTLE)))
                        .child(glyph(look, if open { "folder-open" } else { "folder" }, Size::Small, look.color(token::FG_SUBTLE)))
                        .child(div().min_w_0().truncate().font_family(mono(look)).child(SharedString::from(format!("{}/", one.name))));
                    out.push(labelled(self.nav_ring(panel, &nav, row, look), Role::TreeItem, format!("{}/", one.name)).into_any_element());
                    if open {
                        self.file_rows(panel, page, &one.under, depth + 1, &key, look, cx, out);
                    }
                }
                Some(at) => {
                    let file = &page.files[at];
                    let (icon, said, tone) = status_look(file.status);
                    let current = panel.current.as_deref() == Some(file.path.as_str());
                    let path = file.path.clone();
                    let reached = self.reached_of(panel, &file.path);
                    let opened = reached.is_some() && panel.reach_open.contains(&file.path);
                    let toggle = reached.map(|tests| self.reach_toggle(at, &file.path, &one.name, tests, opened, look, cx));
                    let ringed = match &panel.files_at {
                        Some(FileNav::Test(on, ix)) if *on == at && panel.files_focused.get() => Some(*ix),
                        _ => None,
                    };
                    let under = reached.filter(|_| opened).map(|tests| self.reach_tests(at, &file.path, tests, indent + look.length(token::SPACE_4), ringed, look, cx));
                    let row = div()
                        .id(SharedString::from(format!("pull-file-row:{at}")))
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_2))
                        .pl(indent)
                        .pr(look.length(token::SPACE_3))
                        .py(px(2.))
                        .text_size(look.length(token::TEXT_XS))
                        .cursor_pointer()
                        .when(current, |row| row.bg(look.color(token::ACCENT).opacity(0.14)))
                        .hover(move |style| style.bg(hover))
                        .tooltip(tip(file.path.clone()))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(panel) = this.pull_panel_mut() {
                                panel.files_at = Some(FileNav::File(at));
                                window.focus(&panel.files_focus, cx);
                            }
                            this.pull_file_pressed(at, path.clone(), cx);
                        }))
                        .child(mark(look, format!("pull-file-row-status:{at}"), icon, said, tone))
                        .child(div().flex_1().min_w_0().truncate().font_family(mono(look)).child(SharedString::from(one.name.clone())))
                        .children(toggle);
                    out.push(labelled(self.nav_ring(panel, &FileNav::File(at), row, look), Role::TreeItem, file.path.clone()).into_any_element());
                    out.extend(under);
                }
            }
        }
    }
}

/// [`quiet`] that VoiceOver reads as a note, for a fact about the lines under it.
fn noted(look: &Look, id: String, said: &'static str) -> AnyElement {
    labelled(div().id(SharedString::from(id)).child(quiet(look, said)), Role::Note, said).into_any_element()
}

/// A sentence in the place of a file's lines: why it has none, or where they were cut.
pub(super) fn quiet(look: &Look, said: &str) -> AnyElement {
    div()
        .p(look.length(token::SPACE_3))
        .bg(look.color(token::BG_SUNKEN))
        .text_size(look.length(token::TEXT_XS))
        .line_height(look.length(token::LEADING_XS))
        .text_color(look.color(token::FG_MUTED))
        .child(SharedString::from(said.to_string()))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #2214 open on Files: the mock gives it an added file the forge sent no patch for.
    fn files_of_2214(cx: &mut gpui::TestAppContext) -> (gpui::Entity<JobView>, &mut gpui::VisualTestContext) {
        use super::super::parts_fold::{redraw, rooted_job};
        let (view, cx) = rooted_job(cx, "job-pulls", "mock-01", gpui::size(px(2400.), px(900.)), |_| {});
        view.update_in(cx, |view, window, cx| {
            let pull = view.pulls_of("mock-01", cx).into_iter().find(|pull| pull.number == 2214).expect("the Job holds #2214");
            view.open_pull(pull, window, cx);
            view.pull_tab(super::super::pr_panel::PullTab::Files, window, cx);
        });
        redraw(cx);
        (view, cx)
    }

    #[gpui::test]
    fn an_added_file_the_forge_sent_no_patch_for_is_drawn_whole_from_the_head(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::drawn;
        let (view, cx) = files_of_2214(cx);
        let added = crate::mock_pull_files::ADDED;
        view.update_in(cx, |view, _, cx| {
            let at = view.pull_panel().and_then(|panel| panel.page()).and_then(|page| page.files.iter().position(|file| file.path == added)).expect("#2214 lists the added file");
            view.pull_file_pressed(at, added.to_string(), cx);
        });
        super::super::parts_fold::redraw(cx);
        assert!(drawn(cx, Role::Note, WHOLE_SAID), "the sentence says the forge sent no diff");
        assert!(drawn(cx, Role::Button, "Note for the job on +//! Reading the forge again when it answers with nothing."), "the file's first line is drawn as added, with its gutter");
        assert!(!drawn(cx, Role::Button, "Note for the job on +pub fn reread_39(read: impl Fn() -> Option<String>) -> Option<String> {"), "its far lines wait until they come near the view");
    }

    #[gpui::test]
    fn files_lines_are_coloured_by_their_language_once_read_off_the_main_thread(cx: &mut gpui::TestAppContext) {
        let (view, cx) = files_of_2214(cx);
        let hued = |view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext, path: &str| {
            view.read_with(cx, |view, _| view.panes.parsed.borrow().get(&format!("armada#2214\0{path}")).and_then(|kept| kept.hues.clone()).map(|hues| hues.iter().filter(|one| one.is_some()).count()))
        };
        let coloured = hued(&view, cx, crate::mock_pull_files::ADDED).expect("the file read whole is coloured");
        assert!(coloured > 100, "most of its lines take hues: {coloured}");
        let patched = hued(&view, cx, crate::mock_pull_files::FORGE).expect("a file the forge sent a patch for is coloured");
        assert!(patched > 3, "its lines take hues: {patched}");
    }

    #[gpui::test]
    fn a_picture_draws_its_base_beside_its_head_and_a_markdown_file_previews_as_prose(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::{drawn, redraw};
        use super::super::pr_panel::PullTab;
        use crate::mock_pull_files::{MARKDOWN, PICTURE};
        let (view, cx) = files_of_2214(cx);
        assert!(drawn(cx, Role::Image, &format!("{PICTURE} at the base")), "the changed picture's base is drawn");
        assert!(drawn(cx, Role::Image, &format!("{PICTURE} at the head")), "and its head beside it");
        assert!(drawn(cx, Role::RadioGroup, &format!("Show {MARKDOWN} as")), "a Markdown file's head offers Diff or Preview");
        assert!(!drawn(cx, Role::Article, &format!("Preview of {MARKDOWN}")), "it opens on its diff");
        view.update_in(cx, |view, window, cx| view.preview_pull_file(MARKDOWN, true, window, cx));
        redraw(cx);
        assert!(drawn(cx, Role::Article, &format!("Preview of {MARKDOWN}")), "Preview draws its head as prose");
        view.update_in(cx, |view, window, cx| {
            view.pull_tab(PullTab::Overview, window, cx);
            view.pull_tab(PullTab::Files, window, cx);
        });
        redraw(cx);
        assert!(drawn(cx, Role::Article, &format!("Preview of {MARKDOWN}")), "the panel keeps the Preview while it is open");
    }

    #[gpui::test]
    fn a_search_counts_matches_in_paths_and_lines_narrows_the_list_and_steps_with_enter(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::{drawn, redraw};
        use crate::mock_pull_files::{ADDED, PANEL};
        let (view, cx) = files_of_2214(cx);
        assert!(drawn(cx, Role::TreeItem, PANEL), "the list holds every file before a word is typed");
        view.update_in(cx, |view, window, cx| {
            let files = view.pull_panel().expect("the panel is open").files_focus.clone();
            window.focus(&files, cx);
            view.open_find(window, cx);
        });
        let focused = view.update_in(cx, |view, window, cx| gpui::Focusable::focus_handle(view.pull_panel().expect("open").search.input.read(cx), cx).is_focused(window));
        assert!(focused, "⌘F in the panel puts the keys in its search");
        let bounds = |cx: &mut gpui::VisualTestContext, role: Role, name: &str| {
            cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name).map(|one| one.bounds)).unwrap_or_else(|| panic!("{name} was not drawn"))
        };
        let (field, list) = (bounds(cx, Role::SearchInput, "Search files"), bounds(cx, Role::Complementary, "Files"));
        assert!(field.origin.x >= list.origin.x && field.right() <= list.right() && field.bottom() <= list.bottom(), "the search stands in the file list's head: {field:?} in {list:?}");
        assert!(field.bottom() <= bounds(cx, Role::Tree, "Files").origin.y, "above the files it lists");
        cx.simulate_input("reread");
        redraw(cx);
        // forge.rs's lines hold two, the Markdown file's path and a line one each, the added file's path one and its lines forty.
        assert!(drawn(cx, Role::Status, "1 of 45"), "the count reads the place among every match: {:?}", super::super::parts_fold::drawn_like(cx, Role::Status, ""));
        assert!(!drawn(cx, Role::TreeItem, PANEL), "a file with no match leaves the list");
        assert!(drawn(cx, Role::TreeItem, ADDED), "a file with a match stays");
        cx.simulate_keystrokes("enter");
        redraw(cx);
        assert!(drawn(cx, Role::Status, "2 of 45"), "Enter steps to the next match");
        cx.simulate_keystrokes("shift-enter shift-enter");
        redraw(cx);
        assert!(drawn(cx, Role::Status, "45 of 45"), "⇧Enter steps back, round the start");
        let (bar, clear, previous, next) = (bounds(cx, Role::Toolbar, "Search files"), bounds(cx, Role::Button, "Clear search"), bounds(cx, Role::Button, "Previous match"), bounds(cx, Role::Button, "Next match"));
        assert!(clear.origin.x >= bar.origin.x && clear.right() <= previous.origin.x, "the clear stands inside the field, before the step buttons: {clear:?}, {previous:?}");
        assert!(next.origin.x - previous.right() <= px(2.) && previous.size.width <= px(24.), "the step buttons are compact and a hairline apart: {previous:?}, {next:?}");
        let pressed = clear.center();
        cx.simulate_click(pressed, gpui::Modifiers::none());
        redraw(cx);
        assert!(drawn(cx, Role::TreeItem, PANEL), "the clear empties the search and the list holds every file again");
        assert!(!drawn(cx, Role::Button, "Clear search"), "an empty field has no clear");
        view.update_in(cx, |view, window, cx| {
            let input = view.pull_panel().expect("open").search.input.clone();
            input.update(cx, |input, cx| input.focus(window, cx));
        });
        cx.simulate_input("reread");
        redraw(cx);
        cx.simulate_keystrokes("escape");
        redraw(cx);
        assert!(drawn(cx, Role::TreeItem, PANEL), "Esc clears the search and the list holds every file again");
        assert!(drawn(cx, Role::Region, "Pull request #2214"), "and the panel stays open");
    }

    #[gpui::test]
    fn a_file_folds_to_its_head_and_a_press_in_the_list_or_unfold_all_opens_it(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::{drawn, drawn_like, redraw, rooted_job};
        use super::super::pr_panel::PullTab;
        const SETTINGS: &str = "crates/config/settings.toml";
        const FORGE: &str = "apps/desktop/src/main/forge.ts";
        let (view, cx) = rooted_job(cx, "job-pulls", "mock-01", gpui::size(px(2400.), px(2400.)), |_| {});
        view.update_in(cx, |view, window, cx| {
            let pull = view.pulls_of("mock-01", cx).into_iter().find(|pull| pull.number == 2209).expect("the Job holds #2209");
            view.open_pull(pull, window, cx);
            view.pull_tab(PullTab::Files, window, cx);
        });
        redraw(cx);
        let lines = |cx: &mut gpui::VisualTestContext| drawn_like(cx, Role::Button, "Note for the job on ").len();
        assert!(lines(cx) > 0, "open, the files draw their lines");
        assert!(drawn(cx, Role::Article, "Thread on crates/config/settings.toml:16"), "and the threads under their heads");
        view.update_in(cx, |view, _, cx| view.fold_pull_file(SETTINGS, None, cx));
        redraw(cx);
        assert!(drawn(cx, Role::Button, &format!("Unfold {SETTINGS}")), "its head stays, and offers to open it");
        assert!(drawn(cx, Role::Group, SETTINGS), "the file keeps its section");
        assert!(!drawn(cx, Role::Article, "Thread on crates/config/settings.toml:16"), "folded, it draws nothing under its head");
        assert!(drawn(cx, Role::Button, &format!("Fold {FORGE}")), "the other files stay open");
        view.update_in(cx, |view, _, cx| view.fold_pull_file(SETTINGS, None, cx));
        redraw(cx);
        assert!(drawn(cx, Role::Article, "Thread on crates/config/settings.toml:16"), "a second press opens it");
        view.update_in(cx, |view, _, cx| view.fold_pull_files(true, cx));
        redraw(cx);
        assert_eq!(lines(cx), 0, "Fold all leaves no file's lines drawn");
        assert!(drawn(cx, Role::Button, &format!("Unfold {FORGE}")) && drawn(cx, Role::Button, &format!("Unfold {SETTINGS}")));
        let at = view.read_with(cx, |view, _| view.pull_panel().and_then(|panel| panel.page()).and_then(|page| page.files.iter().position(|file| file.path == SETTINGS)).expect("#2209 changes settings.toml"));
        view.update_in(cx, |view, _, cx| view.pull_file_pressed(at, SETTINGS.to_string(), cx));
        redraw(cx);
        assert!(drawn(cx, Role::Article, "Thread on crates/config/settings.toml:16"), "a press in the list opens a folded file");
        assert!(drawn(cx, Role::Button, &format!("Unfold {FORGE}")), "and leaves the rest folded");
        view.update_in(cx, |view, _, cx| view.fold_pull_files(false, cx));
        redraw(cx);
        assert!(drawn(cx, Role::Button, &format!("Fold {FORGE}")) && lines(cx) > 0, "Unfold all opens every file");
    }

    #[test]
    fn a_note_names_a_line_only_with_digits_after_its_last_colon() {
        assert_eq!(line_of("src/a.rs:40"), Some(("src/a.rs", 40)));
        assert_eq!(line_of("src/a.rs:40-44"), Some(("src/a.rs", 40)));
        assert_eq!(line_of("src/a.rs"), None);
        assert_eq!(line_of("the whole change"), None);
    }

    #[test]
    fn the_tree_puts_folders_first_and_folds_a_lone_folder() {
        let tree = tree_of(&["crates/app/src/main.rs", "crates/app/src/lib.rs", "README.md"]);
        assert_eq!(tree.len(), 2);
        assert_eq!(tree[0].name, "crates/app/src");
        assert_eq!(tree[0].under.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), vec!["lib.rs", "main.rs"]);
        assert_eq!(tree[1].name, "README.md");
        assert_eq!(tree[1].file, Some(2));
    }

    #[test]
    fn a_commits_files_are_its_patches_counted_from_their_lines() {
        let page: PullRequestPage = ipc::decode(
            "PullRequestPage",
            serde_json::json!({
                "manifest_id": "m", "number": 7, "base": "main", "additions": 0, "deletions": 0, "mergeable": "mergeable", "review": "none", "approvals": 0,
                "conversation": [], "checks": [], "commits": [],
                "files": [
                    { "path": "src/b.rs", "additions": 40, "deletions": 0, "status": "added" },
                    { "path": "logo.png", "additions": 0, "deletions": 0, "status": "added" },
                ],
            })
            .to_string()
            .as_bytes(),
        )
        .expect("a page");
        let patches: PullRequestFilePatches = ipc::decode(
            "PullRequestFilePatches",
            serde_json::json!({ "files": [
                { "manifest_id": "m", "number": 7, "path": "src/b.rs", "patch": "@@ -1,2 +1,3 @@\n keep\n-old\n+new\n+more" },
                { "manifest_id": "m", "number": 7, "path": "src/c.rs", "patch": "@@ -0,0 +1,2 @@\n+one\n+two" },
                { "manifest_id": "m", "number": 7, "path": "src/d.rs", "patch": "@@ -1,2 +0,0 @@\n-one\n-two" },
                { "manifest_id": "m", "number": 7, "path": "logo.png", "said": "A binary file" },
            ]})
            .to_string()
            .as_bytes(),
        )
        .expect("patches");
        let files: Vec<(String, u64, u64, PullRequestFileStatus)> = commit_files(&page, &patches).into_iter().map(|file| (file.path, file.additions, file.deletions, file.status)).collect();
        assert_eq!(
            files,
            vec![
                ("src/b.rs".to_string(), 2, 1, PullRequestFileStatus::Modified),
                ("src/c.rs".to_string(), 2, 0, PullRequestFileStatus::Added),
                ("src/d.rs".to_string(), 0, 2, PullRequestFileStatus::Removed),
                ("logo.png".to_string(), 0, 0, PullRequestFileStatus::Added),
            ]
        );
    }
}
